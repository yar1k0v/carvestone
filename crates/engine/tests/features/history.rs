//! History: `why` and `history`, over one small shop whose git history ties commits to tasks.

use carvestone_engine::history::{HistoryOpts, history};
use carvestone_engine::why::why;

use crate::support::Store;

const SHOP: &str = "---\ntype: system\ntitle: Shop\n---\n";
const API: &str = "---\ntype: container\ntitle: Api\nparent: arch/shop\ncode: [src/orders.rs, src/payments.rs, src/refunds.rs, src/retries.rs]\n---\n";
const STORE: &str = "---\ntype: container\ntitle: Store\nparent: arch/shop\ncode: [src/store.rs]\n---\n";

fn task(title: &str, status: &str, component: &str, more: &str) -> String {
    format!("---\ntype: task\ntitle: {title}\nstatus: {status}\ncomponents: [{component}]\n{more}---\n")
}

fn decision(status: &str) -> String {
    format!("---\ntype: decision\ntitle: Flat fees\nstatus: {status}\n---\n")
}

/// A shop with two containers and nine commits, oldest first. Each feature commit names its
/// task in a `Refs` trailer, `fix: charge a flat fee` names none, and `fix: round order totals`
/// names CS-1 only in its subject. CS-3 is the one task in progress. The shas come back in order.
fn shop() -> (Store, Vec<String>) {
    let store = Store::new();
    let mut shas = Vec::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");
    store.write("stone/arch/shop.md", SHOP);
    store.write("stone/arch/shop/api.md", API);
    store.write("stone/arch/shop/store.md", STORE);
    store.write("stone/decisions/ADR-1.md", &decision("proposed"));
    store.write("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\n");
    store.write(
        "src/lib.rs",
        "pub mod orders;\npub mod payments;\npub mod refunds;\npub mod retries;\npub mod store;\n",
    );
    shas.push(store.git_commit("chore: scaffold the shop", "2026-02-20T09:00:00+00:00"));

    store.write("src/orders.rs", "pub fn total(qty: u32) -> u32 {\n    qty * 10\n}\n");
    store.write(
        "stone/tasks/CS-1.md",
        &task("Add orders endpoint", "in-progress", "arch/shop/api", ""),
    );
    shas.push(store.git_commit(
        "feat: add orders endpoint\n\nRefs: CS-1\nDecision: ADR-1",
        "2026-03-01T09:00:00+00:00",
    ));

    store.write("src/payments.rs", "pub fn pay(amount: u32) -> u32 {\n    amount\n}\n");
    store.write(
        "stone/tasks/CS-2.md",
        &task("Add payments endpoint", "in-progress", "arch/shop/api", ""),
    );
    shas.push(store.git_commit("feat: add payments endpoint\n\nRefs: CS-2", "2026-03-05T09:00:00+00:00"));

    store.write("src/store.rs", "pub fn save(id: u32) -> u32 {\n    id\n}\n");
    store.write(
        "stone/tasks/CS-4.md",
        &task("Add order store", "in-progress", "arch/shop/store", ""),
    );
    shas.push(store.git_commit("feat: add the order store\n\nRefs: CS-4", "2026-03-10T09:00:00+00:00"));

    store.write(
        "src/orders.rs",
        "pub fn total(qty: u32) -> u32 {\n    qty * 10 + 5\n}\n",
    );
    shas.push(store.git_commit("fix: charge a flat fee", "2026-03-15T09:00:00+00:00"));

    store.write("src/refunds.rs", "pub fn refund(amount: u32) -> u32 {\n    amount\n}\n");
    store.write(
        "stone/plans/refunds.md",
        "---\ntype: plan\ntitle: Refunds\nstatus: active\n---\n",
    );
    store.write(
        "stone/tasks/CS-3.md",
        &task(
            "Add refunds endpoint",
            "in-progress",
            "arch/shop/api",
            "links: [ADR-1]\nplan: plans/refunds\n",
        ),
    );
    shas.push(store.git_commit("feat: add refunds endpoint\n\nRefs: CS-3", "2026-03-20T09:00:00+00:00"));

    for (id, title) in [("CS-1", "Add orders endpoint"), ("CS-2", "Add payments endpoint")] {
        store.write(
            &format!("stone/tasks/{id}.md"),
            &task(title, "done", "arch/shop/api", ""),
        );
    }
    store.write(
        "stone/tasks/CS-4.md",
        &task("Add order store", "done", "arch/shop/store", ""),
    );
    store.write("stone/decisions/ADR-1.md", &decision("accepted"));
    shas.push(store.git_commit("docs: close the first tasks", "2026-03-25T09:00:00+00:00"));

    store.write(
        "src/orders.rs",
        "pub fn total(qty: u32) -> u32 {\n    qty * 10 + 5\n}\npub const MAX: u32 = 99;\n",
    );
    shas.push(store.git_commit("fix: round order totals (CS-1)", "2026-04-01T09:00:00+00:00"));

    store.write("src/retries.rs", "pub fn retry(id: u32) -> u32 {\n    id\n}\n");
    store.write(
        "stone/tasks/CS-5.md",
        &task("Add retries endpoint", "review", "arch/shop/api", ""),
    );
    shas.push(store.git_commit("wip: retry refunds\n\nRefs: CS-5", "2026-04-05T09:00:00+00:00"));
    (store, shas)
}

#[test]
fn why_names_the_task_and_commit_behind_a_line() {
    let (store, shas) = shop();
    let repo = store.repo();

    // Line 1 is still the one the orders commit wrote.
    let found = why(&repo, "src/orders.rs", Some(1), None).unwrap();
    let commits: Vec<&str> = found.commits.iter().map(|c| c.sha.as_str()).collect();
    assert_eq!(commits, [shas[1].as_str()]);
    assert!(found.tasks.iter().any(|t| t.id == "CS-1"), "{:?}", found.tasks);
}

#[test]
fn history_lists_the_commits_of_an_item() {
    let (store, shas) = shop();
    let repo = store.repo();

    // A task lists the commits of its file, and the commits tied to it by trailer or by id.
    let found = history(&repo, "CS-1", &HistoryOpts::default()).unwrap();
    let listed: Vec<&str> = found.entries.iter().map(|e| e.sha.as_str()).collect();
    for sha in [&shas[1], &shas[6], &shas[7]] {
        assert!(listed.contains(&sha.as_str()), "{sha} missing from {listed:?}");
    }
}
