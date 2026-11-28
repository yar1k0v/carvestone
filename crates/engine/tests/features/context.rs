//! `stone context`: a question or an id walked top-down.

use carvestone_engine::answer::{Answer, Level};
use carvestone_engine::context::context;

use crate::support::Store;

fn task(status: &str) -> String {
    format!(
        "---\ntype: task\ntitle: Work item\nstatus: {status}\nfeature: docs/feat\n---\n\n## Description\n\nChange the station code.\n"
    )
}

fn component(title: &str) -> String {
    format!(
        "---\ntype: component\ntitle: {title}\n---\n\n## Responsibilities\n\nKeeps the {title} records.\n\n## Uses\n\nThe api container.\n"
    )
}

fn store() -> Store {
    let store = Store::new();
    store.write(
        "stone/docs/biz.md",
        "---\ntype: doc\ntitle: Business\nlevel: business\nlinks: [docs/prod]\n---\n\n## Why\n\nPeople pay for a quick bike ride.\n",
    );
    store.write(
        "stone/docs/prod.md",
        "---\ntype: doc\ntitle: Product\nlevel: product\nlinks: [docs/feat]\n---\n\n## Why\n\nA bike share for the city.\n",
    );
    store.write(
        "stone/docs/feat.md",
        "---\ntype: doc\ntitle: Ride booking\ndescription: Riders book a bike from a station.\nlevel: feature\ncomponents: [arch/app/api/rides, arch/app/api/pay]\nlinks: [ADR-1]\n---\n\n## Why\n\nRiders book a bike in two taps.\n",
    );
    store.write("stone/arch/app.md", "---\ntype: system\ntitle: App\n---\n");
    store.write("stone/arch/app/api.md", "---\ntype: container\ntitle: Api\n---\n");
    store.write("stone/arch/app/api/rides.md", &component("rides"));
    store.write("stone/arch/app/api/pay.md", &component("pay"));
    store.write(
        "stone/decisions/ADR-1.md",
        "---\ntype: decision\ntitle: Pay later\nstatus: accepted\n---\n\n## Decision\n\nCharge at the end of the ride.\n",
    );
    for (id, status) in [
        ("CS-1", "todo"),
        ("CS-2", "done"),
        ("CS-3", "todo"),
        ("CS-4", "todo"),
        ("CS-5", "todo"),
    ] {
        store.write(&format!("stone/tasks/{id}.md"), &task(status));
    }
    store
}

/// The ids of one level, in path order.
fn ids(answer: &Answer, level: Level) -> Vec<&str> {
    answer
        .path
        .iter()
        .filter(|item| item.level == level)
        .map(|item| item.id.as_str())
        .collect()
}

#[test]
fn a_question_finds_its_feature_with_the_product_and_business_above() {
    let store = store();
    let repo = store.repo();
    let answer = context(&repo, "book bike").unwrap();
    assert_eq!(ids(&answer, Level::Feature).first(), Some(&"docs/feat"));
    assert!(ids(&answer, Level::Product).contains(&"docs/prod"));
    assert!(ids(&answer, Level::Business).contains(&"docs/biz"));
}
