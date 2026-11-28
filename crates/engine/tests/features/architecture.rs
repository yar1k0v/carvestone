//! Architecture: `scan` and `connect`, over one small shop.

use carvestone_engine::scan::{ScanOpts, scan};

use crate::support::Store;

const CARGO: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n";

const API: &str = "---\ntype: container\ntitle: Api\nparent: arch/shop\ntechnology: Rust\ndescription: Serves orders.\nuses: [arch/shop/store]\ncode: [src/api.rs, src/lib.rs]\n---\n\n## Uses\n\n- [[arch/shop/store]]: Saves orders\n";
const STORE: &str =
    "---\ntype: container\ntitle: Store\nparent: arch/shop\ntechnology: SQLite\ncode: [src/store.rs]\n---\n";
const HANDLERS: &str = "---\ntype: component\ntitle: Handlers\nparent: arch/shop/api\ncode: [src/handlers.rs]\n---\n";

/// A shop with two containers and one component. `src/api.rs` calls `src/store.rs` and
/// `src/jobs.rs` calls it too, but nothing owns `jobs.rs`. The component owns `src/handlers.rs`.
/// The crate root `src/lib.rs` has to be there for the calls to resolve; the api owns it.
fn shop() -> Store {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");
    store.write(
        "stone/arch/shop.md",
        "---\ntype: system\ntitle: Shop\ndescription: Sells things online.\n---\n\n## Context\n\n```mermaid\nC4Context\n  title Shop\n  Rel(api, store, \"reads orders\")\n```\n",
    );
    store.write("stone/arch/shop/api.md", API);
    store.write("stone/arch/shop/store.md", STORE);
    store.write("stone/arch/shop/api/handlers.md", HANDLERS);
    store.write("Cargo.toml", CARGO);
    store.write(
        "src/lib.rs",
        "pub mod api;\npub mod handlers;\npub mod jobs;\npub mod store;\n",
    );
    store.write("src/handlers.rs", "pub fn ping() -> u32 {\n    0\n}\n");
    store.write("src/store.rs", "pub fn save() -> u32 {\n    1\n}\n");
    store.write(
        "src/api.rs",
        "use crate::store::save;\n\npub fn handle() -> u32 {\n    save()\n}\n",
    );
    store.write(
        "src/jobs.rs",
        "use crate::store::save;\n\npub fn nightly() -> u32 {\n    save()\n}\n",
    );
    store.git_track();
    store
}

const FILES: &str = "---\ntype: component\ntitle: Files\nparent: arch/shop/store\n---\n";

#[test]
fn scan_writes_a_draft_for_code_no_component_owns() {
    let store = shop();
    let repo = store.repo();

    let dry = scan(
        &repo,
        &ScanOpts {
            dry_run: true,
            ..ScanOpts::default()
        },
    )
    .unwrap();
    assert_eq!(dry.entries.len(), 1);
    assert!(!store.exists("stone/arch/scan"));

    let report = scan(&repo, &ScanOpts::default()).unwrap();
    assert_eq!(report.written, 1);
    let key = report.entries[0].0.clone();
    let text = store.read(&format!("stone/{key}"));
    // Only the file nobody owns is drafted.
    assert!(text.contains("src/jobs.rs"), "{text}");
    assert!(!text.contains("src/handlers.rs"), "{text}");

    // A second scan over the same code writes nothing.
    let again = scan(&repo, &ScanOpts::default()).unwrap();
    assert_eq!(again.written, 0);
    assert_eq!(store.read(&format!("stone/{key}")), text);
}

#[test]
fn connect_writes_the_uses_entry_and_a_repeat_changes_nothing() {
    let store = shop();
    store.write("stone/arch/shop/store/files.md", FILES);
    let repo = store.repo();
    let (from, to) = ("arch/shop/api/handlers", "arch/shop/store/files");

    let first = repo.connect(from, to, "Writes blobs", None, false).unwrap();
    assert!(first.changed);
    let text = store.read("stone/arch/shop/api/handlers.md");
    assert!(text.contains(to), "{text}");

    let again = repo.connect(from, to, "Writes blobs", None, false).unwrap();
    assert!(!again.changed);
    assert_eq!(store.read("stone/arch/shop/api/handlers.md"), text);
}

#[test]
fn connect_refuses_a_part_that_is_not_in_the_store() {
    let store = shop();
    let repo = store.repo();
    let before = store.read("stone/arch/shop/api.md");
    let (api, nope) = ("arch/shop/api", "arch/shop/nope");

    assert!(repo.connect(api, nope, "Saves", None, false).is_err());
    assert!(repo.connect(nope, api, "Saves", None, false).is_err());
    assert_eq!(store.read("stone/arch/shop/api.md"), before);
}
