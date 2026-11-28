//! `stone brief`: one answer from a task to its starting point.

use carvestone_engine::EngineError;
use carvestone_engine::brief::brief;
use carvestone_engine::ladder;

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
