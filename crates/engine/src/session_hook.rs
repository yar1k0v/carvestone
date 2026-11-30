//! Optional harness hooks. Skills come first, since not every harness has hooks; a hook is opt-in.
//!
//! `stone hook <harness> <event>` answers a Claude Code or Codex hook from its JSON on stdin:
//! SessionStart gets the project map and the memory rules, UserPromptSubmit gets a few memories
//! that match the prompt. Any other harness or event, and any error, gets nothing, so a hook never
//! blocks. [`snippet`] is what `stone hook install <harness> --dry-run` prints to paste.
//!
//! The Claude Code SessionStart hook can also be written into the user's `.claude/settings.json`
//! (`stone init --session-hook`, `stone map --install-hook`): the merge keeps every other key, the
//! order of the file and its line endings (CRLF stays CRLF), and a second run writes nothing.

use crate::memory;
use crate::memory_recall::{self, RecallQuery, Recalled};
use crate::project_tree::render_tree;
use crate::repo::{EngineError, Repo};
use crate::tiers::tokens;

/// Where Claude Code reads the hooks of a project.
pub const SETTINGS: &str = ".claude/settings.json";

/// A prompt shorter than this gets no memories.
pub const MIN_PROMPT_CHARS: usize = 20;
/// Memories a prompt gets at most.
pub const PROMPT_RECALL: usize = 3;
/// Tokens the prompt answer may take.
pub const PROMPT_BUDGET: usize = 400;
/// Tokens the map at session start may take.
pub const SESSION_MAP_BUDGET: usize = 400;
/// Tokens the memory rules at session start may take.
pub const SESSION_RULES_BUDGET: usize = 300;
/// Tokens of the prefetched brief at session start.
pub const SESSION_PREFETCH_BUDGET: usize = 300;

/// The command the Claude Code SessionStart hook runs.
pub fn session_command(program: &str) -> String {
    format!("{program} hook claude-code session-start")
}

/// `text` with a SessionStart hook that runs `command`: unchanged when a stone session hook is
/// already there, an older `stone map` hook rewritten in place to `command`, else one added.
/// `Err` names the key whose JSON type is wrong.
pub fn apply(text: &str, command: &str) -> Result<String, String> {
    let mut value: serde_json::Value = if text.trim().is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(text).map_err(|e| format!("it is not valid JSON: {e}"))?
    };
    let root = value.as_object_mut().ok_or("the root is not a JSON object")?;
    let hooks = root.entry("hooks").or_insert_with(|| serde_json::json!({}));
    let hooks = hooks.as_object_mut().ok_or("`hooks` is not a JSON object")?;
    let sessions = hooks.entry("SessionStart").or_insert_with(|| serde_json::json!([]));
    let sessions = sessions
        .as_array_mut()
        .ok_or("`hooks.SessionStart` is not a JSON array")?;
    let mut present = false;
    for entry in &*sessions {
        let entry_hooks = entry
            .get("hooks")
            .and_then(serde_json::Value::as_array)
            .ok_or("a `hooks.SessionStart` entry has no `hooks` array")?;
        present |= entry_hooks.iter().any(runs_stone_session);
    }
    if present {
        return Ok(text.to_string());
    }
    let old = sessions.iter_mut().find_map(|entry| {
        entry
            .get_mut("hooks")
            .and_then(serde_json::Value::as_array_mut)
            .and_then(|hooks| hooks.iter_mut().find(|hook| runs_stone_map(hook)))
    });
    match old {
        Some(hook) => hook["command"] = serde_json::Value::String(command.to_string()),
        None => sessions.push(serde_json::json!({
            "hooks": [{ "type": "command", "command": command }]
        })),
    }
    let mut out = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    out.push('\n');
    // The user's file keeps its line endings; the printed JSON has no `\r` of its own.
    if text.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    Ok(out)
}

/// Whether one hook entry runs the stone session hook command.
fn runs_stone_session(hook: &serde_json::Value) -> bool {
    hook_command(hook).is_some_and(|command| command.ends_with("hook claude-code session-start"))
}

/// Whether one hook entry runs an older `stone map` session hook.
fn runs_stone_map(hook: &serde_json::Value) -> bool {
    hook_command(hook).is_some_and(|command| command.ends_with("stone map") || command.ends_with("stone.exe map"))
}

fn hook_command(hook: &serde_json::Value) -> Option<&str> {
    hook.get("command").and_then(serde_json::Value::as_str).map(str::trim)
}

/// What `write_session_hook` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionHook {
    /// The file the hook belongs in.
    pub file: String,
    /// False when the file already ran a stone session hook.
    pub changed: bool,
}

impl Repo {
    /// Adds the SessionStart hook that runs `session_command(program)` to `.claude/settings.json`
    /// at the repository root.
    pub fn write_session_hook(&self, program: &str) -> Result<SessionHook, EngineError> {
        let command = session_command(program);
        let path = self.store.layout.root.join(SETTINGS);
        let changed = self.rewrite_root_file(&path, SETTINGS, |text| {
            apply(text, &command).map_err(|why| {
                EngineError::Invalid(format!(
                    "{SETTINGS}: {why}; nothing was written. Add a SessionStart hook with the command `{command}` by hand"
                ))
            })
        })?;
        Ok(SessionHook {
            file: SETTINGS.to_string(),
            changed,
        })
    }
}

/// The harnesses stone answers hooks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Harness {
    ClaudeCode,
    Codex,
}

impl Harness {
    /// `claude-code` or `codex`; anything else has no hooks.
    pub fn parse(name: &str) -> Option<Harness> {
        match name {
            "claude-code" => Some(Harness::ClaudeCode),
            "codex" => Some(Harness::Codex),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Harness::ClaudeCode => "claude-code",
            Harness::Codex => "codex",
        }
    }
}

