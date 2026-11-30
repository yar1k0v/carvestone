//! Memory banks. The user bank is one store per machine (`STONE_MEMORY`, else `~/.stone/memory`)
//! that every project and harness shares; the project bank is the project's own store, committed
//! with it. Both hold memories the same way. Each memory is one file under `stone/mem/` that is never
//! rewritten: a change is a new memory that supersedes the old one and forget writes a tombstone, so
//! writes take no lock and git syncs of the store never conflict.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use carvestone_core::{ItemId, ItemType, MEMORY_CATEGORIES, STORE_FORMAT};
use carvestone_store::write::write_new;
use carvestone_store::{Document, Entry, StoreError};
use serde::Serialize;
use serde_norway::Value;

use crate::create::{INDEX, now, today};
use crate::new_item::ascii_slug;
use crate::repo::{EngineError, Repo};

/// Longest slug of a memory id, before a collision suffix.
const SLUG_CHARS: usize = 40;

/// Names tried after the plain slug before a write gives up.
const NAME_TRIES: u32 = 32;

/// The folder of the memory store: `STONE_MEMORY` when set and not empty, else `.stone/memory`
/// under HOME, else under USERPROFILE. `var` reads the environment, so tests set no variables.
pub fn root(var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, EngineError> {
    let set = |key: &str| var(key).filter(|v| !v.is_empty());
    if let Some(dir) = set("STONE_MEMORY") {
        return Ok(PathBuf::from(dir));
    }
    set("HOME")
        .or_else(|| set("USERPROFILE"))
        .map(|home| PathBuf::from(home).join(".stone").join("memory"))
        .ok_or_else(|| EngineError::Invalid("set STONE_MEMORY or HOME to place the memory store".into()))
}

/// Writes `text` to `path` unless a file is there; another writer that won the race is no error.
fn create_once(path: &Path, text: &str) -> Result<(), EngineError> {
    if path.is_file() {
        return Ok(());
    }
    match write_new(path, text) {
        Ok(()) | Err(StoreError::Exists(_)) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Opens the memory store at `root`, creating its `stone/config.yml`, `stone/index.md` and
/// `stone/mem/` when missing. Refused when the store that opens is not at `root`, so a bank
/// folder inside a project never opens the project's store, and when its config is not the memory
/// store's (`project: memory`, `task_prefix: MEM`).
pub fn open_at(root: &Path) -> Result<Repo, EngineError> {
    let data = root.join("stone");
    create_once(
        &data.join("config.yml"),
        &format!("project: memory\ntask_prefix: MEM\nformat: {STORE_FORMAT}\n"),
    )?;
    create_once(&data.join("index.md"), INDEX)?;
    let mem = data.join("mem");
    std::fs::create_dir_all(&mem).map_err(|source| StoreError::Io {
        path: mem.display().to_string(),
        source,
    })?;
    let repo = Repo::open(root)?;
    let config = &repo.store.config;
    if config.project != "memory" || config.task_prefix != "MEM" {
        return Err(EngineError::Invalid(format!(
            "{} holds a project store ({}), not the memory store; point STONE_MEMORY at another folder",
            root.display(),
            config.project
        )));
    }
    let want = std::path::absolute(root).map_err(|source| StoreError::Io {
        path: root.display().to_string(),
        source,
    })?;
    if repo.store.layout.root != want {
        return Err(EngineError::Invalid(format!(
            "{} is not the root of the memory store it opened",
            root.display()
        )));
    }
    Ok(repo)
}

/// The memory store this process uses: `open_at(root(env))`.
pub fn open() -> Result<Repo, EngineError> {
    open_at(&root(|key| std::env::var_os(key))?)
}

/// What a new memory says; `write` adds `created`, `checked` and, when absent, `valid_from`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewMemory {
    pub title: String,
    /// `rule`, `fact` or `episode`; tombstones only come from `forget`.
    pub kind: String,
    /// `personal`, `team` or `project:<name>`.
    pub scope: String,
    pub category: Option<String>,
    /// What the memory is about, as `<project>:<id or path>`; never link-checked.
    pub about: Vec<String>,
    pub keys: Vec<String>,
    pub source: Option<String>,
    /// The harness that wrote it (episodes).
    pub harness: Option<String>,
    /// The git branch of the project when it was written (episodes).
    pub branch: Option<String>,
    pub valid_from: Option<String>,
    /// The id of the memory this one replaces.
    pub supersedes: Option<String>,
    pub body: String,
}

/// Which bank a memory lives in: the project's own store or the user bank shared by every project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Bank {
    Project,
    User,
}

impl Bank {
    pub fn as_str(self) -> &'static str {
        match self {
            Bank::Project => "project",
            Bank::User => "user",
        }
    }
}

