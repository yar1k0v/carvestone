//! The drill-down map (M-24): health signals per line, a drill command on every line, the
//! missing-link warnings of `stone check`, and the prefetched brief of the likely next task.

use carvestone_engine::project_tree::render_tree;
use carvestone_engine::session_hook::{HookContext, respond};
use carvestone_engine::timeline::Date;

use crate::support::Store;

fn task(title: &str, status: &str, extra: &str) -> String {
    format!(
        "---\ntype: task\ntitle: {title}\nstatus: {status}\n{extra}---\n\n## Description\n\nWork on {title}.\n\n## Acceptance criteria\n\n- [ ] `cargo test` passes\n"
    )
}

/// A product with two features: Booking is linked all the way down, Billing names no components
/// and has no task. The Api component names code; the Ledger component does not.
fn store() -> Store {
    let store = Store::new();
    store.write(
        "stone/docs/prod.md",
        "---\ntype: doc\ntitle: Product\nlevel: product\n---\n\n## Why\n\nBikes.\n",
    );
    store.write(
        "stone/docs/booking.md",
        "---\ntype: doc\ntitle: Booking\nlevel: feature\ncomponents: [arch/app/api]\n---\n\n## Why\n\nBook a bike.\n",
    );
    store.write(
        "stone/docs/billing.md",
        "---\ntype: doc\ntitle: Billing\nlevel: feature\n---\n\n## Why\n\nCharge a ride.\n",
    );
    store.write("stone/arch/app.md", "---\ntype: system\ntitle: App\n---\n");
    store.write(
        "stone/arch/app/api.md",
        "---\ntype: container\ntitle: Api\ncode: ['src/api/**']\n---\n",
    );
    store.write("stone/arch/app/ledger.md", "---\ntype: container\ntitle: Ledger\n---\n");
    store.write("src/api/main.rs", "fn main() {}\n");
    store.write(
        "stone/tasks/CS-1.md",
        &task("Book a bike", "in-progress", "feature: docs/booking\n"),
    );
    store.write(
        "stone/tasks/CS-2.md",
        &task(
            "Cancel a booking",
            "todo",
            "feature: docs/booking\ndepends_on: [CS-1]\n",
        ),
    );
    store.write(
        "stone/tasks/CS-3.md",
        &task("Show the map", "review", "feature: docs/booking\n"),
    );
    store
}

fn today() -> Date {
    Date::new(2026, 11, 29).unwrap()
}

#[test]
fn check_warns_about_each_missing_link_and_stops_once_it_is_filled() {
    let store = store();
    let repo = store.repo();
    let coverage = |repo: &carvestone_engine::Repo| -> Vec<String> {
        repo.check_on(today())
            .unwrap()
            .into_iter()
            .filter(|p| p.rule == "coverage")
            .map(|p| format!("{}: {}", p.path, p.message))
            .collect()
    };
    let found = coverage(&repo);
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("stone/docs/billing.md") && p.contains("names no components"))
    );
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("stone/docs/billing.md") && p.contains("no task"))
    );
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("stone/arch/app/ledger.md") && p.contains("names no code"))
    );
    // Every warning names the command that fills the link.
    assert!(found.iter().all(|p| p.contains("`stone ")), "{found:#?}");

    store.write(
        "stone/docs/billing.md",
        "---\ntype: doc\ntitle: Billing\nlevel: feature\ncomponents: [arch/app/ledger]\n---\n\n## Why\n\nCharge a ride.\n",
    );
    store.write(
        "stone/tasks/CS-4.md",
        &task("Charge a ride", "todo", "feature: docs/billing\n"),
    );
    // A data store needs no code of its own.
    store.write(
        "stone/arch/app/ledger.md",
        "---\ntype: container\ntitle: Ledger\nkind: store\n---\n",
    );
    let repo = store.repo();
    assert_eq!(coverage(&repo), Vec::<String>::new());
}

#[test]
fn health_tags_blocked_work_missing_links_and_stale_items() {
    let store = store();
    store.write(
        "stone/docs/guide.md",
        "---\ntype: doc\ntitle: Guide\nlevel: feature\ncomponents: [arch/app/api]\nstale_after: 2026-01-01\n---\n\n## Why\n\nOld.\n",
    );
    store.write(
        "stone/tasks/CS-5.md",
        &task("Write the guide", "todo", "feature: docs/guide\n"),
    );
    let repo = store.repo();
    let snapshot = repo.snapshot().unwrap();
    let health = repo.health_on(&snapshot, today());
    assert_eq!(health.of("CS-2"), ["blocked"]);
    assert!(health.of("CS-1").is_empty(), "{:?}", health.of("CS-1"));
    assert_eq!(health.of("docs/booking"), ["blocked 1"]);
    assert_eq!(health.of("docs/billing"), ["no components", "no tasks"]);
    assert_eq!(health.of("arch/app/ledger"), ["no code"]);
    assert_eq!(health.of("docs/guide"), ["stale"]);
}

