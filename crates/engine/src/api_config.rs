//! What a form needs to edit an item: the statuses and priorities this repo allows and the
//! fields each item type carries. One serde struct, shared by HTTP and anything else.

use std::collections::BTreeMap;

use carvestone_core::{DocKind, ItemType};
use serde::Serialize;

use crate::repo::Repo;

/// One editable frontmatter field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FieldSpec {
    pub key: String,
    /// `text`, `date`, `number`, `url`, `enum`, `ref` (one item id) or `list` (comma-separated items or words).
    pub kind: String,
    /// The allowed values of an `enum`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub values: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ApiConfig {
    pub task_prefix: String,
    /// Allowed `status` values per item type name.
    pub statuses: BTreeMap<String, Vec<String>>,
    pub priorities: Vec<String>,
    pub task_kinds: Vec<String>,
    /// Editable fields per item type name, in the order a form shows them.
    pub fields: BTreeMap<String, Vec<FieldSpec>>,
}

/// The types a form offers, keyed as the list rows label them: a document by its kind.
const TYPES: [(ItemType, Option<DocKind>); 9] = [
    (ItemType::Document, Some(DocKind::Doc)),
    (ItemType::Document, Some(DocKind::Plan)),
    (ItemType::Task, None),
    (ItemType::Milestone, None),
    (ItemType::Decision, None),
    (ItemType::Document, Some(DocKind::Reference)),
    (ItemType::System, None),
    (ItemType::Container, None),
    (ItemType::Component, None),
];

fn label((ty, kind): (ItemType, Option<DocKind>)) -> String {
    kind.map_or(ty.as_str(), DocKind::as_str).to_string()
}

fn spec(key: &str, kind: &str) -> FieldSpec {
    FieldSpec {
        key: key.to_string(),
        kind: kind.to_string(),
        values: None,
    }
}

fn choice(key: &str, values: Vec<String>) -> FieldSpec {
    FieldSpec {
        values: Some(values),
        ..spec(key, "enum")
    }
}

/// The fields of one type, ending with the ones every type shares.
fn fields_of(repo: &Repo, ty: ItemType, kind: Option<DocKind>) -> Vec<FieldSpec> {
    let config = &repo.store.config;
    let mut out = vec![
        spec("title", "text"),
        spec("description", "text"),
        choice("status", config.statuses_for(ty, kind)),
    ];
    match (ty, kind) {
        (ItemType::Task, _) => out.extend([
            choice("priority", config.priorities.clone()),
            choice("kind", config.task_kinds.clone()),
            spec("milestone", "ref"),
            spec("plan", "ref"),
            spec("feature", "ref"),
            spec("assignee", "text"),
            spec("depends_on", "list"),
            spec("components", "list"),
            spec("paths", "list"),
        ]),
        (ItemType::Document, Some(DocKind::Plan)) => out.extend([spec("milestone", "ref"), spec("feature", "ref")]),
        (ItemType::Document, Some(DocKind::Reference)) => out.extend([
            spec("resource", "url"),
            spec("library", "text"),
            spec("version", "text"),
        ]),
        (ItemType::Document, _) => out.extend([spec("order", "number"), spec("components", "list")]),
        (ItemType::Milestone, _) => out.extend([spec("target", "date"), spec("feature", "ref")]),
        (ItemType::Decision, _) => out.push(spec("supersedes", "ref")),
        (ItemType::System | ItemType::Container | ItemType::Component, _) => out.extend([
            spec("technology", "text"),
            spec("kind", "text"),
            spec("parent", "ref"),
            spec("code", "list"),
            spec("entry", "list"),
            spec("uses", "list"),
            spec("libraries", "list"),
        ]),
        // Not offered as a new-item type: memories are written by `stone remember`.
        (ItemType::Memory | ItemType::Attribute | ItemType::Template, _) => {}
    }
    out.extend([spec("tags", "list"), spec("links", "list"), spec("stale_after", "date")]);
    out
}

pub fn api_config(repo: &Repo) -> ApiConfig {
    let config = &repo.store.config;
    ApiConfig {
        task_prefix: config.task_prefix.clone(),
        statuses: TYPES
            .iter()
            .map(|shape| (label(*shape), config.statuses_for(shape.0, shape.1)))
            .collect(),
        priorities: config.priorities.clone(),
        task_kinds: config.task_kinds.clone(),
        fields: TYPES
            .iter()
            .map(|shape| (label(*shape), fields_of(repo, shape.0, shape.1)))
            .collect(),
    }
}
