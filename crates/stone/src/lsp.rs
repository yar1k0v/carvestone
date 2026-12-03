//! stone lsp: finds the languages of each repository of the map, suggests a language server for each,
//! installs one only after the user says yes, and wires it into the agent harness.
//! Stone does not analyse code and never stands between an agent and a server: the servers are ordinary
//! programs that work without stone. Stone itself writes nothing into the home folder (the install commands it runs after a yes may).

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use crate::product::{Product, SKIP};

/// Entries (files and folders) one repository may show before the walk stops, so a huge repository stays fast.
const MAX_ENTRIES: usize = 20_000;
/// Folders of dependencies and build output, on top of the folders no walk of stone enters.
const EXTRA_SKIP: [&str; 6] = ["target", "vendor", ".venv", "venv", "__pycache__", ".gradle"];
/// Folders that hold the platform projects of a Flutter app. Below a folder with pubspec.yaml they are not entered: their
/// Kotlin, Swift and C++ files are generated glue, not a language the product is written in.
const FLUTTER_NATIVE: [&str; 6] = ["android", "ios", "macos", "windows", "linux", "web"];
/// A language shown by fewer files than this is "minor": listed, but left out of a default `stone lsp install`.
/// A fixed count was chosen over a share of all files: a small real language (a few scripts in a large repository)
/// must not vanish just because the repository is big.
const MINOR_FILES: usize = 5;
/// How long a server may take to answer the initialize request of `stone lsp check`.
const HEALTH_TIMEOUT: Duration = Duration::from_secs(20);
/// The official marketplace of Claude Code plugins, which holds one plugin per language server.
const MARKETPLACE: &str = "claude-plugins-official";
const MARKETPLACE_SOURCE: &str = "anthropics/claude-plugins-official";

/// One language and the server that answers for it.
pub struct Lang {
    pub id: &'static str,
    pub name: &'static str,
    /// File names that show the language: "pom.xml", or "*.csproj" for any name that ends so. Compared without case.
    markers: &'static [&'static str],
    /// File extensions that show the language, without the dot.
    exts: &'static [&'static str],
    pub server: &'static str,
    /// The program to look for on PATH.
    bin: &'static str,
    /// The arguments that start it as a language server on stdio.
    args: &'static [&'static str],
    /// The install command for Windows, macOS and Linux. Empty: no one-line command; see url.
    /// On Windows `managers` is looked at first; this entry is for commands that need no package manager (npm, go, ...).
    install: [&'static str; 3],
    url: &'static str,
    /// The plugin of the official marketplace. Empty: none could be verified.
    plugin: &'static str,
    /// Other names of plugins that serve the language; a plugin whose name contains one of them counts as serving it.
    aliases: &'static [&'static str],
    /// Install commands for Windows by package manager, in order of preference. Only ids that the manager's own search
    /// found. Empty: none verified, so `install` and then `url` are used.
    managers: &'static [(Mgr, &'static str)],
}

#[derive(Clone, Copy)]
enum Os {
    Windows,
    Mac,
    Linux,
}

/// A package manager of Windows that stone can run an install command through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mgr {
    Winget,
    Scoop,
    Choco,
}

impl Os {
    fn current() -> Self {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Mac
        } else {
            Os::Linux
        }
    }
}

