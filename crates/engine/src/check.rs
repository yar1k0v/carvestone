//! `stone check`: one pass over the whole store that reports every problem.

use std::collections::BTreeMap;
use std::fmt;

use carvestone_core::{DocKind, ItemType, NumberedKind, STORE_FORMAT};
use carvestone_store::{Entry, FrontmatterError};
use serde::Serialize;

use crate::repo::{EngineError, Repo};
use crate::resolve::Snapshot;
use crate::timeline::Date;

const TYPES: &str = "document, task, milestone, decision, system, container, component, memory, attribute, template";

/// How much a finding matters: an error fails `stone check`, a warning only with `--strict`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    #[default]
    Error,
    Warning,
}

impl Severity {
    fn is_error(&self) -> bool {
        *self == Severity::Error
    }
}

/// One finding, printed as `<path>:<line>: <rule>: <message>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Problem {
    pub path: String,
    pub line: usize,
    pub rule: &'static str,
    pub message: String,
    /// Left out of the JSON for errors.
    #[serde(skip_serializing_if = "Severity::is_error")]
    #[cfg_attr(feature = "ts", ts(as = "Option<_>", optional))]
    pub severity: Severity,
}

impl Problem {
    pub fn new(path: &str, line: usize, rule: &'static str, message: impl Into<String>) -> Problem {
        Problem {
            path: path.to_string(),
            line,
            rule,
            message: message.into(),
            severity: Severity::Error,
        }
    }

    pub fn warning(path: &str, line: usize, rule: &'static str, message: impl Into<String>) -> Problem {
        Problem {
            severity: Severity::Warning,
            ..Problem::new(path, line, rule, message)
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}: {}", self.path, self.line, self.rule, self.message)
    }
}

impl Repo {
    /// Every problem in the store, sorted by path, line and rule.
    pub fn check(&self) -> Result<Vec<Problem>, EngineError> {
        self.check_on(Date::today())
    }

    /// `check` with the day staleness is judged on, so tests do not depend on the clock.
    pub fn check_on(&self, today: Date) -> Result<Vec<Problem>, EngineError> {
        // An older stone would report false problems on newer items, so it refuses instead.
        self.store.check_format()?;
        let snapshot = self.snapshot()?;
        let mut out = self.store_problems(&snapshot)?;
        crate::coverage::coverage_problems(&snapshot, &mut out);
        let docs = self.store.scan_docs()?;
        crate::check_files::file_problems(&self.store, &snapshot, &mut out)?;
        out.extend(self.ownership(&snapshot)?);
        self.code_problems(&snapshot, &docs, &mut out)?;
        // A repo git cannot read is skipped by every git answer, so check is where it gets said.
        if let Ok(report) = crate::refresh::refresh(self) {
            for message in report.git_broken {
                out.push(Problem::warning("stone/config.yml", 1, "git", message));
            }
        }
        crate::agent_block::block_problems(&self.store.layout.root, &mut out);
        crate::guide::guide_problems(&snapshot, &mut out);
        for (path, stale) in crate::stale::stale_paths(self, &snapshot, &docs, today)? {
            out.push(Problem::warning(&path, 1, "stale", stale.reason));
        }
        out.sort_by(|a, b| (&a.path, a.line, a.rule).cmp(&(&b.path, b.line, b.rule)));
        Ok(out)
    }
}

impl Repo {
    /// The findings `check` reads from the store files alone: fields, ids, attributes, templates and
    /// links. No git, no code index, so the map can count them on every run.
    pub(crate) fn store_problems(&self, snapshot: &Snapshot) -> Result<Vec<Problem>, EngineError> {
        let mut out = Vec::new();
        for entry in &snapshot.entries {
            entry_problems(snapshot, self.store.config.format, entry, &mut out);
        }
        duplicate_ids(snapshot, &mut out);
        attribute_problems(snapshot, &mut out);
        template_problems(snapshot, &mut out);
        crate::check_fields::field_problems(&self.store.config, snapshot, &mut out);
        crate::check_fields::uses_problems(snapshot, &mut out);
        let reserved: Vec<String> = self.store.scan_reserved()?.into_iter().map(|(path, _)| path).collect();
        let docs = self.store.scan_docs()?;
        crate::check_links::link_problems(snapshot, &docs, &self.store.config, &reserved, &mut out);
        Ok(out)
    }

    /// Every parse error in the code index, one finding per site. `check` gives only the count and the first few.
    pub fn syntax_sites(&self) -> Result<Vec<Problem>, EngineError> {
        crate::code_index::syntax_sites(crate::code::open(self)?.conn())
    }

