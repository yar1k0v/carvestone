//! The CLI wiring over the real binary: every command answers on a small store, `serve` and `mcp` start,
//! wrong input is refused, and nothing reaches the developer's own store, memory or home.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const STONE: &str = env!("CARGO_BIN_EXE_stone");

static NEXT: AtomicU32 = AtomicU32::new(0);

const UTIL: &str = "pub fn helper() -> u32 {\n    1\n}\n";

/// A temp folder to run `stone` in, removed on drop.
struct Store(PathBuf);

impl Store {
    fn new() -> Store {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("stone-cli-features-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let store = Store(dir);
        store.write("src/lib.rs", "pub mod util;\n");
        store.write("src/util.rs", UTIL);
        store
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.0.join(rel)).unwrap()
    }

    fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut cmd = Command::new(program);
        // A developer's own STONE_ROOT must never point the tests at a real store, and no test
        // may write to the developer's own memory store.
        cmd.args(args)
            .current_dir(&self.0)
            .env_remove("STONE_ROOT")
            .env("STONE_SERVE", "off")
            .env("STONE_MEMORY", self.0.join("mem-bank"));
        cmd
    }

    /// The exit code and every line the command printed, on stdout and stderr.
    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = self.command(STONE, args).output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code().unwrap(), text)
    }

    /// The exit code and stdout of a command fed `input` on stdin.
    fn pipe(&self, args: &[&str], input: &str) -> (i32, String) {
        let mut cmd = self.command(STONE, args);
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The arguments, the exit code, and a piece the output must hold (an id or a path; empty for none).
type Row<'a> = (&'a [&'a str], i32, &'a str);

fn expect(store: &Store, rows: &[Row]) {
    for (args, code, piece) in rows {
        let (got, text) = store.run(args);
        assert_eq!(got, *code, "stone {}: {text}", args.join(" "));
        assert!(
            text.contains(*piece),
            "stone {}: no `{piece}` in:\n{text}",
            args.join(" ")
        );
    }
}

#[test]
fn every_command_answers_on_a_small_store() {
    let store = Store::new();
    expect(&store, &[(&["init", "--prefix", "CS"], 0, "")]);
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");

    expect(
        &store,
        &[
            (&["check"], 0, ""),
            (&["check", "--syntax"], 0, ""),
            (&["new", "task", "--title", "First task"], 0, "CS-1"),
            (
                &[
                    "new",
                    "doc",
                    "--title",
                    "Guide",
                    "--section",
                    "Install",
                    "--text",
                    "Run the installer with sudo.",
                ],
                0,
                "docs/guide",
            ),
            (&["new", "container", "--title", "Api"], 0, "arch/api"),
            (
                &[
                    "new",
                    "component",
                    "--title",
                    "Util",
                    "--set",
                    "code=src/**",
                    "--link",
                    "arch/api",
                ],
                0,
                "arch/util",
            ),
            (&["list"], 0, "CS-1"),
            (&["get", "CS-1", "--json"], 0, "CS-1"),
            (&["get", "CS-1"], 0, "First task"),
            (&["get", "docs/guide#install"], 0, "installer"),
            (&["search", "installer"], 0, "docs/guide"),
            (&["edit", "CS-1", "--set", "priority=high"], 0, "CS-1"),
            (
                &["edit", "CS-1", "--section", "notes", "--text", "n", "--replace-nested"],
                0,
                "CS-1",
            ),
            (&["edit", "CS-1", "--section", "scratch", "--text", "s"], 0, "CS-1"),
            (&["edit", "CS-1", "--remove-section", "scratch"], 0, "CS-1"),
            (&["edit", "CS-1", "--remove-section", "scratch"], 1, ""),
            (
                &[
                    "edit",
                    "CS-1",
                    "--section",
                    "acceptance-criteria",
                    "--text",
                    "- [ ] a\n- [ ] b",
                ],
                0,
                "CS-1",
            ),
            (&["edit", "CS-1", "--check-ac", "1", "--check-ac", "2"], 0, "CS-1"),
            (&["edit", "CS-1", "--note", "x"], 0, "CS-1"),
            (&["link", "CS-1", "docs/guide"], 0, "CS-1"),
            (&["check", "--fix"], 1, "coverage"),
            (&["export", "--okf", "okf-out"], 0, ""),
            (&["task", "next"], 0, "CS-1"),
            (&["task", "check", "CS-1"], 1, "CS-1"),
            (&["edit", "CS-1", "--set", "status=in-progress"], 1, ""),
            (&["task", "move", "CS-1", "in-progress", "--force"], 0, "CS-1"),
            (&["task", "fill-closed"], 0, ""),
            (&["commit-msg"], 0, "CS-1"),
            (&["code", "find", "helper"], 0, "helper"),
            (&["code", "outline", "src/util.rs"], 0, "helper"),
            (&["brief", "arch/util"], 0, "arch/util"),
            (&["arch", "hld"], 0, ""),
            (&["arch", "lld", "arch/api"], 0, "arch/api"),
            (&["arch", "lld", "arch/api", "--budget", "400"], 0, "arch/api"),
            (&["arch", "scan"], 0, ""),
            (&["arch", "map"], 0, "arch/api"),
            (&["context"], 0, ""),
            (&["context", "--tree"], 0, ""),
            (&["instructions"], 0, ""),
            (&["instructions", "plan"], 0, ""),
            (&["edit", "docs/guide", "--rename", "docs/manual"], 0, "docs/manual"),
            (&["edit", "stone/tasks/CS-1.md", "--renumber", "--dry-run"], 0, ""),
            (&["new", "task", "--title", "Spike"], 0, "CS-2"),
            (&["new", "task", "--title", "Second"], 0, "CS-3"),
            (&["delete", "CS-2"], 0, "CS-2"),
            (&["task", "remove", "CS-3"], 0, "CS-3"),
        ],
    );
    assert!(store.0.join("stone/index.md").exists(), "check --fix wrote no index");
    assert!(store.0.join("stone/docs/manual.md").exists());
    assert!(!store.0.join("stone/tasks/CS-2.md").exists());

    // The git commands read the store's own repo, which `init` made; they need the file staged.
    let staged = store.command("git", &["-C", "stone", "add", "-A"]).output().unwrap();
    assert!(staged.status.success());
    expect(
        &store,
        &[
            (&["history", "stone/tasks/CS-1.md"], 0, ""),
            (&["history", "CS-1"], 0, ""),
            (&["history"], 0, ""),
            (&["brief", "CS-1"], 0, "CS-1"),
            (&["context", "CS-1"], 0, "CS-1"),
        ],
    );

    // `mcp` answers the initialize request on stdin and ends when stdin closes.
    let mut mcp = store
        .command(STONE, &["mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"features","version":"0"}}}"#;
    writeln!(mcp.stdin.take().unwrap(), "{init}").unwrap();
    let out = mcp.wait_with_output().unwrap();
    assert!(out.status.success());
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("serverInfo"), "mcp said: {said}");

    // `serve` prints where it listens; port 0 lets the system pick a free one.
    let mut serve = store
        .command(STONE, &["serve", "--port", "0", "--no-watch"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(serve.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    serve.kill().unwrap();
    serve.wait().unwrap();
    assert!(first.contains("http://127.0.0.1:"), "serve said: {first}");
}

#[test]
fn wrong_input_is_refused_and_changes_nothing() {
    let store = Store::new();
    expect(&store, &[(&["init", "--prefix", "CS"], 0, "")]);
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: First\nstatus: todo\nlinks: [docs/guide]\n---\n",
    );
    store.write("stone/docs/guide.md", "---\ntype: doc\ntitle: Guide\n---\n\nIntro.\n");
    let before = store.read("stone/tasks/CS-1.md");

    // Clap refuses with exit 2; a refused command exits 1.
    expect(
        &store,
        &[
            (&["bogus"], 2, ""),
            (&["get"], 2, ""),
            (&["get", "CS-99"], 1, ""),
            (&["edit", "CS-99", "--set", "status=done"], 1, ""),
            (&["task", "move", "CS-1", "bogus"], 1, ""),
            (&["task", "move", "CS-1", "done"], 1, ""),
            (&["delete", "docs/guide"], 1, ""),
            (&["instructions", "bogus"], 1, ""),
            (&["history", "src/util.rs"], 1, ""),
        ],
    );
    assert_eq!(store.read("stone/tasks/CS-1.md"), before);
    assert!(store.0.join("stone/docs/guide.md").exists());
}

#[test]
fn an_explicit_root_is_never_replaced_by_a_parent_store() {
    let store = Store::new();
    expect(
        &store,
        &[
            (&["init", "--prefix", "CS"], 0, ""),
            (&["new", "task", "--title", "First"], 0, "CS-1"),
        ],
    );
    let config_before = store.read("stone/config.yml");
    let tasks_before = store.run(&["list"]).1;
    let sub = store.0.join("src");
    let sub_arg = sub.to_str().unwrap();

    for args in [
        vec!["--root", sub_arg, "config", "add-code-root", "src"],
        vec!["--root", sub_arg, "new", "task", "--title", "Stray"],
        vec!["--root", sub_arg, "get", "CS-1"],
    ] {
        let (code, text) = store.run(&args);
        assert_eq!(code, 1, "stone {}: {text}", args.join(" "));
    }
    assert_eq!(store.read("stone/config.yml"), config_before);
    assert_eq!(store.run(&["list"]).1, tasks_before);

    // The store itself works as an explicit root, and with no --root a subfolder still finds it.
    let root_arg = store.0.to_str().unwrap();
    let (code, text) = store.run(&["--root", root_arg, "get", "CS-1"]);
    assert_eq!(code, 0, "{text}");

    // STONE_ROOT names the store like --root: it works from an unrelated folder, never walks up,
    // and --root wins over it.
    let elsewhere = Store::new();
    let with_env = |root: &str, args: &[&str]| {
        let out = elsewhere.command(STONE, args).env("STONE_ROOT", root).output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code().unwrap(), text)
    };
    let (code, text) = with_env(root_arg, &["get", "CS-1"]);
    assert_eq!(code, 0, "STONE_ROOT = store: {text}");
    let (code, text) = with_env(sub_arg, &["get", "CS-1"]);
    assert_eq!(code, 1, "STONE_ROOT = src: {text}");
    let (code, text) = with_env(sub_arg, &["--root", root_arg, "get", "CS-1"]);
    assert_eq!(code, 0, "--root over STONE_ROOT: {text}");
    let out = store
        .command(STONE, &["get", "CS-1"])
        .current_dir(&sub)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_newer_store_format_refuses_writes_and_still_reads() {
    let store = Store::new();
    expect(
        &store,
        &[
            (&["init", "--prefix", "CS"], 0, ""),
            (&["new", "task", "--title", "First"], 0, "CS-1"),
        ],
    );
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\nformat: 99\n");
    let before = store.read("stone/tasks/CS-1.md");

    let (code, text) = store.run(&["get", "CS-1"]);
    assert_eq!(code, 0, "{text}");
    for args in [&["new", "task", "--title", "X"][..], &["check"]] {
        let (code, text) = store.run(args);
        assert_eq!(code, 1, "stone {}: {text}", args.join(" "));
    }
    assert!(!store.0.join("stone/tasks/CS-2.md").exists());
    assert_eq!(store.read("stone/tasks/CS-1.md"), before);
}

/// The `.md` files in the project's memory bank (`stone/mem`; the user bank is the test's `mem-bank`):
/// memories are never rewritten, so each write adds one.
fn memories(store: &Store) -> usize {
    fs::read_dir(store.0.join("stone/mem"))
        .map(|dir| {
            dir.filter(|e| {
                e.as_ref()
                    .is_ok_and(|e| e.file_name().to_string_lossy().ends_with(".md"))
            })
            .count()
        })
        .unwrap_or(0)
}

#[test]
fn remember_recall_and_forget_through_the_binary() {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\n");
    let (code, text) = store.run(&["remember", "lock wait is 30 s", "--category", "gotcha"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("mem/lock-wait-is-30-s"), "{text}");
    assert_eq!(memories(&store), 1);

    // A close memory exists, so the same lesson again writes nothing until --new.
    let (code, text) = store.run(&["remember", "lock wait is 30 s", "--category", "gotcha"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(memories(&store), 1, "{text}");
    let (code, text) = store.run(&["remember", "lock wait is 30 s", "--category", "gotcha", "--new"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(memories(&store), 2, "{text}");

    let shown = |store: &Store| -> usize {
        let out = store.command(STONE, &["recall", "lock", "--json"]).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
        let found: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        found["shown"].as_array().map_or(0, Vec::len)
    };
    assert_eq!(shown(&store), 2);
    let (code, text) = store.run(&["forget", "mem/lock-wait-is-30-s"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(shown(&store), 1);

    let (code, text) = store.run(&["remember", "another lesson", "--category", "misc"]);
    assert_eq!(code, 1, "{text}");
}

#[test]
fn hooks_answer_on_stdin_and_never_fail() {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\n");
    let (code, text) = store.run(&["remember", "the store lock wait is 30 s", "--category", "gotcha"]);
    assert_eq!(code, 0, "{text}");
    let context = |out: &str| -> String {
        let value: serde_json::Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
        value["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };

    let (code, out) = store.pipe(&["hook", "claude-code", "session-start"], r#"{"source":"startup"}"#);
    assert_eq!(code, 0, "{out}");
    assert!(!context(&out).is_empty(), "{out}");
    let (code, out) = store.pipe(
        &["hook", "codex", "user-prompt-submit"],
        r#"{"prompt":"why does the store lock wait so long"}"#,
    );
    assert_eq!(code, 0, "{out}");
    assert!(!context(&out).is_empty(), "{out}");

    // Nothing to say, bad input or another harness: no output, and the harness goes on.
    let quiet: [(&[&str], &str); 3] = [
        (&["hook", "codex", "user-prompt-submit"], r#"{"prompt":"hi"}"#),
        (&["hook", "claude-code", "session-start"], "not json"),
        (&["hook", "pi", "session-start"], "{}"),
    ];
    for (args, input) in quiet {
        assert_eq!(store.pipe(args, input), (0, String::new()), "{args:?}");
    }

    // Stone prints the hooks to paste and never writes a harness's settings.
    let (code, text) = store.run(&["hook", "install", "codex", "--dry-run"]);
    assert_eq!(code, 0, "{text}");
    assert!(!store.0.join(".codex").exists());
    assert_eq!(store.run(&["hook", "install", "codex"]).0, 1);
    assert_eq!(store.run(&["hook", "install", "pi", "--dry-run"]).0, 1);
}

/// Runs `program` in the store with HOME, USERPROFILE and STONE_BIN_DIR inside it and its bin folder
/// first on PATH, so nothing reaches the developer's own home, PATH or harness folders.
fn isolated(store: &Store, program: &std::path::Path, args: &[&str]) -> (i32, String) {
    let home = store.0.join("home");
    let bin = home.join("bin");
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(&inherited))).unwrap();
    let out = store
        .command(program.to_str().unwrap(), args)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("STONE_BIN_DIR", &bin)
        .env("PATH", path)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap(), text)
}

#[test]
fn self_install_and_vendor_switch_modes() {
    let store = Store::new();
    let git = |args: &[&str]| Command::new("git").args(args).current_dir(&store.0).output().unwrap();
    assert!(git(&["init", "-q"]).status.success());
    let exe = format!("stone{}", std::env::consts::EXE_SUFFIX);
    // A copy of the binary runs every step, so the test binary itself is never replaced.
    let build = store.0.join("build").join(&exe);
    fs::create_dir_all(build.parent().unwrap()).unwrap();
    fs::copy(STONE, &build).unwrap();
    let run = |args: &[&str]| {
        let (code, text) = isolated(&store, &build, args);
        assert_eq!(code, 0, "stone {}: {text}", args.join(" "));
    };
    let driver = || String::from_utf8_lossy(&git(&["config", "--get", "merge.stone.driver"]).stdout).into_owned();
    let hook = || store.read(".git/hooks/commit-msg");
    run(&["init", "--prefix", "CS"]);
    run(&["commit-msg", "--install-hook"]);

    run(&["self", "install", "--global"]);
    assert!(store.0.join("home").join("bin").join(&exe).is_file());
    assert!(driver().contains("home/bin/"), "{}", driver());

    run(&["self", "vendor"]);
    // `stone` is the store folder's name, so off Windows the copy sits in `.stone/`.
    let (copy, ignored) = if cfg!(windows) {
        (store.0.join(&exe), format!("/{exe}"))
    } else {
        (store.0.join(".stone").join(&exe), "/.stone/".to_string())
    };
    assert!(copy.is_file());
    assert!(store.0.join("stone").is_dir());
    assert!(store.read(".gitignore").lines().any(|l| l == ignored));
    let vendored = driver();
    assert!(
        vendored.contains(&format!("/{exe}\"")) && !vendored.contains("home/bin"),
        "{vendored}"
    );

    // A hook changed by hand is never rewritten; the driver still moves.
    let mine = format!("{}# mine\n", hook());
    store.write(".git/hooks/commit-msg", &mine);
    run(&["self", "install", "--global"]);
    assert_eq!(hook(), mine);
    assert!(driver().contains("home/bin/"), "{}", driver());
}

#[test]
fn skills_install_writes_each_harness_once() {
    let store = Store::new();
    let (code, text) = store.run(&["init", "--prefix", "CS"]);
    assert_eq!(code, 0, "{text}");
    let stone = std::path::Path::new(STONE);
    let names = [
        "stone-code",
        "stone-context",
        "stone-architecture",
        "stone-memory",
        "stone-task",
    ];

    let (code, text) = isolated(
        &store,
        stone,
        &["skills", "install", "--harness", "claude,codex", "--dry-run"],
    );
    assert_eq!(code, 0, "{text}");
    assert!(!store.0.join(".claude/skills").exists() && !store.0.join(".agents/skills").exists());

    let mine = "---\nname: stone-architecture\ndescription: my own\n---\n\nWritten by hand.\n";
    store.write(".claude/skills/stone-architecture/SKILL.md", mine);
    let (code, text) = isolated(&store, stone, &["skills", "install", "--harness", "claude,codex"]);
    assert_eq!(code, 0, "{text}");
    for dir in [".claude/skills", ".agents/skills"] {
        for name in names {
            let rel = format!("{dir}/{name}/SKILL.md");
            assert!(store.0.join(&rel).is_file(), "{rel} missing: {text}");
        }
    }
    // A skill file stone did not write keeps its text; nothing lands in the home folder.
    assert_eq!(store.read(".claude/skills/stone-architecture/SKILL.md"), mine);
    assert!(!store.0.join("home").exists());
}

#[test]
fn a_user_attribute_goes_to_the_shared_store_and_lists_beside_the_project_one() {
    let store = Store::new();
    expect(&store, &[(&["init", "--prefix", "CS"], 0, "")]);
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\nformat: 3\n");
    expect(
        &store,
        &[
            (
                &["new", "attribute", "--title", "Kind", "--set", "values=notes,spec"],
                0,
                "attrs/kind",
            ),
            (
                &[
                    "new",
                    "attribute",
                    "--user",
                    "--title",
                    "Audience",
                    "--set",
                    "values=developers",
                ],
                0,
                "attrs/audience",
            ),
            (
                &["new", "task", "--user", "--title", "Nope"],
                1,
                "--user is for attributes",
            ),
        ],
    );
    assert!(store.0.join("stone/attrs/kind.md").is_file());
    assert!(
        !store.0.join("stone/attrs/audience.md").exists(),
        "--user wrote into the project"
    );
    assert!(store.0.join("mem-bank/stone/attrs/audience.md").is_file());
    assert!(!store.0.join("mem-bank/stone/attrs/kind.md").exists());

    let (code, text) = store.run(&["list", "--type", "attribute"]);
    assert_eq!(code, 0, "{text}");
    let line = |id: &str| text.lines().find(|l| l.contains(id)).unwrap_or_default().to_string();
    assert!(line("attrs/kind").contains("project"), "{text}");
    assert!(line("attrs/audience").contains("user"), "{text}");
}