/// The bank `repo` is: the user bank when its config is the memory store's, else a project bank.
pub fn bank_of(repo: &Repo) -> Bank {
    let config = &repo.store.config;
    if config.project == "memory" && config.task_prefix == "MEM" {
        Bank::User
    } else {
        Bank::Project
    }
}

/// One memory as its file says.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Memory {
    pub id: String,
    pub bank: Bank,
    pub title: String,
    pub kind: String,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub created: String,
    pub valid_from: String,
    pub checked: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
    pub body: String,
}

impl Memory {
    /// The day the memory holds from: `valid_from`, else the date part of `created`.
    pub fn date(&self) -> &str {
        if self.valid_from.is_empty() {
            self.created.get(..10).unwrap_or(self.created.as_str())
        } else {
            self.valid_from.as_str()
        }
    }
}

/// `YYYY-MM-DD`: ten characters, digits with dashes at 5 and 8.
pub fn is_date(s: &str) -> bool {
    s.len() == 10
        && s.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

/// The first non-blank line of `text`, trimmed and cut at the last space before `max` characters.
pub fn first_line(text: &str, max: usize) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    if line.chars().count() <= max {
        return line.to_string();
    }
    let cut: String = line.chars().take(max).collect();
    match cut.rfind(' ') {
        Some(i) if i > 0 => cut[..i].trim_end().to_string(),
        _ => cut,
    }
}

fn check_scope(scope: &str) -> Result<(), EngineError> {
    let valid = match scope {
        "personal" | "team" => true,
        _ => scope.strip_prefix("project:").is_some_and(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        }),
    };
    if valid {
        Ok(())
    } else {
        Err(EngineError::Invalid(format!(
            "scope `{scope}` is not valid; use personal, team or project:<name>"
        )))
    }
}

/// The scope of a project's memories: `project:<name>` with every character of the name outside
/// `[A-Za-z0-9._-]` turned into `-`, so any project name gives a valid scope.
pub fn project_scope(name: &str) -> String {
    let name: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("project:{name}")
}

/// Checks what `write` checks before it touches the disk, so a caller can refuse bad input early.
pub fn validate(new: &NewMemory) -> Result<(), EngineError> {
    if !matches!(new.kind.as_str(), "rule" | "fact" | "episode") {
        return Err(EngineError::Invalid(format!(
            "kind `{}` is not valid; use rule, fact or episode",
            new.kind
        )));
    }
    check_fields(new)
}

fn check_fields(new: &NewMemory) -> Result<(), EngineError> {
    if new.title.trim().is_empty() {
        return Err(EngineError::Invalid("a memory needs a title".into()));
    }
    check_scope(&new.scope)?;
    if let Some(category) = new.category.as_deref().map(str::trim).filter(|c| !c.is_empty())
        && !MEMORY_CATEGORIES.contains(&category)
    {
        return Err(EngineError::Invalid(format!(
            "category `{category}` is not valid; use one of: {}",
            MEMORY_CATEGORIES.join(", ")
        )));
    }
    if let Some(day) = &new.valid_from
        && !is_date(day)
    {
        return Err(EngineError::Invalid(format!(
            "valid_from `{day}` is not a date such as 2026-11-28"
        )));
    }
    Ok(())
}

/// The slug of a memory id: the ASCII slug of the title cut at a `-` to 40 characters, or `memory`.
fn slug(title: &str) -> String {
    let full = ascii_slug(title);
    let cut = if full.len() > SLUG_CHARS {
        let head = &full[..SLUG_CHARS];
        match head.rfind('-') {
            Some(i) if i > 0 => &head[..i],
            _ => head,
        }
    } else {
        full.as_str()
    };
    let cut = cut.trim_matches('-');
    if cut.is_empty() {
        "memory".to_string()
    } else {
        cut.to_string()
    }
}