/// The hook events stone answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    SessionStart,
    UserPromptSubmit,
}

impl HookEvent {
    /// The event in any case, with or without `-` and `_`: `session-start` and `SessionStart` both
    /// work.
    pub fn parse(name: &str) -> Option<HookEvent> {
        let key: String = name
            .chars()
            .filter(|c| *c != '-' && *c != '_')
            .collect::<String>()
            .to_ascii_lowercase();
        match key.as_str() {
            "sessionstart" => Some(HookEvent::SessionStart),
            "userpromptsubmit" => Some(HookEvent::UserPromptSubmit),
            _ => None,
        }
    }

    /// The name the harness uses.
    pub fn as_str(self) -> &'static str {
        match self {
            HookEvent::SessionStart => "SessionStart",
            HookEvent::UserPromptSubmit => "UserPromptSubmit",
        }
    }
}

/// What a hook can open: the project, the memory store, and how the agent calls stone.
#[derive(Clone, Copy)]
pub struct HookContext<'a> {
    pub project: Option<&'a Repo>,
    pub bank: Option<&'a Repo>,
    pub program: &'a str,
}

/// The one JSON line a hook prints, or `None` when it prints nothing: an unknown harness or event,
/// nothing to say, or any error (a hook fails open). Never a `decision` key, so it never blocks.
pub fn respond(harness: &str, event: &str, payload: &serde_json::Value, cx: &HookContext) -> Option<String> {
    Harness::parse(harness)?;
    let event = HookEvent::parse(event)?;
    let text = match event {
        HookEvent::SessionStart => session_text(cx)?,
        HookEvent::UserPromptSubmit => prompt_text(payload, cx)?,
    };
    Some(
        serde_json::json!({
            "hookSpecificOutput": { "hookEventName": event.as_str(), "additionalContext": text }
        })
        .to_string(),
    )
}

/// The project's name for memory scopes; empty keeps only personal and team.
fn project_name(project: &Repo) -> &str {
    project.store.config.project.as_str()
}

/// The map, then the memory rules that fit, then how to recall and remember.
fn session_text(cx: &HookContext) -> Option<String> {
    let project = cx.project?;
    let tree = project.project_tree().ok()?;
    let mut parts = vec![render_tree(&tree, SESSION_MAP_BUDGET).trim().to_string()];
    // The most likely first drill, so a small model need not spend a turn on it.
    if let Ok(Some(prefetch)) = project.prefetch(SESSION_PREFETCH_BUDGET) {
        parts.push(prefetch.text);
    }
    let banks: Vec<&Repo> = [Some(project), cx.bank].into_iter().flatten().collect();
    if let Ok(memories) = memory::list_in(&banks, None, Some(project_name(project))) {
        let mut rules = vec!["Rules:".to_string()];
        let mut used = tokens("Rules:");
        for memory in memories.into_iter().filter(|m| m.kind == "rule") {
            let line = memory_recall::lines(&Recalled { memory, replaced: None });
            let cost = tokens(&line) + 1;
            if used + cost > SESSION_RULES_BUDGET {
                break;
            }
            used += cost;
            rules.push(line);
        }
        if rules.len() > 1 {
            parts.push(rules.join("\n"));
        }
    }
    parts.push(format!(
        "Memory: `{p} recall \"<words>\"` finds past lessons; `{p} remember \"<text>\" --category <c>` saves one.",
        p = cx.program
    ));
    Some(parts.join("\n"))
}

/// Up to [`PROMPT_RECALL`] memories that match a prompt of [`MIN_PROMPT_CHARS`] or more, within
/// [`PROMPT_BUDGET`]; none matched, or no memory store, gives `None`.
fn prompt_text(payload: &serde_json::Value, cx: &HookContext) -> Option<String> {
    let prompt = payload.get("prompt")?.as_str()?.trim();
    if prompt.chars().count() < MIN_PROMPT_CHARS {
        return None;
    }
    let banks: Vec<&Repo> = [cx.project, cx.bank].into_iter().flatten().collect();
    if banks.is_empty() {
        return None;
    }
    let mut out = format!(
        "Memories that may apply (`{} recall \"<words>\"` finds more):",
        cx.program
    );
    let query = RecallQuery {
        text: prompt.to_string(),
        project: cx
            .project
            .map(|p| project_name(p).to_string())
            .filter(|p| !p.is_empty()),
        limit: PROMPT_RECALL,
        budget: Some(PROMPT_BUDGET.saturating_sub(tokens(&out) + 1)),
        ..Default::default()
    };
    let found = memory_recall::recall_in(&banks, &query).ok()?;
    let mut shown = 0;
    for recalled in &found.shown {
        let line = memory_recall::lines(recalled);
        // Recall always shows one memory; the hook keeps its cap even then.
        if tokens(&out) + tokens(&line) + 1 > PROMPT_BUDGET {
            break;
        }
        out.push('\n');
        out.push_str(&line);
        shown += 1;
    }
    (shown > 0).then_some(out)
}

/// The file a harness reads its hooks from, and the `hooks` object to paste into it.
pub fn snippet(harness: Harness, program: &str) -> (&'static str, serde_json::Value) {
    let name = harness.name();
    let command = |event: &str| format!("{program} hook {name} {event}");
    let hooks = serde_json::json!({
        "hooks": {
            "SessionStart": [{ "hooks": [{ "type": "command", "command": command("session-start") }] }],
            "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": command("user-prompt-submit"), "timeout": 10 }] }]
        }
    });
    let file = match harness {
        Harness::ClaudeCode => SETTINGS,
        Harness::Codex => ".codex/hooks.json",
    };
    (file, hooks)
}
