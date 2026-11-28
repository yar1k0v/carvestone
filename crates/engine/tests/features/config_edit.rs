//! `config add-code-root` and `config add-scip-index`: the file keeps its comments, its other
//! lines and its line ending, and a bad value is refused before anything is saved.

use carvestone_core::STORE_FORMAT;
use carvestone_engine::create::{NewItem, init};
use carvestone_engine::edit::Edit;
use carvestone_engine::search::{SearchQuery, search};
use carvestone_engine::{EngineError, ErrorKind};
use carvestone_index::SCHEMA_VERSION;

use crate::support::Store;

#[derive(Clone, Copy)]
enum Act {
    Root(&'static str),
    Doc(&'static str),
    Scip(&'static str, &'static str, &'static [&'static str]),
}

fn run(
    store: &Store,
    act: Act,
    dry_run: bool,
) -> Result<carvestone_engine::create::Written, carvestone_engine::EngineError> {
    let repo = store.repo();
    match act {
        Act::Root(path) => repo.add_code_root(path, dry_run),
        Act::Doc(path) => repo.add_doc_root(path, dry_run),
        Act::Scip(file, language, extensions) => {
            let extensions: Vec<String> = extensions.iter().map(|e| e.to_string()).collect();
            repo.add_scip_index(file, language, &extensions, dry_run)
        }
    }
}

#[test]
fn an_entry_is_added_to_the_text_and_a_repeat_changes_nothing() {
    use Act::{Doc, Root, Scip};
    let java = Scip(".scip/java.scip", "java", &["java", "kt"]);
    let rows: &[(&str, &str, Act, &str)] = &[
        (
            "key missing",
            "project: t\ntask_prefix: CS\n",
            Root("src"),
            "project: t\ntask_prefix: CS\ncode_roots:\n  - src\n",
        ),
        (
            "key missing, no final newline",
            "project: t",
            Root("src"),
            "project: t\ncode_roots:\n  - src\n",
        ),
        (
            "the repo root is quoted",
            "project: t\n",
            Root("."),
            "project: t\ncode_roots:\n  - '.'\n",
        ),
        (
            "block list",
            "project: t\ncode_roots:\n  - a\n  - b\ntask_prefix: CS\n",
            Root("c"),
            "project: t\ncode_roots:\n  - a\n  - b\n  - c\ntask_prefix: CS\n",
        ),
        (
            "block list at column 0",
            "code_roots:\n- a\ntask_prefix: CS\n",
            Root("c"),
            "code_roots:\n- a\n- c\ntask_prefix: CS\n",
        ),
        (
            "comment lines beside the key",
            "# top\ncode_roots: # where code lives\n  # services\n  - a\n  # tail\ntask_prefix: CS\n",
            Root("c"),
            "# top\ncode_roots: # where code lives\n  # services\n  - a\n  - c\n  # tail\ntask_prefix: CS\n",
        ),
        (
            "inline list",
            "project: t\ncode_roots: [a, 'b c'] # keep\n",
            Root("d"),
            "project: t\ncode_roots: [a, 'b c', d] # keep\n",
        ),
        (
            "empty inline list",
            "code_roots: []\nproject: t\n",
            Root("d"),
            "code_roots: [d]\nproject: t\n",
        ),
        (
            "CRLF, key missing",
            "project: t\r\ntask_prefix: CS\r\n",
            Root("src"),
            "project: t\r\ntask_prefix: CS\r\ncode_roots:\r\n  - src\r\n",
        ),
        (
            "CRLF, block list",
            "code_roots:\r\n  - a\r\nproject: t\r\n",
            Root("b"),
            "code_roots:\r\n  - a\r\n  - b\r\nproject: t\r\n",
        ),
        (
            "doc key missing",
            "project: t\n",
            Doc("docs/"),
            "project: t\ndoc_roots:\n  - docs/\n",
        ),
        (
            "doc block list beside code_roots",
            "code_roots:\n  - src\ndoc_roots:\n  - specs\n",
            Doc("docs"),
            "code_roots:\n  - src\ndoc_roots:\n  - specs\n  - docs\n",
        ),
        (
            "doc CRLF",
            "project: t\r\n",
            Doc("docs/"),
            "project: t\r\ndoc_roots:\r\n  - docs/\r\n",
        ),
        (
            "scip key missing",
            "project: t\n",
            java,
            "project: t\nscip_indexes:\n  - file: .scip/java.scip\n    language: java\n    extensions: [java, kt]\n",
        ),
        (
            "scip block list after the last entry",
            "scip_indexes:\n  # built in CI\n  - file: a.scip\n    language: go\n    extensions: [go]\nproject: t\n",
            java,
            "scip_indexes:\n  # built in CI\n  - file: a.scip\n    language: go\n    extensions: [go]\n  - file: .scip/java.scip\n    language: java\n    extensions: [java, kt]\nproject: t\n",
        ),
        (
            "scip empty inline list",
            "scip_indexes: [] # none yet\nproject: t\n",
            java,
            "scip_indexes: # none yet\n  - file: .scip/java.scip\n    language: java\n    extensions: [java, kt]\nproject: t\n",
        ),
        (
            "scip CRLF",
            "project: t\r\n",
            java,
            "project: t\r\nscip_indexes:\r\n  - file: .scip/java.scip\r\n    language: java\r\n    extensions: [java, kt]\r\n",
        ),
    ];
    for (name, start, act, expected) in rows {
        let store = Store::new();
        store.write("stone/config.yml", start);

        let dry = run(&store, *act, true).unwrap_or_else(|e| panic!("{name}: dry run: {e}"));
        assert_eq!(dry.text, *expected, "{name}: dry run text");
        assert!(dry.changed, "{name}: dry run reports the change");
        assert_eq!(store.read("stone/config.yml"), *start, "{name}: dry run wrote");

        let done = run(&store, *act, false).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(done.changed, "{name}");
        assert_eq!(store.read("stone/config.yml"), *expected, "{name}: file");

        let again = run(&store, *act, false).unwrap_or_else(|e| panic!("{name}: repeat: {e}"));
        assert!(!again.changed, "{name}: a repeat changed the file");
        assert_eq!(store.read("stone/config.yml"), *expected, "{name}: repeat file");
    }
}

#[test]
fn a_doc_root_listed_under_another_spelling_changes_nothing() {
    let store = Store::new();
    let start = "doc_roots:\n  - docs/\n";
    store.write("stone/config.yml", start);
    for spelling in ["docs", "./docs", "docs/", "docs\\"] {
        let done = run(&store, Act::Doc(spelling), false).unwrap_or_else(|e| panic!("{spelling}: {e}"));
        assert!(!done.changed, "{spelling}: reported a change");
        assert_eq!(store.read("stone/config.yml"), start, "{spelling}: file");
    }
}

#[test]
fn a_wrong_entry_is_refused_and_the_file_stays() {
    use Act::{Doc, Root, Scip};
    let go = "scip_indexes:\n  - file: a.scip\n    language: go\n    extensions: [go]\n";
    let rows: &[(&str, &str, Act, &str)] = &[
        ("empty root", "project: t\n", Root("  "), "name a folder"),
        ("absolute root", "project: t\n", Root("/abs"), "inside the repo"),
        ("drive root", "project: t\n", Root("C:/x"), "inside the repo"),
        ("parent root", "project: t\n", Root("a/../../b"), "inside the repo"),
        ("a root with a line break", "project: t\n", Root("a\nb"), "read back"),
        ("empty doc root", "project: t\n", Doc("  "), "doc_roots"),
        ("parent doc root", "project: t\n", Doc("../x"), "doc_roots"),
        ("doc root inside stone", "project: t\n", Doc("stone/"), "doc_roots"),
        ("doc root is the repo root", "project: t\n", Doc("."), "doc_roots"),
        (
            "scalar value",
            "code_roots: ~\n",
            Root("a"),
            "`code_roots` in stone/config.yml is not a list stone can extend",
        ),
        (
            "flow list over two lines",
            "code_roots: [a,\n  b]\n",
            Root("c"),
            "is not a list stone can extend; add the entry to it by hand",
        ),
        (
            "scip inline list with entries",
            "scip_indexes: [{file: a.scip, language: go, extensions: [go]}]\n",
            Scip("b.scip", "java", &["java"]),
            "`scip_indexes` in stone/config.yml is not a list stone can extend",
        ),
        (
            "same file, other language",
            go,
            Scip("a.scip", "java", &["java"]),
            "already has an entry for `a.scip` (language `go`, extensions `go`)",
        ),
        (
            "same file, other extensions",
            go,
            Scip("a.scip", "go", &["go", "mod"]),
            "already has an entry for `a.scip`",
        ),
        (
            "file outside the repo",
            "project: t\n",
            Scip("/x.scip", "java", &["java"]),
            "inside the repo",
        ),
        (
            "language project",
            "project: t\n",
            Scip("a.scip", "project", &["java"]),
            "cannot be `project`",
        ),
        (
            "no extensions",
            "project: t\n",
            Scip("a.scip", "java", &[]),
            "`extensions`",
        ),
        (
            "extension with a dot",
            "project: t\n",
            Scip("a.scip", "java", &[".java"]),
            "without a dot",
        ),
    ];
    for (name, start, act, expected) in rows {
        let store = Store::new();
        store.write("stone/config.yml", start);
        for dry_run in [true, false] {
            let err = run(&store, *act, dry_run)
                .err()
                .unwrap_or_else(|| panic!("{name}: dry_run={dry_run} was accepted"))
                .to_string();
            assert!(err.contains(expected), "{name}: `{err}` lacks `{expected}`");
            assert_eq!(store.read("stone/config.yml"), *start, "{name}: the file changed");
        }
    }
}

/// Every file under `stone/`, by path, to compare before and after a refused write.
fn snapshot(store: &Store) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push((path.display().to_string(), std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(&store.path("stone"), &mut out);
    out.sort();
    out
}

fn edit_set(key: &str, value: &str) -> Edit {
    Edit {
        set: vec![(key.into(), value.into())],
        ..Edit::default()
    }
}

#[test]
fn store_format() {
    const TASK: &str = "---\ntype: task\ntitle: First\nstatus: todo\n---\n\n## Description\n\nHello format.\n";
    let task = |title: &str| NewItem {
        type_name: "task".into(),
        title: title.into(),
        ..NewItem::default()
    };
    let doc = |slug: &str| NewItem {
        type_name: "doc".into(),
        title: "Guide".into(),
        slug: Some(slug.into()),
        ..NewItem::default()
    };
    let refusal =
        format!("stone/config.yml says store format 99; this stone knows format {STORE_FORMAT} or older; update stone");

    // (a) init writes the format.
    let fresh = Store::new();
    std::fs::remove_file(fresh.path("stone/config.yml")).unwrap();
    init(&fresh.path(""), Some("CS")).unwrap();
    assert!(
        fresh.read("stone/config.yml").starts_with(&format!(
            "project: '{}'\ntask_prefix: CS\nformat: {STORE_FORMAT}\n",
            fresh.path("").file_name().unwrap().to_string_lossy()
        )),
        "{}",
        fresh.read("stone/config.yml")
    );

    // (b) a store without `format` stays that way until an item needs format 2.
    let old = Store::new();
    let base = old.read("stone/config.yml");
    assert_eq!(base, "project: t\ntask_prefix: CS\n");
    old.write("stone/tasks/CS-1.md", TASK);
    old.write(".stone/index.db", "an older build's index");
    let repo = old.repo();
    repo.create(&task("Second"), false).unwrap();
    repo.edit("CS-1", &edit_set("priority", "high"), false).unwrap();
    assert_eq!(old.read("stone/config.yml"), base, "plain items leave the config alone");
    repo.create(&doc("guide"), false).unwrap();
    assert_eq!(
        old.read("stone/config.yml"),
        base,
        "a doc without a level leaves the config alone"
    );
    // The same handle keeps its stale in-memory format; the raise re-reads the file under the lock.
    repo.edit("docs/guide", &edit_set("level", "feature"), false).unwrap();
    let raised = format!("{base}format: {STORE_FORMAT}\n");
    assert_eq!(old.read("stone/config.yml"), raised);
    repo.edit("docs/guide", &edit_set("level", "spec"), false).unwrap();
    old.repo()
        .edit("CS-1", &edit_set("feature", "docs/guide"), false)
        .unwrap();
    assert_eq!(old.read("stone/config.yml"), raised, "a second item changes nothing");
    let hits = search(
        &old.repo(),
        &SearchQuery {
            text: "format".into(),
            ..SearchQuery::default()
        },
    )
    .unwrap();
    assert!(!hits.hits.is_empty());
    let file = format!("index-v{SCHEMA_VERSION}.db");
    assert!(old.exists(&format!(".stone/{file}")), "no .stone/{file}");
    assert_eq!(
        old.read(".stone/index.db"),
        "an older build's index",
        "the older build's index is untouched"
    );

    // A format line below 2 is replaced in place, and the file's line ending stays.
    let low = Store::new();
    low.write("stone/config.yml", "project: t\r\nformat: 1 # old\r\ntask_prefix: CS");
    low.repo().create(&doc("guide"), false).unwrap();
    low.repo()
        .edit("docs/guide", &edit_set("level", "product"), false)
        .unwrap();
    assert_eq!(
        low.read("stone/config.yml"),
        format!("project: t\r\nformat: {STORE_FORMAT}\r\ntask_prefix: CS")
    );
    let bare = Store::new();
    bare.write("stone/config.yml", "project: t\r\ntask_prefix: CS");
    bare.repo().create(&doc("guide"), false).unwrap();
    bare.repo()
        .edit("docs/guide", &edit_set("level", "business"), false)
        .unwrap();
    assert_eq!(
        bare.read("stone/config.yml"),
        format!("project: t\r\ntask_prefix: CS\r\nformat: {STORE_FORMAT}\r\n")
    );

    // (c) a newer store refuses every write and `check`, and reads still answer.
    let newer = Store::new();
    newer.write("stone/config.yml", "project: t\ntask_prefix: CS\nformat: 99\n");
    newer.write("stone/tasks/CS-1.md", TASK);
    let before = snapshot(&newer);
    let repo = newer.repo();
    let refused: Vec<(&str, Result<(), EngineError>)> = vec![
        ("new", repo.create(&task("Third"), false).map(drop)),
        (
            "edit",
            repo.edit("CS-1", &edit_set("priority", "high"), false).map(drop),
        ),
        ("config", repo.add_code_root("src", false).map(drop)),
        ("check", repo.check().map(drop)),
    ];
    for (what, result) in refused {
        let err = result.expect_err(what);
        assert_eq!(err.to_string(), refusal, "{what}");
        assert_eq!(err.kind(), ErrorKind::Invalid, "{what}");
    }
    assert_eq!(snapshot(&newer), before, "a refused write changed a file");
    assert!(repo.get("CS-1").is_ok());
    let hits = search(
        &repo,
        &SearchQuery {
            text: "format".into(),
            ..SearchQuery::default()
        },
    )
    .unwrap();
    assert!(!hits.hits.is_empty());
}