impl Lang {
    fn install_for(&self, os: Os) -> &'static str {
        self.install[os as usize]
    }

    /// The command line that starts the server, for a harness that takes one.
    fn command_line(&self) -> String {
        std::iter::once(self.bin)
            .chain(self.args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// True when a plugin of this name serves the language.
    fn served_by_name(&self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        (!self.plugin.is_empty() && name == self.plugin) || self.aliases.iter().any(|a| name.contains(a))
    }

    fn shows(&self, name: &str, ext: Option<&str>) -> bool {
        let name = name.to_ascii_lowercase();
        self.markers.iter().any(|m| match m.strip_prefix('*') {
            Some(suffix) => name.ends_with(&suffix.to_ascii_lowercase()),
            None => name.eq_ignore_ascii_case(m),
        }) || ext.is_some_and(|e| self.exts.contains(&e.to_ascii_lowercase().as_str()))
    }
}

/// The languages stone knows, in the order they are listed.
pub static LANGS: &[Lang] = &[
    Lang {
        id: "typescript",
        name: "TypeScript/JavaScript",
        markers: &["tsconfig.json", "jsconfig.json", "package.json"],
        exts: &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"],
        server: "typescript-language-server",
        bin: "typescript-language-server",
        args: &["--stdio"],
        install: ["npm install -g typescript-language-server typescript"; 3],
        url: "https://github.com/typescript-language-server/typescript-language-server",
        plugin: "typescript-lsp",
        aliases: &["typescript", "ts-lsp", "tsserver"],
        managers: &[],
    },
    Lang {
        id: "python",
        name: "Python",
        markers: &["pyproject.toml", "requirements.txt", "setup.py", "setup.cfg", "Pipfile"],
        exts: &["py"],
        server: "pyright",
        bin: "pyright-langserver",
        args: &["--stdio"],
        install: ["npm install -g pyright"; 3],
        url: "https://github.com/microsoft/pyright",
        plugin: "pyright-lsp",
        aliases: &["pyright", "pylsp", "python-lsp"],
        managers: &[],
    },
    Lang {
        id: "java",
        name: "Java",
        markers: &["pom.xml", "build.gradle", "build.gradle.kts"],
        exts: &["java"],
        server: "jdtls",
        bin: "jdtls",
        args: &[],
        install: ["", "brew install jdtls", ""],
        url: "https://github.com/eclipse-jdtls/eclipse.jdt.ls",
        plugin: "jdtls-lsp",
        aliases: &["jdtls", "java-lsp"],
        managers: &[],
    },
    Lang {
        id: "kotlin",
        name: "Kotlin",
        markers: &[],
        exts: &["kt"],
        server: "kotlin-lsp",
        bin: "kotlin-lsp",
        args: &["--stdio"],
        install: ["", "brew install JetBrains/utils/kotlin-lsp", ""],
        url: "https://github.com/Kotlin/kotlin-lsp",
        plugin: "kotlin-lsp",
        aliases: &["kotlin"],
        managers: &[],
    },
    Lang {
        id: "php",
        name: "PHP",
        markers: &["composer.json"],
        exts: &["php"],
        server: "intelephense",
        bin: "intelephense",
        args: &["--stdio"],
        install: ["npm install -g intelephense"; 3],
        url: "https://intelephense.com",
        plugin: "php-lsp",
        aliases: &["intelephense", "php-lsp"],
        managers: &[],
    },
    Lang {
        id: "csharp",
        name: "C#",
        markers: &["*.csproj", "*.sln", "*.slnx"],
        exts: &["cs"],
        server: "csharp-ls",
        bin: "csharp-ls",
        args: &[],
        install: ["dotnet tool install --global csharp-ls"; 3],
        url: "https://github.com/razzmatazz/csharp-language-server",
        plugin: "csharp-lsp",
        aliases: &["roslyn", "csharp", "omnisharp"],
        managers: &[],
    },
    Lang {
        id: "go",
        name: "Go",
        markers: &["go.mod"],
        exts: &["go"],
        server: "gopls",
        bin: "gopls",
        args: &[],
        install: ["go install golang.org/x/tools/gopls@latest"; 3],
        url: "https://pkg.go.dev/golang.org/x/tools/gopls",
        plugin: "gopls-lsp",
        aliases: &["gopls", "go-lsp"],
        managers: &[],
    },
    Lang {
        id: "rust",
        name: "Rust",
        markers: &["Cargo.toml"],
        exts: &["rs"],
        server: "rust-analyzer",
        bin: "rust-analyzer",
        args: &[],
        install: ["rustup component add rust-analyzer"; 3],
        url: "https://rust-analyzer.github.io",
        plugin: "rust-analyzer-lsp",
        aliases: &["rust-analyzer", "rust-lsp"],
        managers: &[],
    },
    Lang {
        id: "ruby",
        name: "Ruby",
        markers: &["Gemfile", "*.gemspec"],
        exts: &["rb"],
        server: "ruby-lsp",
        bin: "ruby-lsp",
        args: &[],
        install: ["gem install ruby-lsp"; 3],
        url: "https://shopify.github.io/ruby-lsp",
        plugin: "ruby-lsp",
        aliases: &["ruby-lsp"],
        managers: &[],
    },
    Lang {
        id: "cpp",
        name: "C/C++",
        markers: &["CMakeLists.txt", "compile_commands.json"],
        exts: &["c", "h", "cpp", "cc", "cxx", "hpp", "hxx"],
        server: "clangd",
        bin: "clangd",
        args: &["--background-index"],
        install: ["", "brew install llvm", "sudo apt install clangd"],
        url: "https://clangd.llvm.org/installation",
        plugin: "clangd-lsp",
        aliases: &["clangd", "cpp-lsp"],
        managers: &[
            (
                Mgr::Winget,
                "winget install --id LLVM.clangd -e --accept-source-agreements --accept-package-agreements",
            ),
            (Mgr::Choco, "choco install llvm -y"),
        ],
    },
    Lang {
        id: "swift",
        name: "Swift",
        markers: &["Package.swift"],
        exts: &["swift"],
        server: "sourcekit-lsp",
        bin: "sourcekit-lsp",
        args: &[],
        install: ["", "brew install swift", ""],
        url: "https://www.swift.org/install",
        plugin: "swift-lsp",
        aliases: &["swift-lsp", "sourcekit"],
        managers: &[(
            Mgr::Winget,
            "winget install --id Swift.Toolchain -e --accept-source-agreements --accept-package-agreements",
        )],
    },
    Lang {
        id: "dart",
        name: "Dart",
        markers: &["pubspec.yaml"],
        exts: &["dart"],
        server: "dart language-server",
        bin: "dart",
        args: &["language-server", "--protocol=lsp"],
        install: ["", "brew tap dart-lang/dart && brew install dart", ""],
        url: "https://dart.dev/get-dart",
        plugin: "",
        aliases: &["dart"],
        managers: &[
            (
                Mgr::Winget,
                "winget install --id Google.DartSDK -e --accept-source-agreements --accept-package-agreements",
            ),
            (Mgr::Choco, "choco install dart-sdk -y"),
        ],
    },
    Lang {
        id: "lua",
        name: "Lua",
        markers: &[".luarc.json"],
        exts: &["lua"],
        server: "lua-language-server",
        bin: "lua-language-server",
        args: &[],
        install: [
            "",
            "brew install lua-language-server",
            "sudo snap install lua-language-server --classic",
        ],
        url: "https://github.com/LuaLS/lua-language-server",
        plugin: "lua-lsp",
        aliases: &["lua"],
        managers: &[
            (
                Mgr::Winget,
                "winget install --id LuaLS.lua-language-server -e --accept-source-agreements --accept-package-agreements",
            ),
            (Mgr::Choco, "choco install lua-language-server -y"),
        ],
    },
];

/// A language found in the repositories of the map.
pub struct Found {
    pub lang: &'static Lang,
    pub repos: Vec<String>,
    /// Files that show the language (by extension or marker name), counted over all repositories.
    pub files: usize,
}

impl Found {
    /// Shown by too few files to matter: a default install leaves it out.
    pub fn minor(&self) -> bool {
        self.files < MINOR_FILES
    }
}

/// Each language one folder shows, as (index into LANGS, files that show it), in table order. Breadth first, so the
/// files at the top of a repository are seen before a deep tree can use up the cap. Below a folder that holds
/// pubspec.yaml the platform folders of Flutter (android, ios, ...) are not entered.
fn scan_dir(dir: &Path) -> Vec<(usize, usize)> {
    let mut counts = vec![0usize; LANGS.len()];
    let mut queue = VecDeque::from([dir.to_path_buf()]);
    let mut entries = 0;
    'walk: while let Some(folder) = queue.pop_front() {
        let Ok(read) = std::fs::read_dir(&folder) else {
            continue;
        };
        let mut subdirs: Vec<(String, PathBuf)> = Vec::new();
        let mut dart_package = false;
        for e in read.flatten() {
            entries += 1;
            if entries > MAX_ENTRIES {
                break 'walk;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(kind) = e.file_type() else {
                continue;
            };
            if kind.is_dir() {
                subdirs.push((name, e.path()));
            } else if kind.is_file() {
                if name.eq_ignore_ascii_case("pubspec.yaml") {
                    dart_package = true;
                }
                let ext = Path::new(&name).extension().and_then(|x| x.to_str());
                for (i, lang) in LANGS.iter().enumerate() {
                    if lang.shows(&name, ext) {
                        counts[i] += 1;
                    }
                }
            }
        }
        for (name, path) in subdirs {
            if SKIP.contains(&name.as_str()) || EXTRA_SKIP.contains(&name.as_str()) {
                continue;
            }
            if dart_package && FLUTTER_NATIVE.contains(&name.to_ascii_lowercase().as_str()) {
                continue;
            }
            queue.push_back(path);
        }
    }
    (0..LANGS.len())
        .filter(|i| counts[*i] > 0)
        .map(|i| (i, counts[i]))
        .collect()
}