/// Writes a new memory and returns its id, `mem/<slug>` or, when that is taken,
/// `mem/<slug>-<6 hex>`. No lock and no counter: the file is created only if its name is free.
pub fn write(repo: &Repo, new: &NewMemory) -> Result<ItemId, EngineError> {
    validate(new)?;
    write_any(repo, new)
}

fn write_any(repo: &Repo, new: &NewMemory) -> Result<ItemId, EngineError> {
    check_fields(new)?;
    let supersedes = match &new.supersedes {
        Some(target) => {
            let snapshot = repo.snapshot()?;
            let (entry, _) = snapshot.resolve(target.trim())?;
            let old = memory_of(entry, bank_of(repo))
                .ok_or_else(|| EngineError::Invalid(format!("{} is not a memory", entry.id)))?;
            if old.kind == "tombstone" {
                return Err(EngineError::Invalid(format!(
                    "{} is a tombstone; it cannot be superseded",
                    old.id
                )));
            }
            if let Some(newer) = snapshot
                .entries
                .iter()
                .filter_map(|e| memory_of(e, bank_of(repo)))
                .find(|m| m.supersedes.as_deref() == Some(old.id.as_str()))
            {
                return Err(EngineError::Invalid(format!(
                    "{} is already superseded by {}; supersede that one instead",
                    old.id, newer.id
                )));
            }
            Some(old.id)
        }
        None => None,
    };
    let body = new.body.trim();
    let start = if body.is_empty() {
        "---\ntype: memory\n---\n".to_string()
    } else {
        format!("---\ntype: memory\n---\n\n{body}\n")
    };
    let mut doc = Document::parse(&start)?;
    let text = |s: &str| Value::String(s.trim().to_string());
    let list = |v: &[String]| {
        Value::Sequence(
            v.iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| Value::String(s.to_string()))
                .collect(),
        )
    };
    let given = |v: &Option<String>| {
        v.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    doc.set("title", text(&new.title))?;
    doc.set("kind", text(&new.kind))?;
    doc.set("scope", text(&new.scope))?;
    if let Some(category) = given(&new.category) {
        doc.set("category", text(&category))?;
    }
    if new.about.iter().any(|a| !a.trim().is_empty()) {
        doc.set("about", list(&new.about))?;
    }
    if new.keys.iter().any(|k| !k.trim().is_empty()) {
        doc.set("keys", list(&new.keys))?;
    }
    for (key, value) in [
        ("source", &new.source),
        ("harness", &new.harness),
        ("branch", &new.branch),
    ] {
        if let Some(value) = given(value) {
            doc.set(key, text(&value))?;
        }
    }
    doc.set("created", text(&now()))?;
    let today = today();
    doc.set(
        "valid_from",
        text(&given(&new.valid_from).unwrap_or_else(|| today.clone())),
    )?;
    doc.set("checked", text(&today))?;
    if let Some(target) = &supersedes {
        doc.set("supersedes", text(target))?;
    }
    let file = doc.to_text();
    let base = slug(&new.title);
    for attempt in 0..=NAME_TRIES {
        let name = if attempt == 0 {
            format!("mem/{base}")
        } else {
            let hash = blake3::hash(format!("{file}\n{attempt}").as_bytes())
                .to_hex()
                .to_string();
            format!("mem/{base}-{}", &hash[..6])
        };
        let id = ItemId::from_path(&name);
        match repo.store.append(&id, &file) {
            Ok(()) => return Ok(id),
            Err(StoreError::Exists(_)) => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(EngineError::Conflict(format!(
        "mem/{base}: {NAME_TRIES} names are taken; give the memory another title"
    )))
}

/// Forgets a memory by writing a tombstone that supersedes it; the memory's file stays.
pub fn forget(repo: &Repo, id: &str) -> Result<ItemId, EngineError> {
    let snapshot = repo.snapshot()?;
    let (entry, _) = snapshot.resolve(id.trim())?;
    let target =
        memory_of(entry, bank_of(repo)).ok_or_else(|| EngineError::Invalid(format!("{} is not a memory", entry.id)))?;
    if target.kind == "tombstone" {
        return Err(EngineError::Invalid(format!("{} is a tombstone already", target.id)));
    }
    let tombstone = NewMemory {
        title: format!("forget {}", target.title),
        kind: "tombstone".into(),
        scope: target.scope.clone(),
        supersedes: Some(target.id.clone()),
        ..Default::default()
    };
    write_any(repo, &tombstone)
}

/// The memory an entry holds; `None` for any other item or an unreadable file.
fn memory_of(entry: &Entry, bank: Bank) -> Option<Memory> {
    let item = entry.item.as_ref()?;
    if item.item_type() != Some(ItemType::Memory) {
        return None;
    }
    let doc = entry.doc.as_ref().ok()?;
    let field = |key: &str| doc.get_str(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let list = |key: &str| doc.get_list(key).unwrap_or_default();
    Some(Memory {
        id: entry.id.to_string(),
        bank,
        title: field("title").unwrap_or_default(),
        kind: field("kind").unwrap_or_default(),
        scope: field("scope").unwrap_or_default(),
        category: field("category"),
        about: list("about"),
        keys: list("keys"),
        source: field("source"),
        harness: field("harness"),
        branch: field("branch"),
        created: field("created").unwrap_or_default(),
        valid_from: field("valid_from").unwrap_or_default(),
        checked: field("checked").unwrap_or_default(),
        supersedes: field("supersedes"),
        body: item.body.trim().to_string(),
    })
}

/// Every memory on disk, tombstones and replaced ones included, oldest first by (created, id).
pub fn all(repo: &Repo) -> Result<Vec<Memory>, EngineError> {
    let bank = bank_of(repo);
    let mut out: Vec<Memory> = repo.store.scan()?.iter().filter_map(|e| memory_of(e, bank)).collect();
    out.sort_by(|a, b| (&a.created, &a.id).cmp(&(&b.created, &b.id)));
    Ok(out)
}

/// The memories that hold now: none that another memory supersedes, and no tombstone. `scope`
/// keeps exactly that scope; `project` keeps personal, team and `project:<project>`. Oldest first.
pub fn list(repo: &Repo, scope: Option<&str>, project: Option<&str>) -> Result<Vec<Memory>, EngineError> {
    let all = all(repo)?;
    let replaced: HashSet<String> = all.iter().filter_map(|m| m.supersedes.clone()).collect();
    let own = project.map(project_scope);
    Ok(all
        .into_iter()
        .filter(|m| m.kind != "tombstone" && !replaced.contains(&m.id))
        .filter(|m| scope.is_none_or(|s| m.scope == s))
        .filter(|m| {
            own.as_deref()
                .is_none_or(|own| m.scope == "personal" || m.scope == "team" || m.scope == own)
        })
        .collect())
}

/// The memories that hold now in every bank given, each bank as [`list`] keeps them, banks in
/// the order given.
pub fn list_in(banks: &[&Repo], scope: Option<&str>, project: Option<&str>) -> Result<Vec<Memory>, EngineError> {
    let mut out = Vec::new();
    for bank in banks {
        out.extend(list(bank, scope, project)?);
    }
    Ok(out)
}

/// The first bank, in the order given, that holds a memory with this id.
pub fn holder<'a>(banks: &[&'a Repo], id: &str) -> Option<&'a Repo> {
    banks.iter().copied().find(|bank| {
        bank.snapshot().ok().is_some_and(|snapshot| {
            snapshot
                .resolve(id.trim())
                .is_ok_and(|(entry, _)| memory_of(entry, bank_of(bank)).is_some())
        })
    })
}

/// Forgets a memory of whichever bank holds it, the first given first.
pub fn forget_in(banks: &[&Repo], id: &str) -> Result<ItemId, EngineError> {
    match holder(banks, id) {
        Some(bank) => forget(bank, id),
        None => Err(EngineError::Invalid(format!("no bank holds a memory {}", id.trim()))),
    }
}
