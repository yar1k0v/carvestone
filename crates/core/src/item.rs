//! Item envelope: the typed frontmatter keys, provenance and trust.
//!
//! One flat `Fields` struct holds every key of every type; per-type rules live
//! in `stone check`. Keys Carvestone does not know stay in the file text and
//! never enter this model. Trust is derived from `verified`, never stored.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::id::{DocKind, ItemId, ItemType};

/// Who did something and when (OKF `generated` / `verified` shape). Both are
/// kept as written; `trust` and `stone check` judge them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub by: String,
    /// ISO-8601 date or datetime as text. The YAML parser has no timestamp type,
    /// so an unquoted `2026-10-16` reads as this string.
    pub at: String,
}

/// OKF v0.2 actor: `human:<id>`, `process:<id>` or `<producer>[/<version>]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    Human(String),
    Process(String),
    Producer { name: String, version: Option<String> },
}

fn is_part(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

impl FromStr for Actor {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        const HINT: &str =
            "expected `human:<id>`, `process:<id>` or `<producer>[/<version>]` made of letters, digits, `.`, `_`, `-`";
        if let Some(id) = s.strip_prefix("human:") {
            return if is_part(id) {
                Ok(Actor::Human(id.to_string()))
            } else {
                Err(Error::InvalidActor(s.into(), HINT))
            };
        }
        if let Some(id) = s.strip_prefix("process:") {
            return if is_part(id) {
                Ok(Actor::Process(id.to_string()))
            } else {
                Err(Error::InvalidActor(s.into(), HINT))
            };
        }
        let (name, version) = match s.split_once('/') {
            Some((n, v)) => (n, Some(v)),
            None => (s, None),
        };
        if !is_part(name) || version.is_some_and(|v| !is_part(v)) {
            return Err(Error::InvalidActor(s.into(), HINT));
        }
        Ok(Actor::Producer {
            name: name.to_string(),
            version: version.map(str::to_string),
        })
    }
}

impl fmt::Display for Actor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Actor::Human(id) => write!(f, "human:{id}"),
            Actor::Process(id) => write!(f, "process:{id}"),
            Actor::Producer { name, version: None } => write!(f, "{name}"),
            Actor::Producer { name, version: Some(v) } => write!(f, "{name}/{v}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Trust {
    Unverified,
    MachineConfirmed,
    HumanReviewed,
}

/// No verifier: unverified. Any valid `human:` verifier: human-reviewed.
/// Otherwise machine-confirmed. An unparsable `by` is never a human.
pub fn trust(verified: &[Stamp]) -> Trust {
    if verified.is_empty() {
        return Trust::Unverified;
    }
    if verified
        .iter()
        .any(|s| matches!(s.by.parse::<Actor>(), Ok(Actor::Human(_))))
    {
        Trust::HumanReviewed
    } else {
        Trust::MachineConfirmed
    }
}

pub const LIST_KEYS: [&str; 12] = [
    "tags",
    "links",
    "depends_on",
    "components",
    "paths",
    "code",
    "entry",
    "uses",
    "libraries",
    "values",
    "attributes",
    "allows",
];

/// The levels a doc may name in `level`, top first: business, product, feature and spec, then the design levels hld and lld.
pub const LEVELS: [&str; 6] = ["business", "product", "feature", "spec", "hld", "lld"];

/// The store format this build reads and writes, kept in `stone/config.yml` as `format:` (absent = 1).
/// 1 = before CS-295; 2 = doc levels business, product, feature and spec, and the `feature` relation;
/// 3 = doc, plan and reference are one `type: document` with the old type in `kind` (CS-330).
/// Bump it when an older stone would misread items.
pub const STORE_FORMAT: u32 = 3;

/// The store format an item needs: 3 for `type: document`, `type: attribute` or `type: template`; 2 when it names a `feature` or one of
/// the levels business, product, feature or spec; else 1.
pub fn format_of(type_name: Option<&str>, level: Option<&str>, has_feature: bool) -> u32 {
    let new_level = matches!(level, Some("business" | "product" | "feature" | "spec"));
    if [ItemType::Document, ItemType::Attribute, ItemType::Template]
        .iter()
        .any(|ty| type_name == Some(ty.as_str()))
    {
        3
    } else if has_feature || new_level {
        2
    } else {
        1
    }
}

/// The `kind` values a memory may carry. `rule`: one sentence, shown first. `fact`: one claim in
/// 1-3 sentences. `episode`: the summary of one session, never rewritten. `tombstone`: forgets the
/// memory it supersedes.
pub const MEMORY_KINDS: [&str; 4] = ["rule", "fact", "episode", "tombstone"];

/// The `category` values a memory may carry.
pub const MEMORY_CATEGORIES: [&str; 6] = [
    "convention",
    "gotcha",
    "command",
    "fix",
    "preference",
    "decision-candidate",
];

/// The `kind` values a system may carry: a person, or a system outside the product.
pub const SYSTEM_KINDS: [&str; 2] = ["person", "external"];