/// The indexes into LANGS of the languages one folder shows, in table order.
#[cfg(test)]
fn detect_dir(dir: &Path) -> Vec<usize> {
    scan_dir(dir).into_iter().map(|(i, _)| i).collect()
}

/// The languages of every repository of the map, in table order, each with the repositories that show it.
pub fn detect(p: &Product) -> Vec<Found> {
    let repos: Vec<&str> = if p.map.repos.is_empty() {
        vec!["."]
    } else {
        p.map.repos.iter().map(String::as_str).collect()
    };
    let mut found: Vec<Found> = Vec::new();
    for repo in repos {
        let dir = p.repo_dir(repo);
        if !Path::new(&dir).is_dir() {
            eprintln!("stone: repository {repo}: the folder {dir} does not exist; see \"repos\" in .relate/map.json");
            continue;
        }
        for (i, files) in scan_dir(Path::new(&dir)) {
            let lang = &LANGS[i];
            match found.iter_mut().find(|f| f.lang.id == lang.id) {
                Some(f) => {
                    f.repos.push(repo.to_string());
                    f.files += files;
                }
                None => found.push(Found {
                    lang,
                    repos: vec![repo.to_string()],
                    files,
                }),
            }
        }
    }
    found.sort_by_key(|f| LANGS.iter().position(|l| l.id == f.lang.id));
    found
}

