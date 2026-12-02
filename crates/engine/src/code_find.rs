//! `stone code find`: every textual occurrence of a name or of words, labelled and grouped.
//!
//! A text scan over the files of the code roots finds the lines (whole words, names split into
//! parts: `fleet snapshot` finds `FleetSnapshot`, `fleetSnapshot` and `fleet_snapshot`). The index
//! labels each line: a declaration from `symbols`, a call or another reference from `refs`, a
//! string or a comment from the grammar at the match, a test from the enclosing test method, a doc
//! for prose files. The match is by text, so a `call` is a call of something with this name, not
//! proven to be this symbol.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use carvestone_graph::{Lang, LiteralKind, LiteralSpan, lang_of, literal_spans};
use rayon::prelude::*;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::code::{CodeQuery, effective_limit, escape_glob, escape_like};
use crate::code_index::{list_files, still_building_note};
use crate::code_near::{self, Near};
use crate::code_rank::is_test_path;
use crate::code_topic::{TopicGroup, TopicPlace};
use crate::repo::{EngineError, Repo};
use crate::tiers;

/// Symbol rows read for the definitions before the limit.
const DEFINITION_ROWS: i64 = 5000;
/// Files larger than this are not text a person wrote.
const MAX_FILE_BYTES: u64 = 2_000_000;
/// Doc lines listed without `--docs`; more than this collapses to a count of doc files.
pub(crate) const DOC_LINES_SHOWN: usize = 5;
/// Call edges read per definition for the call sites the text scan cannot see.
const GRAPH_CALL_ROWS: i64 = 200;
/// Characters of a snippet kept.
/// A definition this long or shorter comes with its source, so the answer needs no read.
const BODY_LINES: u32 = 120;
/// How many definitions of one answer come with their source.
const BODIES: usize = 4;
const SNIPPET_CHARS: usize = 160;

/// What `call` means, printed with the calls.
pub(crate) const CALL_CAVEAT: &str = "call means a call of something with this name, not proven to be this symbol";

/// The labels, in print order.
pub(crate) const LABELS: [&str; 7] = ["definition", "call", "reference", "test", "string", "comment", "doc"];

/// One labelled line of the answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Occurrence {
    /// definition, call, reference, test, string, comment or doc.
    pub label: String,
    pub path: String,
    /// The line of the match; the declaration's lines for a definition.
    pub lines: [u32; 2],
    /// The symbol kind of a definition.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub kind: Option<String>,
    /// The symbol the line sits in, short: `StatsEndpoints.GetFleetSnapshot`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub symbol: Option<String>,
    /// The signature of a definition, else the trimmed line.
    pub text: String,
    /// The source of a short definition, each line led by its number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub body: Option<String>,
    /// What a defined function or method calls, the callees named like the query first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<TopicPlace>>", optional))]
    pub calls: Vec<TopicPlace>,
}

impl Occurrence {
    /// The line as printed when it is counted as left out.
    pub fn line(&self) -> String {
        format!("{} {}:{}  {}", self.label, self.path, self.lines[0], self.text)
    }

    pub fn cost(&self) -> usize {
        tiers::tokens(&self.line())
    }
}

/// How many lines each label has, before any limit. A label with none is left out of the JSON.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FindCounts {
    #[serde(skip_serializing_if = "is_zero")]
    pub definitions: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub calls: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub references: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub tests: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub strings: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub comments: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub docs: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl FindCounts {
    fn add(&mut self, label: &str) {
        match label {
            "definition" => self.definitions += 1,
            "call" => self.calls += 1,
            "reference" => self.references += 1,
            "test" => self.tests += 1,
            "string" => self.strings += 1,
            "comment" => self.comments += 1,
            _ => self.docs += 1,
        }
    }

    /// `(singular, plural, count)` per label, in print order.
    pub fn rows(&self) -> [(&'static str, &'static str, u32); 7] {
        [
            ("definition", "definitions", self.definitions),
            ("call", "calls", self.calls),
            ("reference", "references", self.references),
            ("test", "tests", self.tests),
            ("string", "strings", self.strings),
            ("comment", "comments", self.comments),
            ("doc", "docs", self.docs),
        ]
    }
}

/// A function that reaches a definition through other functions, from the graph's call links.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Caller {
    /// The calling symbol, short: `StatsEndpoints.GetFleetSnapshot`.
    pub symbol: String,
    pub path: String,
    /// The line the calling symbol starts on.
    pub line: u32,
    /// Calls between it and the definition; 2 is a caller of a caller.
    pub steps: u32,
    /// Every link of its shortest route is proven; none is inferred from a name.
    pub exact: bool,
}

