//! Converts an old-format stone store (stone/tasks, stone/docs, stone/arch, ...) into a vault of the
//! standard layout. The store is only read. The text of a note is kept as it is; what changes is its
//! place, its links (written as "[[path]]" under front matter keys, and as full paths in the text) and
//! its links to code, which are dropped: a document never points at code.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use anyhow::{Context, Result, bail};
use indexmap::IndexMap;
use regex::{Captures, Regex};
use serde::Serialize;

use crate::text;
use crate::vault;

/// The folders of the store: old folder, type name for the counts, vault folder.
/// Documents (None) go by their "level", see doc_folder.
const FOLDERS: [(&str, &str, Option<&str>); 8] = [
    ("tasks", "task", Some("delivery/tasks")),
    ("plans", "plan", Some("delivery/plans")),
    ("milestones", "milestone", Some("delivery/milestones")),
    ("arch", "architecture", Some("architecture/components")),
    ("decisions", "decision", Some("architecture/decisions")),
    ("mem", "memory", Some("library/memory")),
    ("refs", "reference", Some("library/references")),
    ("docs", "document", None),
];
/// Front matter keys whose values are links to other notes.
const REL: [&str; 11] = [
    "links",
    "depends_on",
    "components",
    "plan",
    "milestone",
    "parent",
    "uses",
    "about",
    "supersedes",
    "realises",
    "tasks",
];
/// The old link from a task or milestone to its feature document, and the key it becomes.
const RENAME: (&str, &str) = ("feature", "about");
/// Keys that list code files. Only a value that names a note of the store is kept, as a link.
const CODE_KEYS: [&str; 2] = ["paths", "modified_files"];
/// The one type that keeps "code" and "entry": a component says which folders it covers.
const KEEPS_CODE: &str = "architecture";

const QUOTES: [char; 2] = ['\'', '"'];

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)([^\]]*)\]\]").expect("regex"));

/// The vault folder of a document, by its "level". A level that says nothing lands in library/docs,
/// the place for documents nobody has sorted yet.
fn doc_folder(level: &str) -> &'static str {
    match level {
        "business" | "product" => "business",
        "feature" => "functional",
        "hld" | "lld" => "architecture",
        _ => "library/docs",
    }
}

#[derive(Serialize)]
pub struct Report {
    /// Notes written into the vault.
    pub notes: usize,
    /// What happened, by kind: notes in and out per type, relations per key, links rewritten or dropped.
    pub counts: BTreeMap<String, i64>,
    /// Links that name no note of the store, most frequent first. In front matter they are kept under
    /// "<key>_unresolved"; in the text they are left as written.
    pub unresolved: IndexMap<String, i64>,
    /// The first code links dropped, as examples.
    pub dropped_code_examples: Vec<String>,
    /// What is in the store and not in the vault, with the reason.
    pub not_converted: Vec<String>,
    /// Old id of each note to its path in the vault.
    pub idmap: BTreeMap<String, String>,
}

pub struct Conversion {
    /// (path inside the vault, content): the notes, the meta.json files and index.md.
    pub files: Vec<(String, String)>,
    pub report: Report,
}

struct Note {
    text: String,
    new: String,
    kind: &'static str,
}

struct Store<'a> {
    folder: &'a str,
    /// old id to new path
    idmap: BTreeMap<String, String>,
    /// last part of an old id to the ids that end in it
    stems: HashMap<String, Vec<String>>,
    counts: BTreeMap<String, i64>,
    unresolved: IndexMap<String, i64>,
    dropped: Vec<String>,
}

