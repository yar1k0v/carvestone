//! Episodes: the summary of a session is a memory of kind `episode`, written by
//! `stone remember --kind episode`; this module stamps the harness, branch and tasks onto it.

use carvestone_core::ItemType;

use crate::create::today;
use crate::memory::NewMemory;
use crate::repo::{EngineError, Repo};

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

/// Stamps `entry`, an episode about to be written, with `harness`; inside a project also with the
/// git branch and, in `about`, the tasks in progress and the ones closed today. A git failure
/// leaves the branch out rather than failing the write.
pub fn stamp(project: Option<&Repo>, harness: String, entry: &mut NewMemory) -> Result<(), EngineError> {
    entry.harness = Some(harness);
    let Some(project) = project else {
        return Ok(());
    };
    let name = project.store.config.project.clone();
    let today = today();
    let snapshot = project.snapshot()?;
    entry.about.extend(snapshot.entries.iter().filter_map(|entry| {
        let item = entry.item.as_ref()?;
        let open = item.fields.status.as_deref() == Some("in-progress");
        let closed_today = item
            .fields
            .closed
            .as_deref()
            .is_some_and(|c| c.starts_with(today.as_str()));
        (item.item_type() == Some(ItemType::Task) && (open || closed_today)).then(|| format!("{name}:{}", entry.id))
    }));
    entry.about.sort();
    entry.about.dedup();
    entry.branch = project
        .repos()
        .all()
        .first()
        .and_then(|found| found.git().branch().ok().flatten());
    Ok(())
}
