//! The route map of `stone map --tree`: the whole project as one indented tree, top first.
//!
//! Business, product and feature docs sit at fixed depths 0, 1 and 2 (their `level`, not their
//! links). Under each come the components it names and, for a feature, its open work grouped by
//! milestone or plan. The containers and components no doc names close the tree. [`render_tree`]
//! fits the tree to a budget by dropping the deepest lines that are not kept first, then names what
//! it dropped in one last line.

use std::collections::HashSet;

use carvestone_core::{DocKind, Item, ItemType};
use carvestone_store::Entry;
use serde::Serialize;

use crate::ladder::{RungKind, rung_of};
use crate::repo::{EngineError, Repo};
use crate::resolve::Snapshot;
use crate::tiers;

/// One line of the tree: its depth, what it is, the id to drill into and its printed text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeLine {
    pub depth: usize,
    pub kind: String,
    pub id: Option<String>,
    /// The line without its indent.
    pub text: String,
    /// A kept line is never cut to fit a budget.
    pub keep: bool,
}

/// The project as lines with a depth, top first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectTree {
    pub lines: Vec<TreeLine>,
}

/// The doc entries whose ladder rung is `kind`, sorted by label.
pub(crate) fn docs_at(snapshot: &Snapshot, kind: RungKind) -> Vec<&Entry> {
    let mut docs: Vec<&Entry> = snapshot
        .entries
        .iter()
        .filter(|entry| {
            entry
                .item
                .as_ref()
                .is_some_and(|item| item.doc_kind() == Some(DocKind::Doc) && rung_of(item) == Some(kind))
        })
        .collect();
    docs.sort_by_key(|entry| snapshot.label(entry));
    docs
}

/// The parts joined by two spaces, empty parts left out.
fn joined(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("  ")
}

/// One line of text: runs of white space become one space.
fn flat(text: Option<&str>) -> String {
    text.unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_open(item: &Item) -> bool {
    !matches!(item.fields.status.as_deref(), Some("done" | "archived"))
}

fn tree_line(depth: usize, kind: &str, id: Option<&str>, text: String, keep: bool) -> TreeLine {
    TreeLine {
        depth,
        kind: kind.to_string(),
        id: id.map(str::to_string),
        text,
        keep,
    }
}

/// Whether `value`, a reference field, points at `doc`.
fn points_at(snapshot: &Snapshot, value: Option<&str>, doc: &Entry) -> bool {
    value
        .and_then(|value| snapshot.resolve(value).ok())
        .is_some_and(|(found, _)| found.id == doc.id)
}

/// The open item of type `ty` that `value` names.
/// The open item `value` names when it passes `wanted`.
fn open_item<'a>(snapshot: &'a Snapshot, value: Option<&str>, wanted: fn(&Item) -> bool) -> Option<&'a Entry> {
    let (found, _) = snapshot.resolve(value?).ok()?;
    let item = found.item.as_ref()?;
    (wanted(item) && is_open(item)).then_some(found)
}

fn is_milestone(item: &Item) -> bool {
    item.item_type() == Some(ItemType::Milestone)
}

fn is_plan_item(item: &Item) -> bool {
    item.doc_kind() == Some(DocKind::Plan)
}

/// The open work of one feature doc: groups by milestone or plan, then the tasks left over.
fn work_lines(snapshot: &Snapshot, doc: &Entry, depth: usize, lines: &mut Vec<TreeLine>) {
    let mut tasks: Vec<(&Entry, &Item, Option<&Entry>)> = snapshot
        .entries
        .iter()
        .filter_map(|entry| {
            let item = entry.item.as_ref()?;
            if item.item_type()? != ItemType::Task
                || !is_open(item)
                || !points_at(snapshot, item.fields.feature.as_deref(), doc)
            {
                return None;
            }
            let group = open_item(snapshot, item.fields.milestone.as_deref(), is_milestone)
                .or_else(|| open_item(snapshot, item.fields.plan.as_deref(), is_plan_item));
            Some((entry, item, group))
        })
        .collect();
    tasks.sort_by_key(|(entry, _, _)| (snapshot.scheme.number(&entry.id), entry.id.as_str().to_string()));

    let mut groups: Vec<&Entry> = Vec::new();
    for group in tasks.iter().filter_map(|(_, _, group)| *group) {
        if !groups.iter().any(|known| known.id == group.id) {
            groups.push(group);
        }
    }
    for entry in &snapshot.entries {
        let Some(item) = entry.item.as_ref() else {
            continue;
        };
        if (is_milestone(item) || is_plan_item(item))
            && is_open(item)
            && points_at(snapshot, item.fields.feature.as_deref(), doc)
            && !groups.iter().any(|known| known.id == entry.id)
        {
            groups.push(entry);
        }
    }
    let is_plan = |entry: &Entry| entry.item.as_ref().is_some_and(is_plan_item);
    groups.sort_by_key(|entry| {
        (
            is_plan(entry),
            snapshot.scheme.number(&entry.id),
            entry.id.as_str().to_string(),
        )
    });

    let task_line = |depth: usize, entry: &Entry, item: &Item| {
        let label = snapshot.label(entry);
        let text = joined(&[
            "task",
            item.fields.title.as_deref().unwrap_or(""),
            item.fields.status.as_deref().unwrap_or(""),
            &label,
        ]);
        tree_line(depth, "task", Some(&label), text, false)
    };
    for group in groups {
        let label = snapshot.label(group);
        let kind = if is_plan(group) { "plan" } else { "milestone" };
        let title = group.item.as_ref().and_then(|item| item.fields.title.as_deref());
        let inside: Vec<&(&Entry, &Item, Option<&Entry>)> = tasks
            .iter()
            .filter(|(_, _, found)| matches!(found, Some(found) if found.id == group.id))
            .collect();
        let open = format!("{} open", inside.len());
        lines.push(tree_line(
            depth,
            kind,
            Some(&label),
            joined(&[kind, title.unwrap_or(""), &open, &label]),
            false,
        ));
        for (entry, item, _) in inside {
            lines.push(task_line(depth + 1, entry, item));
        }
    }
    for (entry, item, _) in tasks.iter().filter(|(_, _, group)| group.is_none()) {
        lines.push(task_line(depth, entry, item));
    }
}

