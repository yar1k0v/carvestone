//! `config add-code-root`, `add-doc-root` and `add-scip-index`: a bad value is refused before anything
//! is saved, and a store of a newer format refuses every write.

use carvestone_engine::create::NewItem;
use carvestone_engine::edit::Edit;
use carvestone_engine::search::{SearchQuery, search};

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
fn a_wrong_entry_is_refused_and_the_file_stays() {
    use Act::{Doc, Root, Scip};
    let go = "scip_indexes:\n  - file: a.scip\n    language: go\n    extensions: [go]\n";
    let rows: &[(&str, &str, Act)] = &[
        ("empty root", "project: t\n", Root("  ")),
        ("absolute root", "project: t\n", Root("/abs")),
        ("parent root", "project: t\n", Root("a/../../b")),
        ("doc root inside stone", "project: t\n", Doc("stone/")),
        ("scalar value", "code_roots: ~\n", Root("a")),
        ("same file, other language", go, Scip("a.scip", "java", &["java"])),
        (
            "file outside the repo",
            "project: t\n",
            Scip("/x.scip", "java", &["java"]),
        ),
        ("no extensions", "project: t\n", Scip("a.scip", "java", &[])),
    ];
    for (name, start, act) in rows {
        let store = Store::new();
        store.write("stone/config.yml", start);
        for dry_run in [true, false] {
            assert!(
                run(&store, *act, dry_run).is_err(),
                "{name}: dry_run={dry_run} was accepted"
            );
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
fn a_newer_store_format_refuses_every_write_and_reads_still_answer() {
    const TASK: &str = "---\ntype: task\ntitle: First\nstatus: todo\n---\n\n## Description\n\nHello format.\n";
    let newer = Store::new();
    newer.write("stone/config.yml", "project: t\ntask_prefix: CS\nformat: 99\n");
    newer.write("stone/tasks/CS-1.md", TASK);
    let before = snapshot(&newer);
    let repo = newer.repo();
    let task = NewItem {
        type_name: "task".into(),
        title: "Third".into(),
        ..NewItem::default()
    };

    assert!(repo.create(&task, false).is_err(), "new");
    assert!(repo.edit("CS-1", &edit_set("priority", "high"), false).is_err(), "edit");
    assert!(repo.add_code_root("src", false).is_err(), "config");
    assert!(repo.check().is_err(), "check");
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