/// A doc file the answer folded into a count; `--docs` lists its lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DocFile {
    pub path: String,
    pub lines: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FindResult {
    pub query: String,
    pub counts: FindCounts,
    /// Definitions first, then calls, references, tests, strings, comments and docs; each label
    /// is in path and line order.
    pub hits: Vec<Occurrence>,
    /// The limit or the budget cut hits off.
    pub truncated: bool,
    /// How many hits the limit or the budget left out.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub omitted: usize,
    /// The size of what the limit or the budget left out, as one line per dropped row.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub left_out: Option<tiers::LeftOut>,
    /// Set when the doc lines were folded: the doc files that hold them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<DocFile>>", optional))]
    pub collapsed_docs: Vec<DocFile>,
    /// With `callers`: what calls the callers, nearest first, then by path and line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Caller>>", optional))]
    pub callers: Vec<Caller>,
    /// Callers the limit left out.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub callers_omitted: usize,
    /// How many functions reach a definition through other functions: those 2 calls away, then
    /// those 3 away. Empty when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
    pub caller_steps: Vec<u32>,
    /// Set when no definition matched: the names closest to the words, best first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Near>>", optional))]
    pub near: Vec<Near>,
    /// Set when no definition matched: those names with the code around them, so the answer
    /// needs no second call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<TopicGroup>>", optional))]
    pub topic: Vec<TopicGroup>,
    /// What a `call` is, set when calls are listed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub caveat: Option<String>,
    /// "code index is still building ..." while the fill is unfinished.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub note: Option<String>,
}

fn is_zero_usize(n: &usize) -> bool {
    *n == 0
}

// ---------------------------------------------------------------- words

/// Each file's path and bytes.
pub(crate) type KeptTexts = std::sync::Arc<Vec<(String, Vec<u8>)>>;

/// One piece of an identifier: `Fleet`, `Snapshot` in `FleetSnapshot`.
pub(crate) struct Part {
    pub(crate) text: String,
    start: usize,
    end: usize,
    token: usize,
}

/// What is searched: the parts of the name or words, lowercase.
pub(crate) struct Words {
    parts: Vec<String>,
    /// One identifier: a match must be the whole identifier. Words match inside longer names.
    whole: bool,
}

impl Words {
    /// `None` when the text has no letters or digits.
    pub(crate) fn new(text: &str) -> Option<Words> {
        let parts: Vec<String> = line_parts(text).into_iter().map(|part| part.text).collect();
        if parts.is_empty() {
            return None;
        }
        let tokens = line_parts(text).last().map_or(0, |part| part.token + 1);
        Some(Words {
            parts,
            whole: tokens == 1,
        })
    }

    /// The longest part, for a cheap check that a text can hold a match at all.
    fn longest(&self) -> &str {
        self.parts
            .iter()
            .max_by_key(|part| part.len())
            .map_or("", String::as_str)
    }

    /// Byte offsets where a match starts in `text`.
    pub(crate) fn find_in(&self, text: &str) -> Vec<usize> {
        let parts = line_parts(text);
        let n = self.parts.len();
        let mut found = Vec::new();
        if parts.len() < n {
            return found;
        }
        for i in 0..=parts.len() - n {
            let window = &parts[i..i + n];
            if window.iter().zip(&self.parts).any(|(part, want)| part.text != *want) {
                continue;
            }
            if self.whole {
                let token = window[0].token;
                let one = window.iter().all(|part| part.token == token);
                let first = i == 0 || parts[i - 1].token != token;
                let last = i + n == parts.len() || parts[i + n].token != token;
                if !one || !first || !last {
                    continue;
                }
            } else if window.windows(2).any(|pair| {
                pair[0].token != pair[1].token && !text[pair[0].end..pair[1].start].chars().all(is_word_gap)
            }) {
                continue;
            }
            found.push(window[0].start);
        }
        found
    }

    fn matches(&self, text: &str) -> bool {
        !self.find_in(text).is_empty()
    }

    /// True when the whole of `text` is these words and nothing else: the name itself.
    fn equals(&self, text: &str) -> bool {
        let parts = line_parts(text);
        parts.len() == self.parts.len() && parts.iter().zip(&self.parts).all(|(part, want)| part.text == *want)
    }
}

/// The characters that may sit between two words of a phrase: `fleet snapshot`, `fleet-snapshot`.
fn is_word_gap(c: char) -> bool {
    c == ' ' || c == '\t' || c == '-'
}

fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The parts of every identifier in `text`, lowercase: split at `_`, at a lower-to-upper change
/// (`fleetSnapshot`), before the last capital of an acronym (`XMLHttp`) and between letters and digits.
pub(crate) fn line_parts(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut token = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        if !is_token_char(chars[i].1) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && is_token_char(chars[j].1) {
            j += 1;
        }
        // chars[i..j] is one token.
        let mut start = i;
        for k in i..=j {
            let cut = if k == j {
                true
            } else if k == start {
                false
            } else {
                let (prev, cur) = (chars[k - 1].1, chars[k].1);
                let next = chars.get(k + 1).filter(|_| k + 1 < j).map(|c| c.1);
                cur == '_'
                    || prev == '_'
                    || (prev.is_lowercase() && cur.is_uppercase())
                    || (prev.is_alphabetic() && cur.is_ascii_digit())
                    || (prev.is_ascii_digit() && cur.is_alphabetic())
                    || (prev.is_uppercase() && cur.is_uppercase() && next.is_some_and(char::is_lowercase))
            };
            if cut {
                if k > start {
                    let begin = chars[start].0;
                    let end = chars.get(k).map_or(text.len(), |c| c.0);
                    let piece = &text[begin..end];
                    if piece != "_" && !piece.chars().all(|c| c == '_') {
                        parts.push(Part {
                            text: piece.to_lowercase(),
                            start: begin,
                            end,
                            token,
                        });
                    }
                }
                start = k;
            }
        }
        token += 1;
        i = j;
    }
    parts
}

