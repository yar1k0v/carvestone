//! Optional harness hooks: what SessionStart and UserPromptSubmit answer, and that a hook fails
//! open. Every bank is a temp folder opened with `memory::open_at`; no test reads STONE_MEMORY or
//! touches a harness's settings or a home folder.

use carvestone_engine::memory::{self, NewMemory};
use carvestone_engine::session_hook::{HookContext, respond};
use serde_json::json;

use crate::support::Store;

fn lesson(title: &str, kind: &str) -> NewMemory {
    NewMemory {
        title: title.into(),
        kind: kind.into(),
        scope: "team".into(),
        body: title.into(),
        ..Default::default()
    }
}

/// The context text of a hook answer; the answer must be one JSON line.
fn context(answer: Option<String>) -> Option<String> {
    let line = answer?;
    let value: serde_json::Value = serde_json::from_str(&line).expect("one JSON line");
    value["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .map(str::to_string)
}

#[test]
fn session_start_gives_the_rules_not_the_facts_and_a_hook_fails_open() {
    let store = Store::new();
    let project = store.repo();
    let banks = Store::new();
    let bank = memory::open_at(&banks.path("bank")).unwrap();
    let rule = memory::write(&bank, &lesson("never edit stone files by hand", "rule"))
        .unwrap()
        .to_string();
    let fact = memory::write(&bank, &lesson("the store lock waits 30 s", "fact"))
        .unwrap()
        .to_string();
    let payload = json!({"hook_event_name": "SessionStart", "source": "startup"});
    let cx = HookContext {
        project: Some(&project),
        bank: Some(&bank),
        program: "stone",
    };
    for harness in ["claude-code", "codex"] {
        let text = context(respond(harness, "session-start", &payload, &cx)).expect(harness);
        assert!(text.contains(&rule), "{text}");
        assert!(!text.contains(&fact), "{text}");
    }

    // Bad input, an unknown harness or event, and no project all answer nothing.
    let empty = json!({});
    let no_project = HookContext { project: None, ..cx };
    let fails_open = [
        respond("claude-code", "user-prompt-submit", &empty, &cx),
        respond("pi", "session-start", &empty, &cx),
        respond("claude-code", "Stop", &payload, &cx),
        respond("claude-code", "session-start", &payload, &no_project),
    ];
    assert!(fails_open.iter().all(Option::is_none), "{fails_open:?}");
}
