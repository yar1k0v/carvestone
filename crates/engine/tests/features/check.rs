//! Check: one pass over a whole store, through `Repo::check`.

use crate::support::Store;

const INDEX: &str = "---\nokf_version: \"0.2\"\n---\n";

/// One file of every item type, linked together, with one owned source file.
fn healthy() -> Store {
    let store = Store::new();
    store.write(
        "stone/config.yml",
        "project: t\ntask_prefix: CS\ncode_roots: [crates/]\n",
    );
    store.write("stone/index.md", INDEX);
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: Build it\nstatus: todo\npriority: high\nkind: feature\ncreated: 2026-11-01\nmilestone: M-1\ncomponents: [arch/acme/api/auth]\nlinks: [docs/setup, refs/rust-book]\ndepends_on: [CS-2]\n---\n\n## Description\n\nSee [[docs/setup#overview]] and [[ADR-1]].\n",
    );
    store.write(
        "stone/tasks/CS-2.md",
        "---\ntype: task\ntitle: Done one\nstatus: done\n---\n\n## Outcome\n\nIt works.\n",
    );
    store.write(
        "stone/milestones/M-1.md",
        "---\ntype: milestone\ntitle: First\nstatus: active\ncreated: 2026-11-01T10:00:00+00:00\ngenerated: { by: claude-code, at: '2026-11-01T10:00:00+00:00' }\n---\n",
    );
    store.write(
        "stone/decisions/ADR-1.md",
        "---\ntype: decision\ntitle: Pick\nstatus: accepted\n---\n",
    );
    store.write(
        "stone/docs/setup.md",
        "---\ntype: doc\ntitle: Setup\nstale_after: 2999-01-01T00:00:00+00:00\n---\n\n## Overview\n\nText.\n",
    );
    store.write(
        "stone/plans/cutover.md",
        "---\ntype: plan\ntitle: Cutover\nstatus: active\n---\n",
    );
    store.write(
        "stone/refs/rust-book.md",
        "---\ntype: reference\ntitle: Rust Book\n---\n",
    );
    store.write("stone/arch/acme.md", "---\ntype: system\ntitle: Acme\n---\n");
    store.write("stone/arch/acme/api.md", "---\ntype: container\ntitle: Api\n---\n");
    store.write(
        "stone/arch/acme/api/auth.md",
        "---\ntype: component\ntitle: Auth\ncode: [crates/auth/**]\n---\n",
    );
    store.write("crates/auth/lib.rs", "pub fn login() {}\n");
    store.repo().write_index(false).unwrap();
    store.git_track();
    store
}

#[test]
fn a_healthy_store_has_no_problems() {
    let store = healthy();
    let found: Vec<String> = store.repo().check().unwrap().iter().map(ToString::to_string).collect();
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_broken_link_and_a_bad_status_are_caught() {
    let store = healthy();
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: Build it\nstatus: todo\nlinks: [docs/missing]\n---\n",
    );
    store.write(
        "stone/tasks/CS-3.md",
        "---\ntype: task\ntitle: Bad\nstatus: bogus\n---\n",
    );
    store.git_track();

    let problems = store.repo().check().unwrap();
    for path in ["stone/tasks/CS-1.md", "stone/tasks/CS-3.md"] {
        assert!(problems.iter().any(|p| p.path == path), "no problem for {path}");
    }
}