/// The last segment of a qualified name (`refresh::refresh`, `Stats.Service`), when the whole
/// text is identifiers joined by `::` or `.`.
fn qualified(text: &str) -> Option<&str> {
    if !(text.contains("::") || text.contains('.')) {
        return None;
    }
    let plain = text
        .split("::")
        .flat_map(|segment| segment.split('.'))
        .all(|piece| !piece.is_empty() && piece.chars().all(is_token_char));
    plain.then(|| text.rsplit(['.', ':']).next().unwrap_or(text))
}

// ---------------------------------------------------------------- scanning

struct RawMatch {
    line: u32,
    /// Set when every match on the line sits in a string or a comment.
    literal: Option<LiteralKind>,
    text: String,
}

struct RawFile {
    path: String,
    lang: Option<Lang>,
    doc: bool,
    matches: Vec<RawMatch>,
}

const SKIPPED_DIRS: &[&str] = &[
    "node_modules",
    "vendor",
    "target",
    "bin",
    "obj",
    "dist",
    "build",
    "out",
    "generated",
    ".git",
    ".stone",
    ".next",
    ".nuxt",
    ".dart_tool",
    "__pycache__",
    "venv",
    ".venv",
    "pods",
    "coverage",
    ".gradle",
    ".idea",
    ".vs",
    "third_party",
];

const SKIPPED_SUFFIXES: &[&str] = &[
    ".min.js",
    ".min.css",
    ".map",
    ".lock",
    "package-lock.json",
    ".designer.cs",
    ".g.cs",
    ".g.dart",
    ".freezed.dart",
    ".generated.cs",
    "modelsnapshot.cs",
    ".svg",
    ".snap",
];

const DOC_EXTENSIONS: &[&str] = &["md", "mdx", "markdown", "rst", "txt", "adoc", "org"];

/// Markers in the first lines of a file a tool wrote.
const GENERATED_MARKERS: &[&str] = &[
    "<auto-generated",
    "@generated",
    "this file was generated",
    "do not edit",
];

/// A generated or vendored path: not the author's text.
fn skipped_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let mut segments: Vec<&str> = lower.split('/').collect();
    let file = segments.pop().unwrap_or("");
    segments.iter().any(|dir| SKIPPED_DIRS.contains(dir))
        || SKIPPED_SUFFIXES.iter().any(|suffix| file.ends_with(suffix))
}

/// Whether `text` holds the lower-case ASCII `word`, letter case ignored.
pub(crate) fn holds_ignoring_case(text: &[u8], word: &[u8]) -> bool {
    let Some((first, rest)) = word.split_first() else {
        return true;
    };
    if text.len() < word.len() {
        return false;
    }
    let upper = first.to_ascii_uppercase();
    let last = text.len() - word.len();
    text[..=last]
        .iter()
        .enumerate()
        .any(|(i, byte)| (byte == first || *byte == upper) && text[i + 1..i + word.len()].eq_ignore_ascii_case(rest))
}

fn snippet(line: &str) -> String {
    let line = line.trim();
    match line.char_indices().nth(SNIPPET_CHARS) {
        Some((cut, _)) => format!("{}...", &line[..cut]),
        None => line.to_string(),
    }
}

/// The matching lines of one file, or `None` for a file that is skipped, binary or has none.
fn scan_file(root: &Path, path: &str, words: &Words) -> Option<RawFile> {
    scan_text(path, &read_text(root, path)?, words)
}

/// The bytes of a file `find` searches: not in a skipped folder, not too large, not binary.
pub(crate) fn read_text(root: &Path, path: &str) -> Option<Vec<u8>> {
    if skipped_path(path) {
        return None;
    }
    let abs = root.join(path);
    if std::fs::metadata(&abs).ok()?.len() > MAX_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(&abs).ok()?;
    if bytes.iter().take(4096).any(|b| *b == 0) {
        return None;
    }
    Some(bytes)
}