/// The file PATH resolves a program name to, if any. On Windows the extensions of PATHEXT are tried first.
fn on_path(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        let list = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        // A file with no extension (the shell shim of npm) cannot be started by Windows: it comes last.
        list.split(';')
            .filter(|e| !e.is_empty())
            .map(str::to_string)
            .chain(std::iter::once(String::new()))
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path)
        .flat_map(|dir| exts.iter().map(move |e| dir.join(format!("{bin}{e}"))))
        .find(|f| f.is_file())
}

fn lookup(word: &str) -> Option<&'static Lang> {
    let word = word.trim().to_ascii_lowercase();
    LANGS
        .iter()
        .find(|l| l.id == word || l.name.to_ascii_lowercase() == word || l.server == word)
}

/// The languages named on the command line, each once, in the order named.
fn named_langs(wanted: &[String]) -> Result<Vec<&'static Lang>> {
    let mut list: Vec<&'static Lang> = Vec::new();
    for word in wanted {
        let Some(lang) = lookup(word) else {
            bail!(
                "{word:?} is not a language of the table; known: {}",
                LANGS.iter().map(|l| l.id).collect::<Vec<_>>().join(", ")
            );
        };
        if !list.iter().any(|l| l.id == lang.id) {
            list.push(lang);
        }
    }
    Ok(list)
}

/// The package managers of Windows found on PATH. Empty on other systems, which use one command per system.
fn available_managers() -> Vec<Mgr> {
    if !cfg!(windows) {
        return Vec::new();
    }
    [(Mgr::Winget, "winget"), (Mgr::Scoop, "scoop"), (Mgr::Choco, "choco")]
        .into_iter()
        .filter(|(_, bin)| on_path(bin).is_some())
        .map(|(m, _)| m)
        .collect()
}

/// The install command for a language on a system, given the package managers that are available. On Windows the first
/// manager of the language's list that is available wins; with none, the command that needs no manager (npm, go, ...).
/// Empty: no command.
fn pick_install(lang: &Lang, os: Os, managers: &[Mgr]) -> &'static str {
    if matches!(os, Os::Windows)
        && let Some((_, cmd)) = lang.managers.iter().find(|(m, _)| managers.contains(m))
    {
        return cmd;
    }
    lang.install_for(os)
}

fn install_text(lang: &Lang, os: Os, managers: &[Mgr]) -> String {
    match pick_install(lang, os, managers) {
        "" if matches!(os, Os::Windows) && !lang.managers.is_empty() => {
            let names: Vec<&str> = lang
                .managers
                .iter()
                .map(|(m, _)| match m {
                    Mgr::Winget => "winget",
                    Mgr::Scoop => "scoop",
                    Mgr::Choco => "choco",
                })
                .collect();
            format!("needs {} on PATH; see {}", names.join(" or "), lang.url)
        }
        "" => format!("no one-line command for this system; see {}", lang.url),
        cmd => cmd.to_string(),
    }
}

/// One plugin of "claude plugin list".
struct PluginEntry {
    id: String,
    enabled: bool,
    scope: String,
    path: Option<String>,
}

