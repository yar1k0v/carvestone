//! Read hook: a Read of an indexed file or a Grep for a known name gets a note naming the stone
//! command that answers it; anything else gets nothing.

use carvestone_engine::read_hook::advise;
use serde_json::json;

use crate::support::Store;

/// `start` calls `app::run`, which calls `util::helper`; code under `src/`.
fn rust_project() -> Store {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");
    store.write("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n");
    store.write(
        "src/lib.rs",
        "pub mod app;\npub mod util;\n\npub fn start() -> u32 {\n    app::run()\n}\n",
    );
    store.write("src/util.rs", "pub fn helper() -> u32 {\n    1\n}\n");
    store.write(
        "src/app.rs",
        "use crate::util::helper;\n\npub fn run() -> u32 {\n    helper()\n}\n",
    );
    store.write("README.md", "# demo\n");
    store
}

#[test]
fn read_and_grep_get_a_note_only_when_the_index_answers() {
    let store = rust_project();
    let repo = store.repo();
    let absolute = store.path("src/util.rs").display().to_string();
    let outline = "stone indexes src/util.rs: `stone code outline src/util.rs` lists its symbols with line ranges; then Read only the range you need.";
    let find = "`stone code find helper` answers this from the index.";
    let rows: [(&str, serde_json::Value, Option<&str>); 8] = [
        (
            "read indexed file",
            json!({"tool_name": "Read", "tool_input": {"file_path": "src/util.rs"}}),
            Some(outline),
        ),
        (
            "read absolute path under root",
            json!({"tool_name": "Read", "tool_input": {"file_path": absolute}}),
            Some(outline),
        ),
        (
            "read unindexed file",
            json!({"tool_name": "Read", "tool_input": {"file_path": "README.md"}}),
            None,
        ),
        (
            "read outside the root",
            json!({"tool_name": "Read", "tool_input": {"file_path": "/nowhere/src/util.rs"}}),
            None,
        ),
        (
            "grep known name",
            json!({"tool_name": "Grep", "tool_input": {"pattern": "helper"}}),
            Some(find),
        ),
        (
            "grep regex",
            json!({"tool_name": "Grep", "tool_input": {"pattern": "help.*er"}}),
            None,
        ),
        (
            "grep unknown name",
            json!({"tool_name": "Grep", "tool_input": {"pattern": "nothing_here"}}),
            None,
        ),
        (
            "other tool",
            json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
            None,
        ),
    ];
    for (case, input, want) in rows {
        assert_eq!(advise(&repo, &input, "stone").as_deref(), want, "{case}");
    }
}