impl Store<'_> {
    fn count(&mut self, what: impl Into<String>, n: i64) {
        *self.counts.entry(what.into()).or_insert(0) += n;
    }

    fn drop_code(&mut self, kind: &str, value: &str) {
        self.count(format!("code links dropped:{kind}"), 1);
        if self.dropped.len() < 5 {
            self.dropped.push(value.to_string());
        }
    }

    /// A note id as the old stone wrote it ("tasks/SHOP-1", "[[SHOP-1|label]]", "product:ADR-2",
    /// "stone/docs/scope.md") to the note's path in the vault.
    fn resolve(&self, value: &str) -> Option<&str> {
        let v = value.trim().trim_matches(QUOTES).trim();
        let v = v.strip_prefix("[[").unwrap_or(v);
        let v = v.strip_suffix("]]").unwrap_or(v);
        let v = v.split('|').next().unwrap_or(v);
        let mut v = v.split('#').next().unwrap_or(v).trim();
        // A scope in front, "product:ADR-2". "https://..." is not one.
        if let Some((scope, rest)) = v.split_once(':') {
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
            if !scope.is_empty() && scope.chars().all(plain) && !rest.starts_with('/') {
                v = rest;
            }
        }
        let v = v
            .strip_prefix(self.folder)
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(v);
        let v = v.strip_suffix(".md").unwrap_or(v);
        if let Some(new) = self.idmap.get(v) {
            return Some(new);
        }
        if v.contains('/') {
            return None;
        }
        match self.stems.get(v).map(Vec::as_slice) {
            Some([one]) => self.idmap.get(one).map(String::as_str),
            _ => None,
        }
    }

    /// The text with every [[link]] to a note written as the note's vault path. Code is left as written.
    fn rewrite_body(&mut self, body: &str, kind: &str) -> String {
        let mut out = String::with_capacity(body.len());
        for (code, piece) in text::pieces(body) {
            if code {
                self.count(
                    "body wikilinks in code (left as written)",
                    LINK.find_iter(piece).count() as i64,
                );
                out.push_str(piece);
                continue;
            }
            let relinked = LINK.replace_all(piece, |m: &Captures| {
                if is_code(&m[1]) {
                    self.count(format!("body code wikilinks left as text:{kind}"), 1);
                    return m[0].to_string();
                }
                match self.resolve(&m[1]).map(str::to_string) {
                    Some(new) => {
                        self.count("body wikilinks rewritten", 1);
                        format!("[[{new}{}]]", &m[2])
                    }
                    None => {
                        self.count("body wikilinks not a note (left as written)", 1);
                        *self.unresolved.entry(format!("body [[{}]]", m[1].trim())).or_insert(0) += 1;
                        m[0].to_string()
                    }
                }
            });
            out.push_str(&relinked);
        }
        out
    }
}

fn is_code(value: &str) -> bool {
    let v = value.trim().trim_matches(QUOTES).trim_start_matches('[');
    v.starts_with("code:")
}

/// (front matter lines, body) the way the old stone split a note; the body keeps every byte.
fn split(text: &str) -> (Option<Vec<&str>>, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (None, text);
    };
    match rest.find("\n---") {
        Some(end) => (Some(rest[..end].split('\n').collect()), &rest[end + 4..]),
        None => (None, text),
    }
}

/// The front matter as fields in order: the key, or None for a line that is no field, and its lines.
fn fields<'a>(lines: &[&'a str]) -> Vec<(Option<&'a str>, Vec<&'a str>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let mut j = i + 1;
        while j < lines.len() && (lines[j].starts_with([' ', '\t']) || lines[j].starts_with("- ")) {
            j += 1;
        }
        let end = lines[i].find(|c: char| !(c.is_ascii_alphabetic() || c == '_'));
        let key = end
            .filter(|e| *e > 0 && lines[i][*e..].starts_with(':'))
            .map(|e| &lines[i][..e]);
        out.push((key, lines[i..j].to_vec()));
        i = j;
    }
    out
}

/// The values of a field: "key: [a, b]", "key: a", or a list of "- a" lines under the key.
fn values(block: &[&str]) -> Vec<String> {
    let unquote = |x: &str| x.trim().trim_matches(QUOTES).to_string();
    let first = block[0].split_once(':').map_or("", |(_, v)| v).trim();
    if first.starts_with('[') && !first.starts_with("[[") {
        let inner = first.trim_matches(['[', ']']);
        return inner.split(',').filter(|x| !x.trim().is_empty()).map(unquote).collect();
    }
    if !first.is_empty() {
        return vec![first.trim_matches(QUOTES).to_string()];
    }
    let items = block[1..].iter().filter_map(|line| {
        let rest = line.trim_start().strip_prefix('-')?;
        rest.starts_with(char::is_whitespace).then(|| unquote(rest))
    });
    items.collect()
}

