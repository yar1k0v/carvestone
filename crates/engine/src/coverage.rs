//! What a feature or an architecture part lacks on the way down: a feature names its components
//! and some task works on it, and a component or container names its code. `stone check` warns
//! about each gap, and the map shows it as a health signal on the line of the item.

use carvestone_core::{Item, ItemType};
use carvestone_store::Entry;

use crate::check::Problem;
use crate::ladder::RungKind;
use crate::project_tree::docs_at;
use crate::resolve::Snapshot;

/// One missing link: the item, the front-matter key the fix writes, and the sentence check prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkGap {
    /// The label of the item, such as `docs/feature-x` or `arch/app/api`.
    pub(crate) label: String,
    pub(crate) path: String,
    /// The short name of the gap the map prints: `no components`, `no tasks` or `no code`.
    pub(crate) signal: &'static str,
    /// The front-matter key check points at, for the line number.
    pub(crate) key: &'static str,
    pub(crate) message: String,
}

/// Whether the reference `value` resolves to `target`.
fn names(snapshot: &Snapshot, value: Option<&str>, target: &Entry) -> bool {
    value
        .and_then(|value| snapshot.resolve(value).ok())
        .is_some_and(|(found, _)| found.id == target.id)
}

/// Whether some task works on `feature`: its `feature` names it, or its milestone or plan does.
fn has_task(snapshot: &Snapshot, feature: &Entry) -> bool {
    let group_names = |value: Option<&str>| {
        value
            .and_then(|value| snapshot.resolve(value).ok())
            .and_then(|(found, _)| found.item.as_ref())
            .is_some_and(|item| names(snapshot, item.fields.feature.as_deref(), feature))
    };
    snapshot.entries.iter().any(|entry| {
        entry.item.as_ref().is_some_and(|item| {
            item.item_type() == Some(ItemType::Task)
                && item.fields.status.as_deref() != Some("archived")
                && (names(snapshot, item.fields.feature.as_deref(), feature)
                    || group_names(item.fields.milestone.as_deref())
                    || group_names(item.fields.plan.as_deref()))
        })
    })
}

/// A data store holds no code of its own; `arch gaps` and `check` both exempt it from "no code".
pub(crate) fn is_store_kind(kind: Option<&str>) -> bool {
    kind.map(str::trim) == Some("store")
}

fn is_store(item: &Item) -> bool {
    is_store_kind(item.fields.kind.as_deref())
}

/// Every missing link of the store, features first, then architecture parts, each in label order.
pub(crate) fn link_gaps(snapshot: &Snapshot) -> Vec<LinkGap> {
    let mut out = Vec::new();
    for entry in docs_at(snapshot, RungKind::Feature) {
        let Some(item) = entry.item.as_ref() else { continue };
        if item.fields.status.as_deref() == Some("archived") {
            continue;
        }
        let label = snapshot.label(entry);
        if item.fields.components.is_empty() {
            out.push(LinkGap {
                label: label.clone(),
                path: entry.path.clone(),
                signal: "no components",
                key: "components",
                message: format!(
                    "feature {label} names no components; `stone edit {label} --set components=<arch id>` links the parts that build it"
                ),
            });
        }
        if !has_task(snapshot, entry) {
            out.push(LinkGap {
                label: label.clone(),
                path: entry.path.clone(),
                signal: "no tasks",
                key: "title",
                message: format!(
                    "no task, milestone or plan names feature {label}; `stone edit <task> --set feature={label}` links its work"
                ),
            });
        }
    }

    let mut parts: Vec<(String, &Entry, &Item)> = snapshot
        .entries
        .iter()
        .filter_map(|entry| {
            let item = entry.item.as_ref()?;
            matches!(item.item_type()?, ItemType::Container | ItemType::Component)
                .then(|| (snapshot.label(entry), entry, item))
        })
        .collect();
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    for (label, entry, item) in &parts {
        if !item.fields.code.is_empty() || is_store(item) {
            continue;
        }
        // A container whose components name the code is covered through them.
        let prefix = format!("{}/", entry.id.as_str());
        let child_has_code = parts
            .iter()
            .any(|(_, other, other_item)| other.id.as_str().starts_with(&prefix) && !other_item.fields.code.is_empty());
        if child_has_code {
            continue;
        }
        out.push(LinkGap {
            label: label.clone(),
            path: entry.path.clone(),
            signal: "no code",
            key: "code",
            message: format!(
                "{} {label} names no code; `stone edit {label} --set code=<glob>` links it, or `stone arch map --write` proposes globs",
                item.type_label()
            ),
        });
    }
    out
}

/// `stone check` warnings for every missing link, under the rule `coverage`.
pub(crate) fn coverage_problems(snapshot: &Snapshot, out: &mut Vec<Problem>) {
    for gap in link_gaps(snapshot) {
        let line = snapshot
            .entries
            .iter()
            .find(|entry| entry.path == gap.path)
            .and_then(|entry| entry.doc.as_ref().ok())
            .and_then(|doc| doc.key_line(gap.key))
            .unwrap_or(1);
        out.push(Problem::warning(&gap.path, line, "coverage", gap.message));
    }
}