#[test]
fn every_tree_line_but_a_header_ends_with_its_drill_command() {
    let store = store();
    // A component no item has gets `missing` and no drill that would fail.
    store.write(
        "stone/docs/booking.md",
        "---\ntype: doc\ntitle: Booking\nlevel: feature\ncomponents: [arch/app/api, arch/app/gone]\n---\n\n## Why\n\nBook a bike.\n",
    );
    let repo = store.repo();
    let tree = repo.project_tree().unwrap();
    let text = render_tree(&tree, 10_000);
    let printed: Vec<&str> = text.lines().collect();
    for (line, shown) in tree.lines.iter().zip(&printed) {
        match (&line.id, &line.drill) {
            (Some(id), Some(drill)) => {
                assert_eq!(drill, &format!("stone brief {id}"));
                assert!(shown.ends_with(&format!("`{drill}`")), "{shown}");
                // The JSON text keeps its old form, ending with the id.
                assert!(line.text.ends_with(id.as_str()), "{}", line.text);
            }
            (Some(id), None) => {
                assert_eq!(id, "arch/app/gone");
                assert_eq!(line.signals, ["missing"]);
            }
            (None, _) => assert_eq!(line.kind, "header", "{line:?}"),
        }
    }
    assert!(
        text.contains("feature  Billing  [no components, no tasks]  `stone brief docs/billing`"),
        "{text}"
    );
    // A feature's components are one line each, so each carries its own drill.
    assert!(text.contains("container  Api  `stone brief arch/app/api`"), "{text}");
    assert!(text.contains("component  [missing]"), "{text}");
    assert!(
        text.contains("task  Cancel a booking  todo  [blocked]  `stone brief CS-2`"),
        "{text}"
    );
}

#[test]
fn the_default_map_carries_signals_and_drills_too() {
    let store = store();
    let repo = store.repo();
    let map = repo.project_map().unwrap();
    let billing = map.features.iter().find(|doc| doc.id == "docs/billing").unwrap();
    assert_eq!(billing.signals, ["no components", "no tasks"]);
    assert_eq!(billing.drill, "stone brief docs/billing");
    let review = &map.review[0];
    assert_eq!(
        (review.id.as_str(), review.drill.as_str()),
        ("CS-3", "stone brief CS-3")
    );
}

#[test]
fn prefetch_picks_the_task_in_progress_and_fits_its_budget() {
    let store = store();
    let repo = store.repo();
    let found = repo.prefetch(400).unwrap().expect("a task is in progress");
    assert_eq!((found.id.as_str(), found.why.as_str()), ("CS-1", "in progress"));
    assert!(
        found.text.starts_with("Likely next (in progress): `stone brief CS-1`"),
        "{}",
        found.text
    );
    assert!(found.text.contains("Book a bike"), "{}", found.text);
    assert!(
        carvestone_engine::tiers::tokens(&found.text) <= 400 + 40,
        "{}",
        found.text
    );

    // Too small a budget keeps only the pointer.
    let pointer = repo.prefetch(30).unwrap().unwrap();
    assert_eq!(pointer.text, "Likely next (in progress): `stone brief CS-1`");

    // With nothing in progress the task in review comes next; with no open task, nothing.
    store.write(
        "stone/tasks/CS-1.md",
        &task("Book a bike", "done", "feature: docs/booking\n"),
    );
    assert_eq!(store.repo().prefetch(400).unwrap().unwrap().id, "CS-3");
    for id in ["CS-2", "CS-3"] {
        store.write(&format!("stone/tasks/{id}.md"), &task("Gone", "done", ""));
    }
    assert_eq!(store.repo().prefetch(400).unwrap(), None);
}

#[test]
fn session_start_carries_the_prefetched_drill() {
    let store = store();
    let project = store.repo();
    let cx = HookContext {
        project: Some(&project),
        bank: None,
        program: "stone",
    };
    let payload = serde_json::json!({"hook_event_name": "SessionStart"});
    let line = respond("claude-code", "session-start", &payload, &cx).expect("an answer");
    assert!(line.contains("Likely next (in progress): `stone brief CS-1`"), "{line}");
}
