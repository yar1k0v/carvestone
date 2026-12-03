//! stone lsp: finds the languages of each repository of the map, suggests a language server for each,
//! installs one only after the user says yes, and wires it into the agent harness.
//! Stone does not analyse code and never stands between an agent and a server: the servers are ordinary
//! programs that work without stone. Stone itself writes nothing into the home folder (the install commands it runs after a yes may).

use std::collections::VecDeque;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Result, bail};

use crate::product::{Product, SKIP};

/// Entries (files and folders) one repository may show before the walk stops, so a huge repository stays fast.
const MAX_ENTRIES: usize = 20_000;
/// Folders of dependencies and build output, on top of the folders no walk of stone enters.
const EXTRA_SKIP: [&str; 6] = ["target", "vendor", ".venv", "venv", "__pycache__", ".gradle"];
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
    install: [&'static str; 3],
    url: &'static str,
    /// The plugin of the official marketplace. Empty: none could be verified.
    plugin: &'static str,
}

#[derive(Clone, Copy)]
enum Os {
    Windows,
    Mac,
    Linux,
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
    },
    Lang {
        id: "cpp",
        name: "C/C++",
        markers: &["CMakeLists.txt", "compile_commands.json"],
        exts: &["c", "h", "cpp", "cc", "cxx", "hpp", "hxx"],
        server: "clangd",
        bin: "clangd",
        args: &["--background-index"],
        install: [
            "winget install LLVM.LLVM",
            "brew install llvm",
            "sudo apt install clangd",
        ],
        url: "https://clangd.llvm.org/installation",
        plugin: "clangd-lsp",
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
    },
    Lang {
        id: "dart",
        name: "Dart",
        markers: &["pubspec.yaml"],
        exts: &["dart"],
        server: "dart language-server",
        bin: "dart",
        args: &["language-server", "--protocol=lsp"],
        install: [
            "choco install dart-sdk",
            "brew tap dart-lang/dart && brew install dart",
            "",
        ],
        url: "https://dart.dev/get-dart",
        plugin: "",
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
    },
];

/// A language found in the repositories of the map.
pub struct Found {
    pub lang: &'static Lang,
    pub repos: Vec<String>,
}

/// The indexes into LANGS of the languages one folder shows, in table order. Breadth first, so the files at the
/// top of a repository are seen before a deep tree can use up the cap.
fn detect_dir(dir: &Path) -> Vec<usize> {
    let mut seen = vec![false; LANGS.len()];
    let mut queue = VecDeque::from([dir.to_path_buf()]);
    let mut entries = 0;
    'walk: while let Some(folder) = queue.pop_front() {
        let Ok(read) = std::fs::read_dir(&folder) else {
            continue;
        };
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
                if !SKIP.contains(&name.as_str()) && !EXTRA_SKIP.contains(&name.as_str()) {
                    queue.push_back(e.path());
                }
            } else if kind.is_file() {
                let ext = Path::new(&name).extension().and_then(|x| x.to_str());
                for (i, lang) in LANGS.iter().enumerate() {
                    if !seen[i] && lang.shows(&name, ext) {
                        seen[i] = true;
                    }
                }
            }
        }
    }
    (0..LANGS.len()).filter(|i| seen[*i]).collect()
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
        for i in detect_dir(Path::new(&dir)) {
            let lang = &LANGS[i];
            match found.iter_mut().find(|f| f.lang.id == lang.id) {
                Some(f) => f.repos.push(repo.to_string()),
                None => found.push(Found {
                    lang,
                    repos: vec![repo.to_string()],
                }),
            }
        }
    }
    found.sort_by_key(|f| LANGS.iter().position(|l| l.id == f.lang.id));
    found
}

/// The file PATH resolves a program name to, if any. On Windows the extensions of PATHEXT are tried too.
fn on_path(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        let list = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        std::iter::once(String::new())
            .chain(list.split(';').filter(|e| !e.is_empty()).map(str::to_string))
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

fn install_text(lang: &Lang, os: Os) -> String {
    match lang.install_for(os) {
        "" => format!("no one-line command for this system; see {}", lang.url),
        cmd => cmd.to_string(),
    }
}

/// stone lsp: what is detected, what is installed, what to run.
pub fn list(p: &Product) -> Result<u8> {
    let found = detect(p);
    let os = Os::current();
    if found.is_empty() {
        say!(
            "no language of the table found in {} repositories; the table covers: {}",
            p.map.repos.len().max(1),
            LANGS.iter().map(|l| l.id).collect::<Vec<_>>().join(", ")
        );
        return Ok(0);
    }
    for f in &found {
        let l = f.lang;
        say!("{} [{}]  repos: {}", l.name, l.id, f.repos.join(", "));
        match on_path(l.bin) {
            Some(path) => say!("  server: {}  installed ({})", l.server, path.display()),
            None => {
                say!("  server: {}  not found on PATH", l.server);
                say!("  install: {}", install_text(l, os));
            }
        }
        if !l.plugin.is_empty() {
            say!("  Claude Code plugin: {}@{MARKETPLACE}", l.plugin);
        }
    }
    say!("Install and wire: stone lsp install [LANG...] (asks first; --yes runs without asking)");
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

/// stone lsp install: for each language (named, or every detected one) install the missing server and wire it.
pub fn install(p: &Product, wanted: &[String], yes: bool) -> Result<u8> {
    let os = Os::current();
    let targets: Vec<&'static Lang> = if wanted.is_empty() {
        detect(p).into_iter().map(|f| f.lang).collect()
    } else {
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
        list
    };
    if targets.is_empty() {
        say!("no language found to set up; stone lsp shows what it looks for");
        return Ok(0);
    }

    let claude = on_path("claude").is_some();
    let mut steps: Vec<Step> = Vec::new();
    for &l in &targets {
        let installed = on_path(l.bin).is_some();
        let cmd = l.install_for(os);
        if !installed {
            if cmd.is_empty() {
                say!(
                    "{}: {} is not installed, and there is no one-line command for this system; see {}",
                    l.name,
                    l.server,
                    l.url
                );
            } else {
                steps.push(Step::Install(l, cmd));
            }
        }
        if (installed || !cmd.is_empty()) && claude && !l.plugin.is_empty() {
            steps.push(Step::Wire(l));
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
    for s in &steps {
        let (Step::Install(l, _) | Step::Wire(l)) = s;
        if skipped.contains(&l.id) {
            continue;
        }
        let text = line(s);
        if mode == Decision::Ask && !confirm(&format!("{}: run {text}?", l.name)) {
            say!("skipped");
            skipped.push(l.id);
            continue;
        }
        if shell(&text, &p.root) {
            say!("{}: done", l.name);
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
        if on_path(l.bin).is_none() && !l.install_for(os).is_empty() {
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
    Ok(u8::from(failed))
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
}
