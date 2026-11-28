//! `stone session`: one episode memory per session in the shared memory store, from any harness.

use carvestone_core::{ItemId, ItemType};

use crate::create::today;
use crate::memory::{self, Memory, NewMemory, first_line, is_date};
use crate::repo::{EngineError, Repo};

/// Characters of an episode title, from the first line of the summary.
const TITLE_CHARS: usize = 60;

/// The harness that writes: `given` when not blank, else `STONE_AGENT`, else `claude-code` when
/// `CLAUDECODE` is `1`, else `unknown`. `var` reads the environment, so tests set no variables.
pub fn harness(given: Option<&str>, var: impl Fn(&str) -> Option<String>) -> Result<String, EngineError> {
    let picked = given
        .map(str::trim)
        .filter(|g| !g.is_empty())
        .map(str::to_string)
        .or_else(|| {
            var("STONE_AGENT")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        })
        .or_else(|| (var("CLAUDECODE").as_deref() == Some("1")).then(|| "claude-code".to_string()))
        .unwrap_or_else(|| "unknown".to_string());
    if picked
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':'))
    {
        Ok(picked)
    } else {
        Err(EngineError::Invalid(format!(
            "harness `{picked}` may hold only letters, digits and - _ . / :"
        )))
    }
}

/// What `stone session close` was given; `harness` is already resolved by [`harness`].
#[derive(Debug, Clone, Default)]
pub struct Close {
    pub summary: String,
    pub decisions: Option<String>,
    pub notes: Option<String>,
    pub open: Option<String>,
    pub harness: String,
}

/// Writes the session as one episode in `bank`: scoped to `project`, about the tasks in progress
/// and the ones closed today, stamped with harness and branch. Never rewrites a file.
pub fn close(project: &Repo, bank: &Repo, close: &Close) -> Result<ItemId, EngineError> {
    let summary = close.summary.trim();
    if summary.is_empty() {
        return Err(EngineError::Invalid(
            "a session summary is empty; pass --summary".into(),
        ));
    }
    let name = project.store.config.project.clone();
    let today = today();
    let snapshot = project.snapshot()?;
    let mut about: Vec<String> = snapshot
        .entries
        .iter()
        .filter_map(|entry| {
            let item = entry.item.as_ref()?;
            let open = item.fields.status.as_deref() == Some("in-progress");
            let closed_today = item
                .fields
                .closed
                .as_deref()
                .is_some_and(|c| c.starts_with(today.as_str()));
            (item.item_type() == Some(ItemType::Task) && (open || closed_today)).then(|| format!("{name}:{}", entry.id))
        })
        .collect();
    about.sort();
    about.dedup();
    // Any git failure leaves the branch out rather than failing the write.
    let branch = project
        .repos()
        .all()
        .first()
        .and_then(|found| found.git().branch().ok().flatten());
    let mut body = String::new();
    let parts = [
        ("Summary", Some(summary)),
        ("Decisions", close.decisions.as_deref()),
        ("Notes", close.notes.as_deref()),
        ("Open questions", close.open.as_deref()),
    ];
    for (heading, text) in parts {
        if let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) {
            if !body.is_empty() {
                body.push('\n');
            }
            body.push_str(&format!("## {heading}\n\n{text}\n"));
        }
    }
    let episode = NewMemory {
        title: first_line(summary, TITLE_CHARS),
        kind: "episode".into(),
        scope: memory::project_scope(&name),
        about,
        harness: Some(close.harness.clone()),
        branch,
        body,
        ..Default::default()
    };
    memory::write(bank, &episode)
}

/// The episodes in `bank`, of `project` when given, created on or after `since`, newest first.
pub fn list(bank: &Repo, project: Option<&str>, since: Option<&str>) -> Result<Vec<Memory>, EngineError> {
    if let Some(day) = since
        && !is_date(day)
    {
        return Err(EngineError::Invalid("--since takes a date such as 2026-11-28".into()));
    }
    let scope = project.map(memory::project_scope);
    let mut out: Vec<Memory> = memory::list(bank, scope.as_deref(), None)?
        .into_iter()
        .filter(|m| m.kind == "episode")
        .filter(|m| since.is_none_or(|s| m.created.get(..10).unwrap_or(m.created.as_str()) >= s))
        .collect();
    out.sort_by(|a, b| (&b.created, &b.id).cmp(&(&a.created, &a.id)));
    Ok(out)
}