/// Reads the store at root/folder and returns the files of the vault. Nothing is written.
pub fn convert(root: &str, folder: &str, product: &str) -> Result<Conversion> {
    let src = format!("{root}/{folder}");
    let mut not_converted = Vec::new();
    let mut crlf = 0;

    // Pass 1: where every note goes.
    let mut notes: BTreeMap<String, Note> = BTreeMap::new();
    for (old, kind, new) in FOLDERS {
        let mut files = Vec::new();
        walk(&src, old, &mut files).with_context(|| format!("cannot read {src}/{old}"))?;
        for rel in files {
            let Some(id) = rel.strip_suffix(".md") else {
                if !rel.ends_with("/.gitkeep") {
                    not_converted.push(format!("{folder}/{rel}: not a markdown note"));
                }
                continue;
            };
            let path = format!("{src}/{rel}");
            let bytes = std::fs::read(&path).with_context(|| format!("cannot read {path}"))?;
            let Ok(raw) = String::from_utf8(bytes) else {
                not_converted.push(format!(
                    "{folder}/{rel}: not UTF-8 text; save it as UTF-8 and copy it by hand"
                ));
                continue;
            };
            crlf += i64::from(raw.contains('\r'));
            let text = text::normalise(raw.as_bytes());
            let target = new.unwrap_or_else(|| {
                let front = split(&text).0.unwrap_or_default();
                let level = fields(&front)
                    .iter()
                    .filter(|(key, _)| *key == Some("level"))
                    .filter_map(|(_, block)| values(block).into_iter().next())
                    .next_back();
                doc_folder(level.as_deref().unwrap_or(""))
            });
            let inside = id.split_once('/').map_or(id, |(_, rest)| rest);
            notes.insert(
                id.to_string(),
                Note {
                    text,
                    new: format!("{target}/{inside}"),
                    kind,
                },
            );
        }
    }
    let mut by_new: HashMap<&str, &str> = HashMap::new();
    for (id, note) in &notes {
        if let Some(other) = by_new.insert(&note.new, id) {
            bail!(
                "{folder}/{other}.md and {folder}/{id}.md would both become {}.md in the vault; rename one of them and run stone init again",
                note.new
            );
        }
    }
    for entry in top_level(&src)? {
        let known = FOLDERS.iter().any(|(old, _, _)| *old == entry);
        if entry == "index.md" {
            not_converted.push(format!(
                "{folder}/index.md: the list of the old store; the vault has its own index.md"
            ));
        } else if !known && ![".git", ".gitignore", "config.yml"].contains(&entry.as_str()) {
            not_converted.push(format!(
                "{folder}/{entry}: not one of the note folders of the old store"
            ));
        }
    }

    let mut store = Store {
        folder,
        idmap: notes.iter().map(|(id, n)| (id.clone(), n.new.clone())).collect(),
        stems: HashMap::new(),
        counts: BTreeMap::new(),
        unresolved: IndexMap::new(),
        dropped: Vec::new(),
    };
    for id in notes.keys() {
        let stem = id.rsplit('/').next().unwrap_or(id);
        store.stems.entry(stem.to_string()).or_default().push(id.clone());
    }
    if crlf > 0 {
        store.count("notes with CRLF line ends, written with LF", crlf);
    }

    // Pass 2: the text of every note.
    let mut files = Vec::new();
    for note in notes.values() {
        store.count(format!("in:{}", note.kind), 1);
        let (front, body) = split(&note.text);
        let head = match front {
            Some(lines) => format!("---\n{}\n---", front_matter(&mut store, note, &lines).join("\n")),
            None => {
                store.count("notes without front matter", 1);
                String::new()
            }
        };
        let body = store.rewrite_body(body, note.kind);
        let target = FOLDERS.iter().find(|(_, kind, _)| *kind == note.kind).and_then(|f| f.2);
        let area = target.unwrap_or_else(|| note.new.rsplit_once('/').map_or("", |(dir, _)| dir));
        store.count(format!("out:{} -> {area}", note.kind), 1);
        files.push((format!("{}.md", note.new), format!("{head}{body}")));
    }
    let paths: Vec<&str> = notes.values().map(|n| n.new.as_str()).collect();
    files.extend(vault::pages(product, &paths, true)?);

    let Store {
        idmap,
        counts,
        mut unresolved,
        dropped,
        ..
    } = store;
    unresolved.sort_by(|_, a, _, b| b.cmp(a));
    Ok(Conversion {
        files,
        report: Report {
            notes: notes.len(),
            counts,
            unresolved,
            dropped_code_examples: dropped,
            not_converted,
            idmap,
        },
    })
}

