//! Product workspace: one stone over a product whose code lives in several git repos.

use carvestone_engine::code::{CodeQuery, find, uses};
use carvestone_engine::code_find::Occurrence;
use carvestone_engine::search::Hit;
use carvestone_engine::session_hook;
use carvestone_engine::why::why;

use crate::support::Store;

fn query(target: &str) -> CodeQuery {
    CodeQuery {
        target: target.into(),
        ..CodeQuery::default()
    }
}

fn paths(hits: &[Hit]) -> Vec<&str> {
    hits.iter().map(|hit| hit.path.as_str()).collect()
}

fn found_paths(hits: &[Occurrence]) -> Vec<&str> {
    hits.iter().map(|hit| hit.path.as_str()).collect()
}

/// A product root with no git of its own and the files of three repos: `stone/`, `api/` and
/// `portal/`, none committed yet. The portal crate depends on the api crate and calls
/// `api::orders::total` from `checkout`.
fn files() -> Store {
    let store = Store::new();
    store.write(
        "stone/config.yml",
        "project: t\ntask_prefix: CS\ncode_roots: [api/, portal/]\n",
    );
    store.write("api/Cargo.toml", "[package]\nname = \"api\"\nversion = \"0.1.0\"\n");
    store.write("api/src/lib.rs", "pub mod orders;\n");
    store.write(
        "api/src/orders.rs",
        "pub fn total(qty: u32) -> u32 {\n    qty * 10\n}\n",
    );
    store.write(
        "portal/Cargo.toml",
        "[package]\nname = \"portal\"\nversion = \"0.1.0\"\n\n[dependencies]\napi = { path = \"../api\" }\n",
    );
    store.write("portal/src/lib.rs", "pub mod cart;\n");
    store.write(
        "portal/src/cart.rs",
        "use api::orders::total;\n\npub fn checkout() -> u32 {\n    total(2)\n}\n",
    );
    store
}

fn commit(store: &Store, dirs: &[&str]) {
    for dir in dirs {
        store.git_commit_in(dir, "feat: start", "2026-03-01T09:00:00+00:00");
    }
}

/// The same product with each folder its own git repo.
fn product() -> Store {
    let store = files();
    commit(&store, &["stone", "api", "portal"]);
    store
}

#[test]
fn code_in_every_repo_is_found_from_the_product_root_and_a_use_crosses_repos() {
    let store = product();
    let repo = store.repo();

    let total = find(&repo, &query("total")).unwrap();
    assert!(found_paths(&total.hits).contains(&"api/src/orders.rs"));
    let checkout = find(&repo, &query("checkout")).unwrap();
    assert!(found_paths(&checkout.hits).contains(&"portal/src/cart.rs"));
    let used = uses(&repo, &query("total")).unwrap();
    assert!(paths(&used.hits).contains(&"portal/src/cart.rs"));
}

#[test]
fn a_repo_git_cannot_read_is_reported_and_the_other_still_answers() {
    let store = files();
    commit(&store, &["stone", "api"]);
    // A `.git` file that points nowhere, as a broken worktree or submodule leaves behind.
    store.write("portal/.git", "gitdir: elsewhere\n");
    let repo = store.repo();

    assert!(repo.check().unwrap().iter().any(|p| p.rule == "git"));
    let found = why(&repo, "api/src/orders.rs", Some(1), None).unwrap();
    assert_eq!(found.commits.len(), 1);
    assert!(!find(&repo, &query("total")).unwrap().hits.is_empty());
    assert!(!find(&repo, &query("checkout")).unwrap().hits.is_empty());
}

#[test]
fn the_session_hook_is_added_once_and_keeps_the_settings() {
    let cmd = session_hook::session_command("stone");
    let apply = |text: &str| session_hook::apply(text, &cmd);
    let mine = r#"{"permissions":{"allow":["Bash(ls)"]},"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"echo hi"}]}]}}"#;

    let merged = apply(mine).unwrap();
    let value: serde_json::Value = serde_json::from_str(&merged).unwrap();
    assert_eq!(value["permissions"]["allow"][0], "Bash(ls)");
    let entries = value["hooks"]["SessionStart"].as_array().unwrap();
    assert_eq!(entries.len(), 2, "{merged}");
    assert_eq!(entries[0]["hooks"][0]["command"], "echo hi");

    // A second run changes nothing, and a file that is not a settings object is refused.
    assert_eq!(apply(merged.as_str()).unwrap(), merged);
    assert!(apply("[1]").is_err());
}
