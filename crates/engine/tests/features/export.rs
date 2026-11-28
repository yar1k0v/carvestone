//! `stone export --okf`: relations as standard markdown links in a separate copy.

use std::fs;

use crate::support::Store;

const TASK_1: &str = "---\ntype: task\ntitle: Build it\nstatus: todo\nmilestone: M-1\ncomponents: [arch/acme/api/auth]\nlinks: [docs/setup, refs/rust-book]\ndepends_on: [CS-2]\n---\n\n## Description\n\nSee [[docs/setup#overview]] and [[ADR-1]].\n";

/// The files of the worked example, as (path, text).
fn example() -> Vec<(&'static str, &'static str)> {
    vec![
        ("stone/tasks/CS-1.md", TASK_1),
        (
            "stone/tasks/CS-2.md",
            "---\ntype: task\ntitle: Done one\nstatus: done\n---\n",
        ),
        (
            "stone/milestones/M-1.md",
            "---\ntype: milestone\ntitle: First\nstatus: open\n---\n",
        ),
        (
            "stone/decisions/ADR-1.md",
            "---\ntype: decision\ntitle: Pick\nstatus: accepted\n---\n",
        ),
        (
            "stone/docs/setup.md",
            "---\ntype: doc\ntitle: Setup\n---\n\n## Overview\n\nText.\n",
        ),
        ("stone/refs/rust-book.md", "---\ntype: ref\ntitle: Rust Book\n---\n"),
        ("stone/arch/acme.md", "---\ntype: system\ntitle: Acme\n---\n"),
        ("stone/arch/acme/api.md", "---\ntype: container\ntitle: Api\n---\n"),
        (
            "stone/arch/acme/api/auth.md",
            "---\ntype: component\ntitle: Auth\n---\n",
        ),
        (
            "stone/index.md",
            "---\nokf_version: \"0.2\"\n---\n\n# Tasks\n\n- [CS-1: Build it](tasks/CS-1.md)\n",
        ),
    ]
}

#[test]
fn an_export_writes_relations_as_markdown_links_and_leaves_the_store() {
    let store = Store::new();
    for (path, text) in example() {
        store.write(path, text);
    }
    let repo = store.repo();

    let out = store.path("out");
    let done = repo.export_okf(&out).unwrap();
    assert!(done.unresolved.is_empty(), "{:?}", done.unresolved);
    let task = fs::read_to_string(out.join("tasks/CS-1.md")).unwrap();
    assert!(task.contains("](../docs/setup.md"), "{task}");
    for (path, text) in example() {
        assert_eq!(store.read(path), text, "the store changed: {path}");
    }

    // An export into the store itself is refused.
    assert!(repo.export_okf(&store.path("stone/out")).is_err());
    assert!(!store.path("stone/out").exists());
}