/// The front matter of a note for the vault: fields that are not links stay as they are, links are
/// written as "[[path]]" lists where the key first stood, links to code go.
fn front_matter(store: &mut Store, note: &Note, lines: &[&str]) -> Vec<String> {
    enum Out<'a> {
        Raw(Vec<&'a str>),
        Rel(String),
    }
    let kind = note.kind;
    let mut out: Vec<Out> = Vec::new();
    let mut rel: IndexMap<String, Vec<String>> = IndexMap::new();
    let mut bad: IndexMap<String, Vec<String>> = IndexMap::new();
    let mut add = |store: &mut Store, out: &mut Vec<Out>, key: &str, targets: Vec<String>| {
        if !rel.contains_key(key) {
            rel.insert(key.to_string(), Vec::new());
            out.push(Out::Rel(key.to_string()));
        }
        for target in targets {
            let list = &mut rel[key];
            if target != note.new && !list.contains(&target) {
                list.push(target);
                store.count(format!("rel:{key}"), 1);
            }
        }
    };
    for (key, block) in fields(lines) {
        let k = key.unwrap_or("");
        if REL.contains(&k) || k == RENAME.0 {
            let renamed = k == RENAME.0;
            let key = if renamed { RENAME.1 } else { k };
            if renamed {
                store.count(format!("key renamed {k} -> {key}"), 1);
            }
            let vals = values(&block);
            if vals.is_empty() {
                if !renamed {
                    out.push(Out::Raw(block));
                }
                continue;
            }
            let mut good = Vec::new();
            for v in vals {
                if is_code(&v) {
                    store.drop_code(kind, &v);
                    continue;
                }
                match store.resolve(&v).map(str::to_string) {
                    Some(new) => good.push(new),
                    None => {
                        *store.unresolved.entry(format!("{key}: {v}")).or_insert(0) += 1;
                        store.count("unresolved front matter links", 1);
                        bad.entry(key.to_string()).or_default().push(v);
                    }
                }
            }
            add(store, &mut out, key, good);
        } else if CODE_KEYS.contains(&k) {
            let mut good = Vec::new();
            for v in values(&block) {
                let note_path = v.starts_with(&format!("{}/", store.folder)) && v.ends_with(".md");
                match note_path.then(|| store.resolve(&v).map(str::to_string)).flatten() {
                    Some(new) => {
                        good.push(new);
                        store.count(format!("{k} naming a store note, kept as links:{kind}"), 1);
                    }
                    None => store.drop_code(kind, &v),
                }
            }
            store.count(format!("field dropped: {k}"), 1);
            if !good.is_empty() {
                add(store, &mut out, "links", good);
            }
        } else if (k == "code" || k == "entry") && kind != KEEPS_CODE {
            store.count(format!("code links dropped:{kind}"), values(&block).len() as i64);
            store.count(format!("field dropped: {k}"), 1);
        } else if k != "origin" {
            out.push(Out::Raw(block));
        }
    }
    let mut lines: Vec<String> = Vec::new();
    for item in out {
        match item {
            Out::Raw(block) => lines.extend(block.iter().map(|l| l.to_string())),
            Out::Rel(key) => {
                let targets = &rel[&key];
                if !targets.is_empty() {
                    lines.push(format!("{key}:"));
                    lines.extend(targets.iter().map(|t| format!("  - \"[[{t}]]\"")));
                }
            }
        }
    }
    for (key, values) in bad {
        let quoted: Vec<String> = values.iter().map(|v| format!("'{}'", v.replace('\'', ""))).collect();
        lines.push(format!("{key}_unresolved: [{}]", quoted.join(", ")));
    }
    lines.push("origin: stone".into());
    lines
}

/// Every file under base/rel, as a path from base with forward slashes. A missing folder holds nothing.
fn walk(base: &str, rel: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    let dir = format!("{base}/{rel}");
    if !std::path::Path::new(&dir).is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = format!("{rel}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            walk(base, &path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn top_level(dir: &str) -> Result<Vec<String>> {
    let entries = std::fs::read_dir(dir).with_context(|| format!("cannot read {dir}"))?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names)
}