impl Repo {
    /// The route map of the project from one snapshot: docs by level, their components and open
    /// work, then the containers and components no doc names.
    pub fn project_tree(&self) -> Result<ProjectTree, EngineError> {
        let snapshot = self.snapshot()?;
        let mut lines = vec![tree_line(
            0,
            "header",
            None,
            "Map, top first; `stone brief <id>` goes deeper".to_string(),
            true,
        )];
        let mut claimed: HashSet<String> = HashSet::new();
        let mut any_doc = false;
        for (depth, kind) in [(0, RungKind::Business), (1, RungKind::Product), (2, RungKind::Feature)] {
            for entry in docs_at(&snapshot, kind) {
                let Some(item) = entry.item.as_ref() else {
                    continue;
                };
                any_doc = true;
                let label = snapshot.label(entry);
                let fields = &item.fields;
                let description = flat(fields.description.as_deref());
                let text = joined(&[
                    kind.as_str(),
                    &flat(fields.title.as_deref()),
                    fields.status.as_deref().unwrap_or(""),
                    &description,
                    &label,
                ]);
                lines.push(tree_line(depth, kind.as_str(), Some(&label), text, true));
                if !fields.components.is_empty() {
                    for component in &fields.components {
                        claimed.insert(
                            snapshot
                                .resolve(component)
                                .map(|(found, _)| snapshot.label(found))
                                .unwrap_or_else(|_| component.clone()),
                        );
                    }
                    let text = format!("components  {}", fields.components.join(", "));
                    lines.push(tree_line(depth + 1, "components", None, text, false));
                }
                if kind == RungKind::Feature {
                    work_lines(&snapshot, entry, depth + 1, &mut lines);
                }
            }
        }
        if !any_doc {
            lines.push(tree_line(
                0,
                "header",
                None,
                "no doc has a level; `stone edit <doc> --set level=feature` sets one".to_string(),
                true,
            ));
        }

        let mut free: Vec<(String, &'static str, String)> = snapshot
            .entries
            .iter()
            .filter_map(|entry| {
                let item = entry.item.as_ref()?;
                let ty = item.item_type()?;
                let label = snapshot.label(entry);
                if !matches!(ty, ItemType::Container | ItemType::Component) || claimed.contains(&label) {
                    return None;
                }
                Some((label, ty.as_str(), flat(item.fields.title.as_deref())))
            })
            .collect();
        free.sort();
        if !free.is_empty() {
            lines.push(tree_line(0, "header", None, "Not in a feature:".to_string(), true));
            for (label, ty, title) in free {
                let text = joined(&[ty, &title, &label]);
                lines.push(tree_line(1, ty, Some(&label), text, false));
            }
        }
        Ok(ProjectTree { lines })
    }
}

fn printed(line: &TreeLine) -> String {
    format!("{}{}", "  ".repeat(line.depth), line.text)
}

/// What a dropped kind of line is called in the left-out line.
fn plural(kind: &str) -> &str {
    match kind {
        "task" => "tasks",
        "milestone" => "milestones",
        "plan" => "plans",
        "components" | "component" => "components",
        "container" => "containers",
        other => other,
    }
}

/// The tree as text, one line per tree line, indented two spaces per depth. While it costs more than
/// `budget` tokens, the not-kept lines at the greatest depth are dropped; the last line then names
/// what was dropped.
pub fn render_tree(tree: &ProjectTree, budget: usize) -> String {
    let mut shown: Vec<&TreeLine> = tree.lines.iter().collect();
    let mut dropped: Vec<String> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    loop {
        let mut out = shown.iter().map(|line| printed(line)).collect::<Vec<_>>().join("\n");
        if let Some(left) = tiers::left_out(&names.join(", "), &dropped) {
            out.push('\n');
            out.push_str(&tiers::left_out_line(&left, false, "--budget"));
        }
        out.push('\n');
        let deepest = shown.iter().filter(|line| !line.keep).map(|line| line.depth).max();
        match deepest {
            Some(depth) if tiers::tokens(&out) > budget => {
                for line in shown.iter().filter(|line| !line.keep && line.depth == depth) {
                    dropped.push(printed(line));
                    let name = plural(&line.kind);
                    if !names.iter().any(|known| known == name) {
                        names.push(name.to_string());
                    }
                }
                shown.retain(|line| line.keep || line.depth != depth);
            }
            _ => return out,
        }
    }
}