/// The `kind` values a container may carry: a data store or a message bus.
pub const CONTAINER_KINDS: [&str; 1] = ["store"];

pub const SCALAR_KEYS: [&str; 23] = [
    "title",
    "description",
    "status",
    "created",
    "closed",
    "stale_after",
    "priority",
    "kind",
    "milestone",
    "plan",
    "assignee",
    "target",
    "supersedes",
    "resource",
    "library",
    "version",
    "order",
    "technology",
    "parent",
    "level",
    "feature",
    "template",
    "strict",
];

/// Every typed frontmatter key of every item type. `type` lives in
/// `Item.type_name`; unknown keys are never stored here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Fields {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    /// The day a task was done; `stone task move` writes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale_after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    /// A string so `1.40` never becomes `1.4`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub technology: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// The level of a doc: `business`, `product`, `feature`, `spec`, `hld` or `lld`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    /// The feature doc a plan, milestone or task serves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// The template a document was made from, by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// `true` on a template whose documents may carry only the attributes it allows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strict: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub code: Vec<String>,
    /// Where execution of an arch element starts: `path#Symbol` or `path`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entry: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub libraries: Vec<String>,
    /// The values an attribute allows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// The attributes a document carries, each `name=value`; its `kind` is attribute `kind`. On a
    /// template, the defaults its new documents start with.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<String>,
    /// The attribute names a template allows its documents to carry.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub allows: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generated: Option<Stamp>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub verified: Vec<Stamp>,
}

impl Fields {
    pub fn list_mut(&mut self, key: &str) -> Option<&mut Vec<String>> {
        match key {
            "tags" => Some(&mut self.tags),
            "links" => Some(&mut self.links),
            "depends_on" => Some(&mut self.depends_on),
            "components" => Some(&mut self.components),
            "paths" => Some(&mut self.paths),
            "code" => Some(&mut self.code),
            "entry" => Some(&mut self.entry),
            "uses" => Some(&mut self.uses),
            "libraries" => Some(&mut self.libraries),
            "values" => Some(&mut self.values),
            "attributes" => Some(&mut self.attributes),
            "allows" => Some(&mut self.allows),
            _ => None,
        }
    }

    pub fn scalar_mut(&mut self, key: &str) -> Option<&mut Option<String>> {
        match key {
            "title" => Some(&mut self.title),
            "description" => Some(&mut self.description),
            "status" => Some(&mut self.status),
            "created" => Some(&mut self.created),
            "closed" => Some(&mut self.closed),
            "stale_after" => Some(&mut self.stale_after),
            "priority" => Some(&mut self.priority),
            "kind" => Some(&mut self.kind),
            "milestone" => Some(&mut self.milestone),
            "plan" => Some(&mut self.plan),
            "assignee" => Some(&mut self.assignee),
            "target" => Some(&mut self.target),
            "supersedes" => Some(&mut self.supersedes),
            "resource" => Some(&mut self.resource),
            "library" => Some(&mut self.library),
            "version" => Some(&mut self.version),
            "order" => Some(&mut self.order),
            "technology" => Some(&mut self.technology),
            "parent" => Some(&mut self.parent),
            "level" => Some(&mut self.level),
            "feature" => Some(&mut self.feature),
            "template" => Some(&mut self.template),
            "strict" => Some(&mut self.strict),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub id: ItemId,
    pub type_name: Option<String>,
    pub fields: Fields,
    pub body: String,
    /// The file line (1-based) of the body's first line.
    pub body_line: usize,
}

impl Item {
    pub fn item_type(&self) -> Option<ItemType> {
        self.type_name.as_deref().and_then(ItemType::from_name)
    }

    /// The kind of a document (an unknown kind is a doc); `None` for any other type.
    pub fn doc_kind(&self) -> Option<DocKind> {
        (self.item_type() == Some(ItemType::Document)).then(|| DocKind::of(self.fields.kind.as_deref()))
    }

    /// True when this is a document that carries attribute `name` with `value`: its `kind` for
    /// `kind`, else any `name=value` entry of `attributes`; both sides compared trimmed.
    pub fn has_attribute(&self, name: &str, value: &str) -> bool {
        if self.doc_kind().is_none() {
            return false;
        }
        let (name, value) = (name.trim(), value.trim());
        if name == "kind" {
            return self.fields.kind.as_deref().map(str::trim) == Some(value);
        }
        self.fields.attributes.iter().any(|entry| {
            entry
                .split_once('=')
                .is_some_and(|(key, have)| key.trim() == name && have.trim() == value)
        })
    }

    /// The type as lists, search and the API show it: a document's kind (doc, plan or reference),
    /// else the type name.
    pub fn type_label(&self) -> &str {
        match self.doc_kind() {
            Some(kind) => kind.as_str(),
            None => self.type_name.as_deref().unwrap_or_default(),
        }
    }
}