    /// Code links and component drift, both read from the code index. A checkout that cannot hold
    /// `.stone/` skips them, like `get` skips backlinks.
    fn code_problems(
        &self,
        snapshot: &Snapshot,
        docs: &[carvestone_store::Entry],
        out: &mut Vec<Problem>,
    ) -> Result<(), EngineError> {
        let index = match crate::code::open(self) {
            Ok(index) => index,
            Err(EngineError::Invalid(msg)) if msg.starts_with("cannot write .stone/") => return Ok(()),
            Err(err) => return Err(err),
        };
        let conn = index.conn();
        crate::check_links::code_link_problems(&self.store.layout.root, snapshot, docs, conn, out)?;
        crate::arch_graph::drift_problems(&self.store.layout.root, snapshot, conn, out)?;
        crate::code_entries::entry_problems(snapshot, conn, out)?;
        crate::design::flow_problems(snapshot, docs, conn, &self.store.layout.root, out)?;
        crate::code_index::syntax_problems(conn, out)
    }
}

/// A document's `attributes` entry is `name=value`, and only a document has them. A value that a
/// project attribute with `values` does not list is a warning; `kind` also allows doc, plan and
/// reference. Attributes of the shared store are not read, so check answers the same on every machine.
fn attribute_problems(snapshot: &Snapshot, out: &mut Vec<Problem>) {
    let allowed: BTreeMap<&str, &[String]> = snapshot
        .entries
        .iter()
        .filter_map(|entry| {
            let item = entry.item.as_ref()?;
            (item.item_type() == Some(ItemType::Attribute) && !item.fields.values.is_empty()).then(|| {
                let name = entry.id.as_str().rsplit('/').next().unwrap_or_default();
                (name, item.fields.values.as_slice())
            })
        })
        .collect();
    for entry in &snapshot.entries {
        let Some(item) = &entry.item else { continue };
        let line_of = |key: &str| entry.doc.as_ref().ok().and_then(|doc| doc.key_line(key)).unwrap_or(1);
        let path = entry.path.as_str();
        if item.doc_kind().is_none() && item.item_type() != Some(ItemType::Template) {
            if !item.fields.attributes.is_empty() {
                out.push(Problem::new(
                    path,
                    line_of("attributes"),
                    "attribute",
                    "only a document or a template carries attributes; remove `attributes`",
                ));
            }
            continue;
        }
        let mut pairs: Vec<(&str, &str, &str)> = Vec::new();
        if let Some(kind) = item.fields.kind.as_deref() {
            pairs.push(("kind", kind.trim(), "kind"));
        }
        for text in &item.fields.attributes {
            match text.split_once('=') {
                Some((name, value)) if !name.trim().is_empty() && !value.trim().is_empty() => {
                    pairs.push((name.trim(), value.trim(), "attributes"));
                }
                _ => out.push(Problem::new(
                    path,
                    line_of("attributes"),
                    "attribute",
                    format!("attribute `{text}` is not name=value"),
                )),
            }
        }
        for (name, value, key) in pairs {
            let Some(values) = allowed.get(name) else { continue };
            let built_in = name == "kind" && DocKind::from_name(value).is_some();
            if !built_in && !values.iter().any(|v| v.trim() == value) {
                out.push(Problem::warning(
                    path,
                    line_of(key),
                    "attribute",
                    format!(
                        "{name} `{value}` is not a value of attribute {name}; use one of: {}",
                        values.join(", ")
                    ),
                ));
            }
        }
    }
}

/// A document's `template` names a template of the project store, else a warning. When that
/// template is `strict: true`, each attribute the document carries must be `kind`, one of the
/// template's `allows` or one of its default `attributes`; any other is a warning.
fn template_problems(snapshot: &Snapshot, out: &mut Vec<Problem>) {
    let name_of = |text: &str| text.split_once('=').map(|(name, _)| name.trim().to_string());
    let templates: BTreeMap<String, (bool, Vec<String>)> = snapshot
        .entries
        .iter()
        .filter_map(|entry| {
            let item = entry.item.as_ref()?;
            (item.item_type() == Some(ItemType::Template)).then(|| {
                let name = entry.id.as_str().rsplit('/').next().unwrap_or_default().to_lowercase();
                let strict = item.fields.strict.as_deref().map(str::trim) == Some("true");
                let mut allowed: Vec<String> = item.fields.allows.iter().map(|a| a.trim().to_string()).collect();
                allowed.extend(item.fields.attributes.iter().filter_map(|a| name_of(a)));
                allowed.sort();
                allowed.dedup();
                (name, (strict, allowed))
            })
        })
        .collect();
    for entry in &snapshot.entries {
        let Some(item) = &entry.item else { continue };
        let Some(wanted) = item.fields.template.as_deref().map(str::trim) else {
            continue;
        };
        if item.doc_kind().is_none() {
            continue;
        }
        let line_of = |key: &str| entry.doc.as_ref().ok().and_then(|doc| doc.key_line(key)).unwrap_or(1);
        let path = entry.path.as_str();
        let Some((strict, allowed)) = templates.get(&wanted.to_lowercase()) else {
            out.push(Problem::warning(
                path,
                line_of("template"),
                "template",
                format!("template `{wanted}` is not a template of this store"),
            ));
            continue;
        };
        if !strict {
            continue;
        }
        for name in item.fields.attributes.iter().filter_map(|a| name_of(a)) {
            if name != "kind" && !allowed.contains(&name) {
                let allowed = if allowed.is_empty() {
                    "none".to_string()
                } else {
                    allowed.join(", ")
                };
                out.push(Problem::warning(
                    path,
                    line_of("attributes"),
                    "template",
                    format!("attribute {name} is not allowed by strict template {wanted}; it allows: {allowed}"),
                ));
            }
        }
    }
}

