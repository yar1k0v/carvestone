//! `stone brief`: one answer from a task to its starting point.

use carvestone_engine::EngineError;
use carvestone_engine::brief::brief;
use carvestone_engine::ladder;
use carvestone_engine::refresh::refresh;

use crate::support::Store;

#[test]
fn a_brief_climbs_from_the_task_to_the_business_doc() {
    let store = Store::new();
    store.write(
        "stone/docs/biz.md",
        "---\ntype: doc\ntitle: Biz\nlevel: business\n---\n\n## Why\n\nBiz why.\n",
    );
    store.write(
        "stone/docs/prod.md",
        "---\ntype: doc\ntitle: Prod\nlevel: product\ndescription: Prod description.\n---\n\nProd lead.\n\n## Who it is for\n\nFor [[docs/feat]].\n",
    );
    store.write(
        "stone/docs/feat.md",
        "---\ntype: doc\ntitle: Feat\nlevel: feature\n---\n\n## What it does\n\nFeat does.\n\n## Why\n\nFeat why.\n",
    );
    store.write(
        "stone/plans/p.md",
        "---\ntype: plan\ntitle: Plan\nfeature: docs/feat\nmilestone: M-1\n---\n\n## Goal\n\nPlan goal.\n",
    );
    store.write(
        "stone/milestones/M-1.md",
        "---\ntype: milestone\ntitle: Mile\nplan: plans/p\n---\n\n## Goal\n\nM-1 goal.\n",
    );
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: Ship\nstatus: todo\nplan: plans/p\n---\n\n## Description\n\nDo it.\n",
    );
    let repo = store.repo();

    let found = brief(&repo, "CS-1").unwrap();
    assert_eq!(found.task, "CS-1");
    let ids: Vec<String> = ladder::up(&repo, "CS-1")
        .unwrap()
        .into_iter()
        .map(|rung| rung.id)
        .collect();
    for id in ["docs/biz", "docs/prod", "docs/feat", "plans/p"] {
        assert!(ids.iter().any(|got| got == id), "{id} missing from {ids:?}");
    }
}

#[test]
fn a_brief_refuses_an_unknown_id() {
    let store = Store::new();
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: Ship\nstatus: todo\n---\n",
    );
    let repo = store.repo();
    assert!(matches!(
        brief(&repo, "CS-99").unwrap_err(),
        EngineError::NotFound { .. }
    ));
}

/// A store whose doc has one anchored paragraph linking a task, a decision and a code symbol.
fn anchored() -> Store {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");
    store.write("src/x.rs", "pub struct Foo {\n    pub a: u32,\n}\n");
    store.write(
        "stone/docs/d.md",
        "---\ntype: doc\ntitle: Design\n---\n\n## Shape\n\nWe keep Foo small. <!-- ^ab12 CS-1 ADR-1 code:src/x.rs#Foo -->\n",
    );
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: Ship\nstatus: todo\n---\n\n## Description\n\nDo it.\n",
    );
    store.write(
        "stone/decisions/ADR-1.md",
        "---\ntype: decision\ntitle: Pick\nstatus: accepted\n---\n\n## Decision\n\nSmall.\n",
    );
    refresh(&store.repo()).unwrap();
    store
}

fn part<'a>(found: &'a carvestone_engine::brief::Brief, name: &str) -> Option<&'a carvestone_engine::tiers::Part> {
    found.parts.iter().find(|p| p.name == name)
}

#[test]
fn a_doc_brief_lists_its_paragraph_links_with_the_code_range() {
    let store = anchored();
    let found = brief(&store.repo(), "docs/d").unwrap();
    let lines = &part(&found, "paragraph links").expect("a paragraph links part").lines;
    assert!(
        lines[0].starts_with("docs/d#^ab12") && lines[0].contains("CS-1") && lines[0].contains("code:src/x.rs#Foo"),
        "{lines:?}"
    );
    assert!(lines.iter().any(|l| l.contains("src/x.rs#Foo  L1-3")), "{lines:?}");
}

#[test]
fn a_brief_names_the_paragraph_that_links_to_it() {
    let store = anchored();
    let repo = store.repo();

    // A task: the linking paragraph prints whole, without its comment.
    let task = brief(&repo, "CS-1").unwrap();
    let para = part(&task, "docs/d#^ab12").expect("the linking paragraph");
    assert!(para.lines.iter().any(|l| l == "We keep Foo small."), "{:?}", para.lines);

    // Any other item: Linked from names the paragraph.
    let decision = brief(&repo, "ADR-1").unwrap();
    let from = &part(&decision, "linked from").expect("a linked from part").lines;
    assert!(from.iter().any(|l| l.starts_with("docs/d#^ab12")), "{from:?}");
}
