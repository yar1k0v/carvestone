//! Check: one pass over a whole store, through `Repo::check`.

use carvestone_engine::Severity;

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
fn problems() {
    let store = healthy();
    store.write("crates/stray/lib.rs", "pub fn lost() {}\n");
    store.write("crates/stray/logo.png", "x");
    // Config needs no owner, so this file adds no problem.
    store.write("crates/stray/settings.json", "{\"a\": 1}");
    store.git_track();

    let found: Vec<String> = store.repo().check().unwrap().iter().map(ToString::to_string).collect();
    let want = [
        "crates/stray/lib.rs:1: owner: no arch element owns this file; add it to the code globs of one component in stone/arch/",
    ];
    assert_eq!(found, want);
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

/// The problems of one rule on one file.
fn of_rule<'a>(
    problems: &'a [carvestone_engine::Problem],
    rule: &str,
    path: &str,
) -> Vec<&'a carvestone_engine::Problem> {
    problems.iter().filter(|p| p.rule == rule && p.path == path).collect()
}

#[test]
fn an_old_type_name_in_a_format_3_store_is_flagged() {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\nformat: 3\n");
    store.write(
        "stone/plans/old.md",
        "---\ntype: plan\ntitle: Old\nstatus: active\n---\n",
    );
    store.write(
        "stone/plans/new.md",
        "---\ntype: document\nkind: plan\ntitle: New\nstatus: active\n---\n",
    );
    let problems = store.repo().check().unwrap();
    let old = of_rule(&problems, "type", "stone/plans/old.md");
    assert!(old.iter().any(|p| p.message.contains("type: document")), "{problems:?}");
    assert!(
        of_rule(&problems, "type", "stone/plans/new.md").is_empty(),
        "{problems:?}"
    );
}

#[test]
fn a_value_an_attribute_does_not_allow_is_a_warning() {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\nformat: 3\n");
    store.write(
        "stone/attrs/audience.md",
        "---\ntype: attribute\ntitle: Audience\nvalues: [developers, owners]\n---\n",
    );
    store.write(
        "stone/docs/bad.md",
        "---\ntype: document\nkind: doc\ntitle: Bad\nattributes: [audience=bogus]\n---\n",
    );
    store.write(
        "stone/docs/good.md",
        "---\ntype: document\nkind: doc\ntitle: Good\nattributes: [audience=developers]\n---\n",
    );
    let problems = store.repo().check().unwrap();
    let bad = of_rule(&problems, "attribute", "stone/docs/bad.md");
    assert_eq!(bad.len(), 1, "{problems:?}");
    assert!(matches!(bad[0].severity, Severity::Warning) && bad[0].message.contains("bogus"));
    assert!(
        of_rule(&problems, "attribute", "stone/docs/good.md").is_empty(),
        "{problems:?}"
    );
}

#[test]
fn a_strict_template_warns_on_an_attribute_it_does_not_allow() {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\nformat: 3\n");
    let template = |strict: &str| {
        format!(
            "---\ntype: template\ntitle: FRD\nstrict: {strict}\nallows: [owner]\nattributes: [audience=developers]\n---\n\n## Goal\n"
        )
    };
    store.write("stone/templates/frd.md", &template("true"));
    store.write(
        "stone/docs/login.md",
        "---\ntype: document\nkind: doc\ntitle: Login\ntemplate: frd\nattributes: [audience=developers, owner=me, colour=red]\n---\n",
    );
    let problems = store.repo().check().unwrap();
    let found = of_rule(&problems, "template", "stone/docs/login.md");
    assert_eq!(found.len(), 1, "{problems:?}");
    assert!(matches!(found[0].severity, Severity::Warning) && found[0].message.contains("colour"));

    store.write("stone/templates/frd.md", &template("false"));
    let problems = store.repo().check().unwrap();
    assert!(
        of_rule(&problems, "template", "stone/docs/login.md").is_empty(),
        "{problems:?}"
    );
}

#[test]
fn a_repeated_anchor_and_an_unknown_paragraph_target_are_caught() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", "---\ntype: task\ntitle: T\nstatus: todo\n---\n");
    store.write(
        "stone/docs/spec.md",
        "---\ntype: doc\ntitle: Spec\n---\n\nOne. <!-- ^ab12 CS-1 -->\n\nTwo. <!-- ^ab12 CS-99 -->\n",
    );
    let problems = store.repo().check().unwrap();
    let twice = of_rule(&problems, "anchor", "stone/docs/spec.md");
    assert!(
        twice
            .iter()
            .any(|p| p.message.contains("^ab12") && p.message.contains("twice")),
        "{problems:?}"
    );
    let unknown = of_rule(&problems, "para-link", "stone/docs/spec.md");
    assert_eq!(unknown.len(), 1, "only CS-99 is unknown: {problems:?}");
    assert!(unknown[0].message.contains("CS-99"), "{problems:?}");
}