/// The matching lines of one file, given its bytes.
fn scan_text(path: &str, bytes: &[u8], words: &Words) -> Option<RawFile> {
    // Checked on the bytes: most files hold no match, and those need no copy and no decoding.
    let longest = words.longest();
    if longest.is_ascii() && !holds_ignoring_case(bytes, longest.as_bytes()) {
        return None;
    }
    let src = String::from_utf8_lossy(bytes);
    let head: String = src.chars().take(600).collect::<String>().to_ascii_lowercase();
    if GENERATED_MARKERS.iter().any(|marker| head.contains(marker)) {
        return None;
    }
    let lang = lang_of(path);
    let extension = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let config = matches!(lang, Some(Lang::Json | Lang::Yaml));
    let doc = DOC_EXTENSIONS.contains(&extension.as_str())
        || (config && {
            let sniff = src.chars().take(4096).collect::<String>().to_ascii_lowercase();
            sniff.contains("openapi") || sniff.contains("swagger")
        });

    let mut found: Vec<(u32, usize, Vec<usize>, String)> = Vec::new();
    let mut offset = 0;
    for (index, raw) in src.split_inclusive('\n').enumerate() {
        let line = raw.trim_end_matches(['\n', '\r']);
        let starts = words.find_in(line);
        if !starts.is_empty() {
            found.push((
                index as u32 + 1,
                offset,
                starts.iter().map(|s| offset + s).collect(),
                snippet(line),
            ));
        }
        offset += raw.len();
    }
    if found.is_empty() {
        return None;
    }
    // Only a source file with a grammar says what a match sits in; its parse costs nothing for
    // the files that did not match.
    let spans: Vec<LiteralSpan> = match lang {
        Some(lang) if !doc => literal_spans(lang, path, &src),
        _ => Vec::new(),
    };
    let literal_at = |at: usize| -> Option<LiteralKind> {
        let i = spans.partition_point(|span| span.end <= at);
        spans.get(i).filter(|span| span.start <= at).map(|span| span.kind)
    };
    let matches = found
        .into_iter()
        .map(|(line, _, starts, text)| {
            let kinds: Vec<Option<LiteralKind>> = starts.iter().map(|at| literal_at(*at)).collect();
            let literal = if kinds.iter().all(Option::is_some) {
                kinds[0]
            } else {
                None
            };
            RawMatch { line, literal, text }
        })
        .collect();
    Some(RawFile {
        path: path.to_string(),
        lang,
        doc,
        matches,
    })
}

// ---------------------------------------------------------------- the index

struct Sym {
    qname: String,
    kind: String,
    line_start: u32,
    line_end: u32,
    is_test: bool,
}

struct Definition {
    id: i64,
    file_id: i64,
    occurrence: Occurrence,
    rank: u8,
    name_len: usize,
}

/// Symbols whose name is the searched name, or contains the searched words; a qualified name
/// asks for the symbols whose qualified name ends in it.
fn definitions(
    conn: &Connection,
    text: &str,
    qualified_name: bool,
    words: &Words,
    kind: Option<&str>,
) -> Result<Vec<Definition>, EngineError> {
    let like = format!("%{}%", escape_like(words.longest()));
    let colons = format!("*::{}", escape_glob(text));
    let dot = format!("*.{}", escape_glob(text));
    let hash = format!("*#{}", escape_glob(text));
    let mut stmt = conn.prepare(
        "SELECT s.id, s.file_id, s.qname, s.name, s.kind, s.signature, s.line_start, s.line_end, s.is_test, f.path \
         FROM symbols s JOIN files f ON f.id = s.file_id \
         WHERE (s.name LIKE ?1 ESCAPE '\\' OR s.qname = ?2 OR s.qname GLOB ?3 OR s.qname GLOB ?4 OR s.qname GLOB ?7) \
           AND (?5 IS NULL OR s.kind = ?5) AND (?5 = 'file' OR s.kind != 'file') \
         LIMIT ?6",
    )?;
    let rows = stmt.query_map(params![like, text, colons, dot, kind, DEFINITION_ROWS, hash], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, u32>(6)?,
            row.get::<_, u32>(7)?,
            row.get::<_, bool>(8)?,
            row.get::<_, String>(9)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, file_id, qname, name, symbol_kind, signature, line_start, line_end, is_test, path) = row?;
        // A test method is listed with the tests.
        if is_test {
            continue;
        }
        let tail = qname == text
            || qname.ends_with(&format!("::{text}"))
            || qname.ends_with(&format!(".{text}"))
            || qname.ends_with(&format!("#{text}"));
        if qualified_name {
            if !tail {
                continue;
            }
        } else if !words.matches(&name) {
            continue;
        }
        let rank = if qname == text {
            0
        } else if words.equals(&name) {
            1
        } else if symbol_kind == "type" {
            2
        } else {
            3
        };
        out.push(Definition {
            id,
            file_id,
            rank,
            name_len: name.len(),
            occurrence: Occurrence {
                label: "definition".to_string(),
                path,
                lines: [line_start, line_end],
                kind: Some(symbol_kind),
                symbol: None,
                text: snippet(signature.lines().next().unwrap_or("")),
                body: None,
                calls: Vec::new(),
            },
        });
    }
    out.sort_by(|a, b| {
        (a.rank, a.name_len, &a.occurrence.path, a.occurrence.lines[0]).cmp(&(
            b.rank,
            b.name_len,
            &b.occurrence.path,
            b.occurrence.lines[0],
        ))
    });
    Ok(out)
}

/// `StatsEndpoints.GetFleetSnapshot` from a long qualified name: its last two segments.
pub(crate) fn short_qname(qname: &str) -> String {
    let qname = qname.rsplit('#').next().unwrap_or(qname);
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let bytes = qname.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b':' && bytes.get(i + 1) == Some(&b':') {
            cuts.push((i, 2));
            i += 2;
        } else {
            if bytes[i] == b'.' {
                cuts.push((i, 1));
            }
            i += 1;
        }
    }
    if cuts.len() < 2 {
        return qname.to_string();
    }
    let (cut, width) = cuts[cuts.len() - 2];
    qname[cut + width..].to_string()
}

