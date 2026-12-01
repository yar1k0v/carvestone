//! The most likely next drill, printed under the map so a small model starts with it in hand:
//! the brief of the task in progress, else of the first task in review, else of the first ready
//! task. It is cut by whole lines to its own budget and names the command that prints it whole.

use serde::Serialize;

use crate::brief::brief_lean;
use crate::project_map::ProjectMap;
use crate::project_tree::drill_command;
use crate::query::ListFilter;
use crate::repo::{EngineError, Repo};
use crate::tiers::{self, tokens};

/// Tokens the prefetched brief gets when the caller names no budget.
pub const PREFETCH_BUDGET: usize = 400;
/// Below this many tokens only the pointer line prints, not the brief.
pub const PREFETCH_MIN: usize = 80;

/// The drill the map prefetched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Prefetch {
    /// The task label, such as `CS-12`.
    pub id: String,
    /// Why this one: `in progress`, `in review` or `ready`.
    pub why: String,
    pub drill: String,
    /// The pointer line, then the brief lines that fit.
    pub text: String,
}

/// The first lines of `text` that fit `budget` tokens, with one left-out line when cut.
fn first_lines(text: &str, budget: usize, drill: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut kept = Vec::new();
    let mut used = 0;
    for line in &lines {
        let cost = tokens(line) + 1;
        if used + cost > budget {
            break;
        }
        used += cost;
        kept.push(*line);
    }
    let mut out = kept.join("\n");
    let dropped: Vec<String> = lines[kept.len()..].iter().map(|line| line.to_string()).collect();
    if let Some(left) = tiers::left_out("the rest of the brief", &dropped) {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&tiers::left_out_line(
            &left,
            false,
            &format!("--budget, or run `{drill}`"),
        ));
    }
    out
}

/// Tokens kept free for the one left-out line a cut brief ends with.
const LEFT_OUT_RESERVE: usize = 30;

impl Repo {
    /// The task in progress, if any.
    fn in_progress(&self) -> Result<Option<String>, EngineError> {
        let rows = self.list(&ListFilter {
            item_type: Some("task".into()),
            status: Some("in-progress".into()),
            ..ListFilter::default()
        })?;
        Ok(rows.into_iter().next().map(|row| row.short.unwrap_or(row.id)))
    }

    /// The task an agent most likely drills into first, and why.
    fn likely_task(&self) -> Result<Option<(String, &'static str)>, EngineError> {
        if let Some(id) = self.in_progress()? {
            return Ok(Some((id, "in progress")));
        }
        let review = self.list(&ListFilter {
            item_type: Some("task".into()),
            status: Some("review".into()),
            ..ListFilter::default()
        })?;
        if let Some(row) = review.into_iter().next() {
            return Ok(Some((row.short.unwrap_or(row.id), "in review")));
        }
        // Ready means what the in-progress gate accepts, as on the map; the first one is enough.
        for row in self.next(usize::MAX)? {
            let label = row.short.clone().unwrap_or_else(|| row.id.clone());
            if self.task_check(&label)?.gaps.is_empty() {
                return Ok(Some((label, "ready")));
            }
        }
        Ok(None)
    }

    /// The prefetched brief within `budget` tokens; `None` when no task is in progress, in review
    /// or ready. A budget under [`PREFETCH_MIN`] gives the pointer line only.
    pub fn prefetch(&self, budget: usize) -> Result<Option<Prefetch>, EngineError> {
        let Some((id, why)) = self.likely_task()? else {
            return Ok(None);
        };
        self.prefetch_of(id, why, budget).map(Some)
    }

    /// [`Repo::prefetch`] after `stone context`, which already holds the tasks in review and the ready
    /// ones, so only the task in progress is looked up.
    pub fn prefetch_after(&self, map: &ProjectMap, budget: usize) -> Result<Option<Prefetch>, EngineError> {
        let found = match self.in_progress()? {
            Some(id) => Some((id, "in progress")),
            None => map
                .review
                .first()
                .map(|task| (task.id.clone(), "in review"))
                .or_else(|| map.ready.first().map(|task| (task.id.clone(), "ready"))),
        };
        match found {
            Some((id, why)) => self.prefetch_of(id, why, budget).map(Some),
            None => Ok(None),
        }
    }

    fn prefetch_of(&self, id: String, why: &'static str, budget: usize) -> Result<Prefetch, EngineError> {
        let drill = drill_command(&id);
        let pointer = format!("Likely next ({why}): `{drill}`");
        let head = format!("{pointer}, its start below");
        // The room is what is left after the head line and the left-out line, so the whole fits.
        let room = budget.saturating_sub(tokens(&head) + 1 + LEFT_OUT_RESERVE);
        let text = if budget < PREFETCH_MIN || room == 0 {
            pointer
        } else {
            let found = brief_lean(self, &id)?;
            let whole = tiers::fit(&found.parts, None).text;
            let lines = first_lines(whole.trim_end(), room, &drill);
            if lines.is_empty() {
                pointer
            } else {
                format!("{head}\n{lines}")
            }
        };
        Ok(Prefetch {
            id,
            why: why.to_string(),
            drill,
            text,
        })
    }
}