fn same_path(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        s.trim_start_matches(r"\\?\")
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

impl PluginEntry {
    /// Active for the product at root: a plugin of project or local scope counts only for its own project folder.
    fn applies_to(&self, root: &str) -> bool {
        match self.scope.as_str() {
            "project" | "local" => self.path.as_deref().is_some_and(|p| same_path(p, root)),
            _ => true,
        }
    }
}

/// The plugins of the output of "claude plugin list --json", or else of its text form.
fn parse_plugins(list: &str) -> Vec<PluginEntry> {
    if let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(list) {
        return items
            .iter()
            .filter_map(|v| {
                Some(PluginEntry {
                    id: v.get("id")?.as_str()?.to_string(),
                    enabled: v.get("enabled").and_then(serde_json::Value::as_bool).unwrap_or(false),
                    scope: v.get("scope").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                    path: v.get("projectPath").and_then(|s| s.as_str()).map(str::to_string),
                })
            })
            .collect();
    }
    // Text form: blocks that start with a bullet line "name@marketplace", then "Scope: x" and "Status: enabled".
    let mut out: Vec<PluginEntry> = Vec::new();
    for line in list.lines() {
        let t = line.trim();
        if let Some(id) = t.strip_prefix('\u{276F}') {
            out.push(PluginEntry {
                id: id.trim().to_string(),
                enabled: false,
                scope: String::new(),
                path: None,
            });
        } else if let Some(last) = out.last_mut() {
            if let Some(s) = t.strip_prefix("Scope:") {
                last.scope = s.trim().to_string();
            } else if let Some(s) = t.strip_prefix("Status:") {
                last.enabled = s.contains("enabled") && !s.contains("disabled");
            }
        }
    }
    out
}

/// The plugin that already serves the language for the product at root, from the output of "claude plugin list": one
/// that is enabled in a scope that applies to the product, and is named like the table's plugin or contains an alias of
/// the language (roslyn for C#, ts-lsp for TypeScript). The text form has no project path: only user scope counts there.
fn served_by(list: &str, lang: &Lang, root: &str) -> Option<String> {
    parse_plugins(list)
        .into_iter()
        .find(|e| {
            let name = e.id.split('@').next().unwrap_or("");
            e.enabled && e.applies_to(root) && lang.served_by_name(name)
        })
        .map(|e| e.id)
}

/// The output of "claude plugin list" for the product, as JSON when this claude can, else as text.
fn plugin_list(root: &str) -> Option<String> {
    let run = |args: &[&str]| {
        Command::new("claude")
            .args(args)
            .current_dir(root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    run(&["plugin", "list", "--json"]).or_else(|| run(&["plugin", "list"]))
}

/// stone lsp: what is detected, what is installed, what to run.
pub fn list(p: &Product) -> Result<u8> {
    let found = detect(p);
    let os = Os::current();
    let managers = available_managers();
    if found.is_empty() {
        say!(
            "no language of the table found in {} repositories; the table covers: {}",
            p.map.repos.len().max(1),
            LANGS.iter().map(|l| l.id).collect::<Vec<_>>().join(", ")
        );
        return Ok(0);
    }
    let plugins = if on_path("claude").is_some() {
        plugin_list(&p.root)
    } else {
        None
    };
    for f in &found {
        let l = f.lang;
        let minor = if f.minor() {
            format!("  minor: left out of a default install (fewer than {MINOR_FILES} files)")
        } else {
            String::new()
        };
        say!(
            "{} [{}]  repos: {}  files: {}{minor}",
            l.name,
            l.id,
            f.repos.join(", "),
            f.files
        );
        match on_path(l.bin) {
            Some(path) => say!("  server: {}  installed ({})", l.server, path.display()),
            None => {
                say!("  server: {}  not found on PATH", l.server);
                say!("  install: {}", install_text(l, os, &managers));
            }
        }
        if !l.plugin.is_empty() {
            say!("  Claude Code plugin: {}@{MARKETPLACE}", l.plugin);
        }
        if let Some(by) = plugins.as_deref().and_then(|t| served_by(t, l, &p.root)) {
            say!("  already served by {by}");
        }
    }
    say!("Install and wire: stone lsp install [LANG...] (asks first; --yes runs without asking)");
    say!("Check that an installed server answers: stone lsp check [LANG...]");
    Ok(0)
}

/// One thing stone would run.
enum Step {
    Install(&'static Lang, &'static str),
    Wire(&'static Lang),
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    /// Nothing to run.
    Nothing,
    /// Run each step without asking: --yes was given.
    Run,
    /// Ask y/N before each step: there is a terminal.
    Ask,
    /// No --yes and no terminal: run nothing.
    Refuse,
}

/// What to do with the planned steps. Nothing runs without a yes from the user or --yes.
fn decide(steps: usize, yes: bool, terminal: bool) -> Decision {
    match (steps, yes, terminal) {
        (0, _, _) => Decision::Nothing,
        (_, true, _) => Decision::Run,
        (_, false, true) => Decision::Ask,
        (_, false, false) => Decision::Refuse,
    }
}

fn confirm(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).is_ok() && matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// Runs one command line through the shell of the system, in the product folder.
fn shell(line: &str, dir: &str) -> bool {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/C");
        c
    } else {
        let mut c = Command::new("sh");
        c.arg("-c");
        c
    };
    cmd.arg(line).current_dir(dir).status().is_ok_and(|s| s.success())
}

/// True when the official marketplace is known to claude.
fn marketplace_known() -> bool {
    Command::new("claude")
        .args(["plugin", "marketplace", "list"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(MARKETPLACE))
}

/// True when .claude/settings.json of the product has uncommitted changes in git (a file git does not track yet has
/// nothing to lose). Not a git repository, or no git: false.
fn settings_dirty(root: &str) -> bool {
    Command::new("git")
        .args(["status", "--porcelain", "--", ".claude/settings.json"])
        .current_dir(root)
        .output()
        .is_ok_and(|o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .any(|l| !l.trim().is_empty() && !l.starts_with("??"))
        })
}

/// stone lsp install: for each language (named, or every detected one) install the missing server and wire it.
pub fn install(p: &Product, wanted: &[String], yes: bool) -> Result<u8> {
    let os = Os::current();
    let managers = available_managers();
    let targets: Vec<&'static Lang> = if wanted.is_empty() {
        let (major, minor): (Vec<Found>, Vec<Found>) = detect(p).into_iter().partition(|f| !f.minor());
        if !minor.is_empty() {
            say!(
                "left out, minor (fewer than {MINOR_FILES} files; name one to install it): {}",
                minor
                    .iter()
                    .map(|f| format!("{} ({} files)", f.lang.id, f.files))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        major.into_iter().map(|f| f.lang).collect()
    } else {
        named_langs(wanted)?
    };
    if targets.is_empty() {
        say!("no language found to set up; stone lsp shows what it looks for");
        return Ok(0);
    }

    let claude = on_path("claude").is_some();
    let plugins = if claude { plugin_list(&p.root) } else { None };
    let mut steps: Vec<Step> = Vec::new();
    for &l in &targets {
        let installed = on_path(l.bin).is_some();
        let cmd = pick_install(l, os, &managers);
        if !installed {
            if cmd.is_empty() {
                say!(
                    "{}: {} is not installed; {}",
                    l.name,
                    l.server,
                    install_text(l, os, &managers)
                );
            } else {
                steps.push(Step::Install(l, cmd));
            }
        }
        if (installed || !cmd.is_empty()) && claude && !l.plugin.is_empty() {
            match plugins.as_deref().and_then(|t| served_by(t, l, &p.root)) {
                Some(by) => say!("{}: already served by {by}; not wired again", l.name),
                None => steps.push(Step::Wire(l)),
            }
        }
    }
    if steps.iter().any(|s| matches!(s, Step::Wire(_))) && !marketplace_known() {
        say!(
            "The marketplace {MARKETPLACE} is not known to Claude Code; add it first: claude plugin marketplace add {MARKETPLACE_SOURCE}"
        );
        steps.retain(|s| !matches!(s, Step::Wire(_)));
    }

    let line = |s: &Step| match s {
        Step::Install(_, cmd) => (*cmd).to_string(),
        Step::Wire(l) => format!("claude plugin install {}@{MARKETPLACE} --scope project", l.plugin),
    };
    for s in &steps {
        let (Step::Install(l, _) | Step::Wire(l)) = s;
        say!("{}: {}", l.name, line(s));
    }
    let mode = decide(steps.len(), yes, std::io::stdin().is_terminal());
    match mode {
        Decision::Refuse => {
            eprintln!("stone: nothing was run: there is no terminal to ask, so pass --yes to run the commands above");
            return Ok(2);
        }
        Decision::Nothing => say!("nothing to run"),
        Decision::Run | Decision::Ask => {}
    }

    let mut failed = false;
    let mut skipped: Vec<&str> = Vec::new();
    let mut installed_now: Vec<&'static Lang> = Vec::new();
    // Asked once, at the first wiring step: may .claude/settings.json be rewritten while git shows changes in it?
    let mut settings_ok: Option<bool> = None;
    for s in &steps {
        let (Step::Install(l, _) | Step::Wire(l)) = s;
        if skipped.contains(&l.id) {
            continue;
        }
        if matches!(s, Step::Wire(_)) {
            let ok = *settings_ok.get_or_insert_with(|| {
                if !settings_dirty(&p.root) {
                    return true;
                }
                eprintln!(
                    "stone: warning: .claude/settings.json has uncommitted changes in git, and wiring rewrites that file (its other keys are kept, the layout may change)"
                );
                mode == Decision::Run || confirm("wire anyway?")
            });
            if !ok {
                say!("{}: not wired (settings.json has uncommitted changes)", l.name);
                continue;
            }
        }
        let text = line(s);
        if mode == Decision::Ask && !confirm(&format!("{}: run {text}?", l.name)) {
            say!("skipped");
            skipped.push(l.id);
            continue;
        }
        if shell(&text, &p.root) {
            say!("{}: done", l.name);
            if matches!(s, Step::Install(..)) {
                installed_now.push(l);
            }
        } else {
            eprintln!("stone: {} failed: {text}", l.name);
            failed = true;
            skipped.push(l.id);
        }
    }

    for &l in &targets {
        if skipped.contains(&l.id) {
            continue;
        }
        if on_path(l.bin).is_none() && !pick_install(l, os, &managers).is_empty() {
            say!(
                "{}: {} is not on PATH yet; open a new terminal, or add the folder of its program to PATH",
                l.name,
                l.bin
            );
        }
    }
    let ready: Vec<&&Lang> = targets.iter().filter(|l| !skipped.contains(&l.id)).collect();
    if !ready.is_empty() {
        say!("Other harnesses: configure a language server that starts with:");
        for l in ready {
            say!("  {}: {}", l.name, l.command_line());
        }
    }
    // A server that was just installed must answer. A failed check is reported and changes nothing else.
    let fresh: Vec<&'static Lang> = installed_now.into_iter().filter(|l| on_path(l.bin).is_some()).collect();
    if !fresh.is_empty() {
        say!("Checking that the new servers answer:");
        check_langs(&fresh, &p.root);
    }
    Ok(u8::from(failed))
}

/// The file: URI of a folder, with the characters that a URI does not allow written as %XX.
fn file_uri(path: &str) -> String {
    let path = path.trim_start_matches(r"\\?\").replace('\\', "/");
    let mut out = String::from("file://");
    if !path.starts_with('/') {
        out.push('/');
    }
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// One JSON-RPC message with the Content-Length header of the language server protocol.
fn frame(msg: &serde_json::Value) -> Vec<u8> {
    let body = msg.to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// Reads one framed message; None at the end of the stream or on a broken frame.
fn read_frame<R: BufRead>(r: &mut R) -> Option<serde_json::Value> {
    let mut len: Option<usize> = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            len = v.trim().parse().ok();
        }
    }
    let len = len.filter(|n| *n <= 64 << 20)?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

/// Starts the server, sends one initialize request over stdio and waits up to the timeout for the answer, which must
/// hold "capabilities"; then asks it to shut down and kills it if it does not leave. Ok: the time it took to answer.
fn health_check(bin: &Path, args: &[&str], root: &str, timeout: Duration) -> std::result::Result<Duration, String> {
    let started = Instant::now();
    let mut child = Command::new(bin)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", bin.display()))?;
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        end(&mut child);
        return Err("no pipes to the server".into());
    };
    let (tx, rx) = mpsc::channel::<std::result::Result<(), String>>();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut answered = false;
        while let Some(msg) = read_frame(&mut reader) {
            if answered || msg.get("id") != Some(&serde_json::json!(1)) {
                continue;
            }
            answered = true;
            let _ = tx.send(
                if msg
                    .pointer("/result/capabilities")
                    .is_some_and(serde_json::Value::is_object)
                {
                    Ok(())
                } else if let Some(e) = msg.pointer("/error/message").and_then(|m| m.as_str()) {
                    Err(format!("the server answered with an error: {e}"))
                } else {
                    Err("the answer holds no capabilities".into())
                },
            );
        }
        if !answered {
            let _ = tx.send(Err("the server ended without answering".into()));
        }
    });
    let init = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "processId": std::process::id(),
            "clientInfo": {"name": "stone"},
            "rootUri": file_uri(root),
            "workspaceFolders": [{"uri": file_uri(root), "name": "product"}],
            "capabilities": {}
        }
    });
    let sent = stdin.write_all(&frame(&init)).and_then(|()| stdin.flush());
    let verdict = match sent {
        Err(e) => Err(format!("cannot write to the server: {e}")),
        Ok(()) => rx
            .recv_timeout(timeout)
            .unwrap_or_else(|_| Err(format!("no answer within {} s", timeout.as_secs()))),
    };
    let elapsed = started.elapsed();
    if verdict.is_ok() {
        for msg in [
            serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}),
            serde_json::json!({"jsonrpc": "2.0", "method": "exit"}),
        ] {
            let _ = stdin.write_all(&frame(&msg)).and_then(|()| stdin.flush());
        }
        let left = Instant::now() + Duration::from_secs(3);
        while Instant::now() < left && child.try_wait().ok().flatten().is_none() {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    end(&mut child);
    let _ = child.wait();
    verdict.map(|()| elapsed)
}

/// Ends the server and, on Windows, the processes it started: an npm tool runs through a .cmd shim whose node
/// child would outlive a plain kill.
fn end(child: &mut std::process::Child) {
    if cfg!(windows) {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    let _ = child.kill();
}

/// Checks each language in its own thread (a slow server does not hold the others up), prints one line per language
/// in the given order, and returns how many failed. A failure is only reported.
fn check_langs(langs: &[&'static Lang], root: &str) -> usize {
    let results: Vec<std::result::Result<Duration, String>> = std::thread::scope(|s| {
        let handles: Vec<_> = langs
            .iter()
            .map(|l| {
                s.spawn(move || match on_path(l.bin) {
                    Some(path) => health_check(&path, l.args, root, HEALTH_TIMEOUT),
                    None => Err(format!("{} is not on PATH", l.bin)),
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err("the check crashed".into())))
            .collect()
    });
    let mut failed = 0;
    for (l, r) in langs.iter().zip(results) {
        match r {
            Ok(t) => say!("{}: answered ({}, {} ms)", l.name, l.server, t.as_millis()),
            Err(why) => {
                failed += 1;
                say!("{}: failed ({}): {why}", l.name, l.server);
            }
        }
    }
    failed
}

/// stone lsp check: starts the server of each language (named, or every detected one that is installed), sends one
/// initialize request and reports answered or failed. Exit 1 when a check failed.
pub fn check(p: &Product, wanted: &[String]) -> Result<u8> {
    let targets: Vec<&'static Lang> = if wanted.is_empty() {
        let (here, missing): (Vec<Found>, Vec<Found>) =
            detect(p).into_iter().partition(|f| on_path(f.lang.bin).is_some());
        if !missing.is_empty() {
            say!(
                "not installed, not checked: {}",
                missing.iter().map(|f| f.lang.id).collect::<Vec<_>>().join(", ")
            );
        }
        here.into_iter().map(|f| f.lang).collect()
    } else {
        named_langs(wanted)?
    };
    if targets.is_empty() {
        say!("no installed language server to check; stone lsp shows what is found");
        return Ok(0);
    }
    Ok(u8::from(check_langs(&targets, &p.root) > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_names_the_languages_of_the_files() {
        let dir = std::env::temp_dir().join(format!("stone-lsp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        for f in ["pom.xml", "composer.json", "pyproject.toml", "src/app.ts"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let mut ids: Vec<&str> = detect_dir(&dir).into_iter().map(|i| LANGS[i].id).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        ids.sort_unstable();
        assert_eq!(ids, ["java", "php", "python", "typescript"]);

        // Marker names keep their capitals; they must match without case.
        let dir = std::env::temp_dir().join(format!("stone-lsp-markers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["Cargo.toml", "Gemfile"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let mut ids: Vec<&str> = detect_dir(&dir).into_iter().map(|i| LANGS[i].id).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        ids.sort_unstable();
        assert_eq!(ids, ["ruby", "rust"]);
    }

    #[test]
    fn install_without_yes_and_without_a_terminal_refuses() {
        assert_eq!(decide(3, false, false), Decision::Refuse);
        assert_eq!(decide(3, false, true), Decision::Ask);
        assert_eq!(decide(3, true, false), Decision::Run);
        assert_eq!(decide(0, false, false), Decision::Nothing);
    }

    #[test]
    fn flutter_platform_folders_are_not_languages() {
        let dir = std::env::temp_dir().join(format!("stone-lsp-flutter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in [
            "pubspec.yaml",
            "lib/main.dart",
            "android/app/src/Main.kt",
            "ios/Runner/AppDelegate.swift",
        ] {
            let path = dir.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let found = scan_dir(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let ids: Vec<&str> = found.iter().map(|(i, _)| LANGS[*i].id).collect();
        assert_eq!(ids, ["dart"]);
        // pubspec.yaml and main.dart: two files show Dart.
        assert_eq!(found[0].1, 2);
    }

    #[test]
    fn a_language_served_by_an_enabled_plugin_is_skipped() {
        let root = "C:/work/shop";
        let list = r#"[
            {"id": "ts-lsp@local-plugins", "scope": "user", "enabled": true},
            {"id": "csharp-lsp@claude-plugins-official", "scope": "project", "enabled": false, "projectPath": "C:\\work\\shop"},
            {"id": "claude-roslyn-lsp@claude-roslyn-lsp", "scope": "local", "enabled": true, "projectPath": "C:\\other"},
            {"id": "lua-lsp@claude-plugins-official", "scope": "project", "enabled": true, "projectPath": "C:\\Work\\Shop"},
            {"id": "pyright-lsp@claude-plugins-official", "scope": "user", "enabled": true}
        ]"#;
        let by = |id: &str, list: &str| served_by(list, lookup(id).unwrap(), root);
        // An alias in a plugin name of another marketplace counts, in user scope.
        assert_eq!(by("typescript", list).as_deref(), Some("ts-lsp@local-plugins"));
        // The table's own plugin, enabled for this project (the path compares without case and slashes).
        assert_eq!(by("lua", list).as_deref(), Some("lua-lsp@claude-plugins-official"));
        assert_eq!(
            by("python", list).as_deref(),
            Some("pyright-lsp@claude-plugins-official")
        );
        // Disabled, or enabled for another project only: not served.
        assert_eq!(by("csharp", list), None);
        // Nothing for a language no plugin names.
        assert_eq!(by("go", list), None);
        // The text form of an older claude: user scope counts, a scope that needs a path does not.
        let text = "Installed plugins:\n\n  \u{276F} dart-lsp@local-plugins\n    Scope: user\n    Status: \u{2714} enabled\n\n  \u{276F} gopls-lsp@claude-plugins-official\n    Scope: project\n    Status: \u{2714} enabled\n";
        assert_eq!(by("dart", text).as_deref(), Some("dart-lsp@local-plugins"));
        assert_eq!(by("go", text), None);
    }

    #[test]
    fn the_install_command_follows_the_available_package_manager() {
        let dart = lookup("dart").unwrap();
        let win = Os::Windows;
        assert!(pick_install(dart, win, &[Mgr::Winget, Mgr::Choco]).contains("winget install --id Google.DartSDK"));
        assert_eq!(pick_install(dart, win, &[Mgr::Choco]), "choco install dart-sdk -y");
        assert_eq!(
            pick_install(dart, win, &[Mgr::Scoop, Mgr::Choco]),
            "choco install dart-sdk -y"
        );
        // No manager at all, or none with a verified id: no command, and the text says what is needed.
        assert_eq!(pick_install(dart, win, &[]), "");
        assert!(install_text(dart, win, &[Mgr::Scoop]).starts_with("needs winget or choco on PATH"));
        // Java has no verified Windows id: the URL message stays whatever is installed.
        let java = lookup("java").unwrap();
        assert_eq!(pick_install(java, win, &[Mgr::Winget, Mgr::Scoop, Mgr::Choco]), "");
        assert!(install_text(java, win, &[Mgr::Winget]).contains("see https://"));
        // A command that needs no manager is used as it is; other systems ignore the managers.
        let ts = lookup("typescript").unwrap();
        assert!(pick_install(ts, win, &[]).starts_with("npm install"));
        assert_eq!(pick_install(dart, Os::Mac, &[Mgr::Winget]), dart.install[1]);
    }
}