/// `format` is the store format `stone/config.yml` names.
fn entry_problems(snapshot: &Snapshot, format: u32, entry: &Entry, out: &mut Vec<Problem>) {
    let path = entry.path.as_str();
    let doc = match &entry.doc {
        Err(e) => {
            let line = match e {
                FrontmatterError::Yaml(y) => y.location().map_or(1, |l| l.line() + 1),
                _ => 1,
            };
            out.push(Problem::new(path, line, "frontmatter", e.to_string()));
            return;
        }
        Ok(doc) => doc,
    };
    for (line, reason) in doc.subset_problems() {
        out.push(Problem::new(path, line, "subset", reason));
    }
    let Some(item) = &entry.item else { return };

    if item.fields.title.as_deref().is_none_or(|t| t.trim().is_empty()) {
        out.push(Problem::new(
            path,
            doc.key_line("title").unwrap_or(1),
            "title",
            "add `title:` with a short name",
        ));
    }

    let type_line = doc.key_line("type").unwrap_or(1);
    let Some(name) = &item.type_name else {
        out.push(Problem::new(path, 1, "type", format!("add `type:`; one of {TYPES}")));
        return;
    };
    let Some(ty) = ItemType::from_name(name) else {
        out.push(Problem::new(
            path,
            type_line,
            "type",
            format!("unknown type `{name}`; one of {TYPES}"),
        ));
        return;
    };

    // Loading reads an old `type: doc|plan|reference` as a document; a format-3 store should not hold one.
    if let Some(old) = doc.get_str("type").as_deref().and_then(DocKind::from_name)
        && format >= STORE_FORMAT
    {
        out.push(Problem::new(
            path,
            type_line,
            "type",
            format!(
                "write `type: document` and `kind: {}`; `stone migrate` does it for every file",
                old.as_str()
            ),
        ));
    }

    let folder = entry.id.as_str().split_once('/').map(|(f, _)| f);
    let wanted = item.doc_kind().map_or(ty.folder(), DocKind::folder);
    if folder != Some(wanted) {
        out.push(Problem::new(
            path,
            type_line,
            "folder",
            format!("a {} belongs in stone/{wanted}/", item.type_label()),
        ));
        return;
    }

    let kind = match ty {
        ItemType::Task => NumberedKind::Task,
        ItemType::Milestone => NumberedKind::Milestone,
        ItemType::Decision => NumberedKind::Decision,
        _ => return,
    };
    let scheme = &snapshot.scheme;
    let canonical = scheme
        .number(&entry.id)
        .filter(|(k, _)| *k == kind)
        .map(|(_, n)| scheme.numbered_id(kind, n));
    match canonical {
        Some(id) if id == entry.id => {}
        Some(id) => {
            let file = id.as_str().rsplit('/').next().unwrap_or_default();
            out.push(Problem::new(path, 1, "file-name", format!("name the file {file}.md")));
        }
        None => {
            let pattern = match kind {
                NumberedKind::Task => format!("{}-<number>.md", scheme.task_prefix),
                NumberedKind::Milestone => "M-<number>.md".to_string(),
                NumberedKind::Decision => "ADR-<number>.md".to_string(),
            };
            out.push(Problem::new(path, 1, "file-name", format!("name the file {pattern}")));
        }
    }
}

fn duplicate_ids(snapshot: &Snapshot, out: &mut Vec<Problem>) {
    let mut groups: BTreeMap<String, Vec<&Entry>> = BTreeMap::new();
    for entry in &snapshot.entries {
        let key = snapshot
            .scheme
            .short(&entry.id)
            .unwrap_or_else(|| entry.id.as_str().to_string())
            .to_lowercase();
        groups.entry(key).or_default().push(entry);
    }
    for members in groups.values().filter(|m| m.len() > 1) {
        let paths: Vec<&str> = members.iter().map(|e| e.path.as_str()).collect();
        let message = format!(
            "same id as {}; give one a new number (`stone edit <path> --renumber`) or remove one",
            paths.join(", ")
        );
        for entry in members {
            out.push(Problem::new(&entry.path, 1, "duplicate-id", message.clone()));
        }
    }
}