fn file_symbols(conn: &Connection, file_id: i64) -> Result<Vec<Sym>, EngineError> {
    let mut stmt = conn.prepare(
        "SELECT 0, qname, kind, line_start, line_end, is_test FROM symbols \
         WHERE file_id = ?1 AND kind NOT IN ('file', 'project') ORDER BY line_start, line_end DESC",
    )?;
    let rows = stmt.query_map([file_id], |row| {
        Ok(Sym {
            qname: row.get(1)?,
            kind: row.get(2)?,
            line_start: row.get(3)?,
            line_end: row.get(4)?,
            is_test: row.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// `(name, kind, line)` of the reference sites of a file.
fn file_refs(conn: &Connection, file_id: i64) -> Result<Vec<(String, String, u32)>, EngineError> {
    let mut stmt = conn.prepare("SELECT name, kind, line FROM refs WHERE file_id = ?1")?;
    let rows = stmt.query_map([file_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn file_id_of(conn: &Connection, path: &str) -> Result<Option<i64>, EngineError> {
    let mut stmt = conn.prepare("SELECT id FROM files WHERE path = ?1")?;
    let mut rows = stmt.query([path])?;
    Ok(rows.next()?.map(|row| row.get(0)).transpose()?)
}

/// The labelled lines of one scanned file. `claimed` collects the definitions whose declaration
/// line was met, which is not an occurrence of its own.
fn label_file(
    conn: &Connection,
    file: &RawFile,
    words: &Words,
    defs: &[Definition],
    claimed: &mut HashSet<i64>,
) -> Result<Vec<Occurrence>, EngineError> {
    let file_id = file_id_of(conn, &file.path)?;
    let (symbols, refs) = match file_id {
        Some(id) if file.lang.is_some() => (file_symbols(conn, id)?, file_refs(conn, id)?),
        _ => (Vec::new(), Vec::new()),
    };
    let own_defs: Vec<&Definition> = defs.iter().filter(|d| Some(d.file_id) == file_id).collect();
    let mut out = Vec::new();
    for m in &file.matches {
        let line = m.line;
        let inside: Vec<&Sym> = symbols
            .iter()
            .filter(|s| s.line_start <= line && line <= s.line_end)
            .collect();
        let named = inside
            .iter()
            .filter(|s| s.kind != "module")
            .min_by_key(|s| s.line_end - s.line_start);
        let in_test = inside.iter().any(|s| s.is_test);
        let mut ref_kinds = refs
            .iter()
            .filter(|(name, _, at)| *at == line && words.matches(name))
            .map(|(_, kind, _)| kind.as_str())
            .peekable();
        let has_refs = ref_kinds.peek().is_some();
        let label = if file.doc {
            "doc"
        } else if file.lang.is_none() {
            "string"
        } else if in_test {
            "test"
        } else if let Some(kind) = m.literal {
            match kind {
                LiteralKind::Comment => "comment",
                LiteralKind::String => "string",
            }
        } else if matches!(file.lang, Some(Lang::Json | Lang::Yaml)) {
            "string"
        } else if has_refs {
            if ref_kinds.any(|kind| kind == "calls") {
                "call"
            } else {
                "reference"
            }
        } else {
            // The first plain match inside a declaration is its name: listed as the definition.
            let owner = own_defs
                .iter()
                .filter(|d| !claimed.contains(&d.id) && d.occurrence.lines[0] <= line && line <= d.occurrence.lines[1])
                .min_by_key(|d| d.occurrence.lines[1] - d.occurrence.lines[0]);
            if let Some(owner) = owner {
                claimed.insert(owner.id);
                continue;
            }
            "reference"
        };
        out.push(Occurrence {
            label: label.to_string(),
            path: file.path.clone(),
            lines: [line, line],
            kind: None,
            symbol: (label != "doc").then(|| named.map(|s| short_qname(&s.qname))).flatten(),
            text: m.text.clone(),
            body: None,
            calls: Vec::new(),
        });
    }
    Ok(out)
}

/// Call sites the text scan cannot see: a line that calls a definition without writing its name
/// (`Send(new Cmd())` calls the `Handle` of the handler of `Cmd`). They come from the graph's
/// `calls` edges into the definition, and from the `calls` edges into the base member it
/// implements (a `dispatch` edge links the two). A line the scan already has is not listed twice;
/// each is labelled `call` and names the symbol it sits in.
fn graph_calls(
    root: &Path,
    conn: &Connection,
    defs: &[Definition],
    seen: &HashSet<(String, u32)>,
) -> Result<Vec<Occurrence>, EngineError> {
    let targets: Vec<&Definition> = defs
        .iter()
        .filter(|def| matches!(def.occurrence.kind.as_deref(), Some("method" | "function")))
        .collect();
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    // `edge_ends` is a view over a union: one query per definition would rebuild it for each one
    // (minutes for a name with hundreds of definitions), so the edges of all of them are read in
    // two queries and split by definition afterwards.
    let id_list = |ids: &mut dyn Iterator<Item = i64>| ids.map(|id| id.to_string()).collect::<Vec<_>>().join(",");
    let def_ids = id_list(&mut targets.iter().map(|def| def.id));
    let mut bases: HashMap<i64, Vec<i64>> = HashMap::new();
    {
        let mut stmt = conn.prepare(&format!(
            "SELECT d.dst_id, d.src_id FROM edge_ends d WHERE d.kind = 'dispatch' AND d.dst_id IN ({def_ids})"
        ))?;
        let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
        for row in rows {
            let (def_id, base_id) = row?;
            bases.entry(def_id).or_default().push(base_id);
        }
    }
    let mut all_ids: HashSet<i64> = targets.iter().map(|def| def.id).collect();
    all_ids.extend(bases.values().flatten().copied());
    let all_ids = id_list(&mut all_ids.iter().copied());
    type CallRow = (String, u32, String, bool);
    let mut sites: HashMap<i64, Vec<CallRow>> = HashMap::new();
    {
        let mut stmt = conn.prepare(&format!(
            "SELECT e.dst_id, f.path, e.line, s.qname, s.is_test FROM edge_ends e              JOIN symbols s ON s.id = e.src_id JOIN files f ON f.id = e.file_id              WHERE e.kind = 'calls' AND e.dst_id IN ({all_ids})"
        ))?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                (
                    row.get::<_, String>(1)?,
                    row.get::<_, u32>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, bool>(4)?,
                ),
            ))
        })?;
        for row in rows {
            let (dst, site) = row?;
            sites.entry(dst).or_default().push(site);
        }
    }
    let mut lines: BTreeMap<String, Option<Vec<String>>> = BTreeMap::new();
    let mut found: BTreeMap<(String, u32), Occurrence> = BTreeMap::new();
    for def in targets {
        let mut rows: Vec<&CallRow> = std::iter::once(&def.id)
            .chain(bases.get(&def.id).into_iter().flatten())
            .flat_map(|id| sites.get(id).into_iter().flatten())
            .collect();
        rows.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
        rows.truncate(GRAPH_CALL_ROWS as usize);
        for row in rows {
            let (path, line, qname, s_test) = row.clone();

            let key = (path.clone(), line);
            if seen.contains(&key) || found.contains_key(&key) || skipped_path(&path) {
                continue;
            }
            let text = lines
                .entry(path.clone())
                .or_insert_with(|| {
                    std::fs::read_to_string(root.join(&path))
                        .ok()
                        .map(|text| text.lines().map(str::to_string).collect())
                })
                .as_ref()
                .and_then(|file| file.get(line.saturating_sub(1) as usize))
                .map(|text| snippet(text))
                .unwrap_or_default();
            found.insert(
                key,
                Occurrence {
                    label: if s_test || is_test_path(&path) { "test" } else { "call" }.to_string(),
                    path,
                    lines: [line, line],
                    kind: None,
                    symbol: Some(short_qname(&qname)),
                    text,
                    body: None,
                    calls: Vec::new(),
                },
            );
        }
    }
    Ok(found.into_values().collect())
}

/// How many calls away from a definition the callers are followed.
const CALLER_STEPS: usize = 3;
/// A step that reaches more symbols than this ends the walk: the count would cost more than it tells.
const MAX_FRONTIER: usize = 2000;

/// What calls the callers of the definitions: every function 2 to `CALLER_STEPS` calls away, over
/// the graph's `calls` links read backwards, nearest first, then by path and line. A call of a
/// base member counts as a call of the member that implements it (`dispatch`).
fn indirect_callers(conn: &Connection, defs: &[Definition], exact_only: bool) -> Result<Vec<Caller>, EngineError> {
    let targets: Vec<i64> = defs
        .iter()
        .filter(|def| matches!(def.occurrence.kind.as_deref(), Some("method" | "function")))
        .map(|def| def.id)
        .collect();
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    let id_list = |ids: &mut dyn Iterator<Item = i64>| ids.map(|id| id.to_string()).collect::<Vec<_>>().join(",");
    let mut seen: HashSet<i64> = targets.iter().copied().collect();
    let mut frontier: Vec<(i64, bool)> = targets.iter().map(|id| (*id, true)).collect();
    let mut found: Vec<(i64, u32, bool)> = Vec::new();
    for step in 1..=CALLER_STEPS {
        // Two reads a step, each narrowed to the step's symbols: the view answers those from its
        // indexes, where reading it whole takes seconds on a large product.
        // `ends`: a symbol whose callers count for a frontier symbol, with whether the route so
        // far is exact. A base member stands for the member that implements it.
        let mut ends: HashMap<i64, bool> = frontier.iter().copied().collect();
        {
            let ids = id_list(&mut frontier.iter().map(|(id, _)| *id));
            let mut stmt = conn.prepare(&format!(
                "SELECT dst_id, src_id FROM edge_ends WHERE kind = 'dispatch' AND dst_id IN ({ids})"
            ))?;
            let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
            for row in rows {
                let (member, base) = row?;
                let through = ends.get(&member).copied().unwrap_or(false);
                ends.entry(base).and_modify(|e| *e |= through).or_insert(through);
            }
        }
        // A caller is exact when any all-exact route reaches it at this step.
        let mut next: BTreeMap<i64, bool> = BTreeMap::new();
        {
            let ids = id_list(&mut ends.keys().copied());
            let mut stmt = conn.prepare(&format!(
                "SELECT src_id, dst_id, exact FROM edge_ends WHERE kind = 'calls' AND dst_id IN ({ids})"
            ))?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)? != 0))
            })?;
            for row in rows {
                let (src, dst, exact) = row?;
                if seen.contains(&src) || (exact_only && !exact) {
                    continue;
                }
                let exact = exact && ends.get(&dst).copied().unwrap_or(false);
                next.entry(src).and_modify(|e| *e |= exact).or_insert(exact);
            }
        }
        if next.is_empty() || next.len() > MAX_FRONTIER {
            break;
        }
        frontier = next.iter().map(|(id, exact)| (*id, *exact)).collect();
        for (id, exact) in next {
            seen.insert(id);
            // The direct callers are the `call` lines already.
            if step >= 2 {
                found.push((id, step as u32, exact));
            }
        }
    }
    let mut callers = Vec::with_capacity(found.len());
    for (id, steps, exact) in found {
        let (qname, path, line): (String, String, u32) = conn
            .prepare_cached(
                "SELECT s.qname, f.path, s.line_start FROM symbols s JOIN files f ON f.id = s.file_id WHERE s.id = ?1",
            )?
            .query_row([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        if skipped_path(&path) {
            continue;
        }
        callers.push(Caller {
            symbol: short_qname(&qname),
            path,
            line,
            steps,
            exact,
        });
    }
    callers.sort_by(|a, b| (a.steps, &a.path, a.line).cmp(&(b.steps, &b.path, b.line)));
    Ok(callers)
}

// ---------------------------------------------------------------- the answer

/// The files a search reads, sorted. A server keeps the list between calls.
fn listed_paths(repo: &Repo) -> Result<std::sync::Arc<Vec<String>>, EngineError> {
    let list = || -> Result<Vec<String>, EngineError> {
        let mut paths = list_files(repo, true).paths;
        paths.sort();
        paths.dedup();
        Ok(paths)
    };
    match repo.freshness() {
        Some(gate) => gate.kept("files", list),
        None => Ok(std::sync::Arc::new(list()?)),
    }
}

/// The text of every listed file, which a server that watches the files keeps between calls;
/// `None` for a run that reads only the files it needs.
pub(crate) fn kept_texts(repo: &Repo) -> Result<Option<KeptTexts>, EngineError> {
    let Some(gate) = repo.freshness().filter(|gate| gate.is_watched()) else {
        return Ok(None);
    };
    let paths = listed_paths(repo)?;
    let root = repo.store.layout.root.clone();
    let texts = gate.kept("texts", || -> Result<Vec<(String, Vec<u8>)>, EngineError> {
        Ok(paths
            .par_iter()
            .filter_map(|path| Some((path.clone(), read_text(&root, path)?)))
            .collect())
    })?;
    Ok(Some(texts))
}

/// Lines `first..=last` of a file, each led by its number; `None` when the file cannot be read.
pub fn source_lines(root: &Path, path: &str, first: u32, last: u32) -> Option<String> {
    let bytes = read_text(root, path)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut out = String::new();
    for (i, line) in text.lines().enumerate() {
        let number = i as u32 + 1;
        if number < first {
            continue;
        }
        if number > last {
            break;
        }
        out.push_str(&format!("{number:>5}  {}\n", line.trim_end()));
    }
    (!out.is_empty()).then_some(out)
}

/// Every occurrence of the name or words in `q.target`, labelled.
pub(crate) fn find(
    repo: &Repo,
    conn: &Connection,
    q: &CodeQuery,
    kind: Option<&str>,
) -> Result<FindResult, EngineError> {
    crate::timing::stage("find: start");
    let text = q.target.trim();
    let tail = qualified(text);
    let words = Words::new(tail.unwrap_or(text))
        .ok_or_else(|| EngineError::Invalid("give a name or words to find".to_string()))?;
    let defs = definitions(conn, text, tail.is_some(), &words, kind)?;
    crate::timing::stage("find: definitions");

    let mut all: Vec<Occurrence> = defs.iter().map(|d| d.occurrence.clone()).collect();
    // A kind asks for symbols only.
    if kind.is_none() {
        let root = repo.store.layout.root.clone();
        let paths = listed_paths(repo)?;
        crate::timing::stage("find: list files");
        let scanned: Vec<RawFile> = match kept_texts(repo)? {
            Some(texts) => texts
                .par_iter()
                .filter_map(|(path, bytes)| scan_text(path, bytes, &words))
                .collect(),
            None => paths
                .par_iter()
                .filter_map(|path| scan_file(&root, path, &words))
                .collect(),
        };
        crate::timing::stage("find: scan files");
        let mut claimed = HashSet::new();
        for file in &scanned {
            all.extend(label_file(conn, file, &words, &defs, &mut claimed)?);
        }
        let seen: HashSet<(String, u32)> = all
            .iter()
            .filter(|occurrence| occurrence.label != "definition")
            .map(|occurrence| (occurrence.path.clone(), occurrence.lines[0]))
            .collect();
        crate::timing::stage("find: label lines");
        all.extend(graph_calls(&root, conn, &defs, &seen)?);
        crate::timing::stage("find: graph calls");
    }

    let mut counts = FindCounts::default();
    let mut by_label: BTreeMap<usize, Vec<Occurrence>> = BTreeMap::new();
    for occurrence in all {
        counts.add(&occurrence.label);
        let order = LABELS
            .iter()
            .position(|l| *l == occurrence.label)
            .unwrap_or(LABELS.len());
        by_label.entry(order).or_default().push(occurrence);
    }

    let limit = effective_limit(q.limit);
    let reached = if kind.is_none() {
        indirect_callers(conn, &defs, q.exact_only)?
    } else {
        Vec::new()
    };
    crate::timing::stage("find: callers of callers");
    let mut caller_steps: Vec<u32> = (2..=CALLER_STEPS as u32)
        .map(|step| reached.iter().filter(|caller| caller.steps == step).count() as u32)
        .collect();
    while caller_steps.last() == Some(&0) {
        caller_steps.pop();
    }
    // Listed on request, at most `limit` a step; otherwise the counts alone.
    let mut callers = Vec::new();
    let mut callers_omitted = 0;
    if q.callers {
        let (mut step, mut in_step) = (0, 0);
        for caller in reached {
            if caller.steps != step {
                step = caller.steps;
                in_step = 0;
            }
            in_step += 1;
            if in_step > limit {
                callers_omitted += 1;
            } else {
                callers.push(caller);
            }
        }
    }
    let mut collapsed_docs = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    let mut hits = Vec::new();
    for (order, mut list) in by_label {
        if LABELS[order] != "definition" {
            list.sort_by(|a, b| (&a.path, a.lines[0]).cmp(&(&b.path, b.lines[0])));
        }
        if LABELS[order] == "doc" && !q.docs && list.len() > DOC_LINES_SHOWN {
            let mut files: BTreeMap<String, u32> = BTreeMap::new();
            for occurrence in &list {
                *files.entry(occurrence.path.clone()).or_default() += 1;
            }
            collapsed_docs = files.into_iter().map(|(path, lines)| DocFile { path, lines }).collect();
            continue;
        }
        for (i, occurrence) in list.into_iter().enumerate() {
            if i < limit {
                hits.push(occurrence);
            } else {
                dropped.push(occurrence.line());
            }
        }
    }
    if let Some(budget) = q.budget {
        let mut spent = 0;
        let mut kept = Vec::new();
        let mut stopped = false;
        for occurrence in hits {
            let cost = occurrence.cost();
            stopped = stopped || (!kept.is_empty() && spent + cost > budget);
            if stopped {
                dropped.push(occurrence.line());
            } else {
                spent += cost;
                kept.push(occurrence);
            }
        }
        hits = kept;
    }
    let query_words = code_near::query_words(text);
    for def in defs.iter().take(BODIES) {
        let from: Vec<i64> = match def.occurrence.kind.as_deref() {
            Some("function" | "method") => vec![def.id],
            Some("type") => crate::code_topic::members(conn, def.id)?.into_keys().collect(),
            _ => continue,
        };
        let mut skip: HashSet<i64> = from.iter().copied().collect();
        skip.insert(def.id);
        let place = (&def.occurrence.path, def.occurrence.lines);
        if let Some(hit) = hits
            .iter_mut()
            .find(|hit| hit.label == "definition" && (&hit.path, hit.lines) == place)
        {
            hit.calls = crate::code_topic::callees(conn, &from, &skip, &query_words)?;
        }
    }
    let root = repo.store.layout.root.clone();
    let mut with_body = 0;
    for hit in hits.iter_mut().filter(|hit| q.body && hit.label == "definition") {
        if with_body == BODIES {
            break;
        }
        let span = hit.lines[1].saturating_sub(hit.lines[0]);
        if span == 0 || span >= BODY_LINES {
            continue;
        }
        hit.body = source_lines(&root, &hit.path, hit.lines[0], hit.lines[1]);
        with_body += usize::from(hit.body.is_some());
    }
    let caveat = hits.iter().any(|h| h.label == "call").then(|| CALL_CAVEAT.to_string());
    let near = if defs.is_empty() {
        code_near::near(repo, conn, text, kind)?
    } else {
        Vec::new()
    };
    let topic = if defs.is_empty() && kind.is_none() {
        crate::code_topic::picture(repo, conn, text, q.body)?
    } else {
        Vec::new()
    };
    crate::timing::stage("find: closest names");
    Ok(FindResult {
        query: text.to_string(),
        counts,
        hits,
        truncated: !dropped.is_empty(),
        omitted: dropped.len(),
        left_out: tiers::left_out("results", &dropped),
        collapsed_docs,
        callers,
        callers_omitted,
        caller_steps,
        near,
        topic,
        caveat,
        note: still_building_note(conn)?,
    })
}
