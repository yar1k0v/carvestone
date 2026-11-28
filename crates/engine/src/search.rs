//! Section search over the derived index: FTS5 candidates, BM25 weighted by
//! title, heading and body, an optional boost for items linked to `from`, and
//! a token budget on the printed hit lines.
//!
//! The query is read as plain English: stopwords are dropped and repeats kept
//! once. A short query (up to `LONG_QUERY` content words) must match every word,
//! falling back to any word when nothing does. A longer one matches any word,
//! and a section's BM25 grows with the share of the words it covers (item
//! title, heading and body). Every query then ranks docs, decisions and
//! architecture above plans and tasks (`PLAN_PRIOR` can lift plans and
//! milestones, at 1.0 it does not), and deprecated, archived, superseded or done
//! items lower. Identical sections (same item title and body) collapse to their
//! best-ranked hit. A long query shows a symbol only when its name holds at
//! least two content words other than `why` and `how`.

use std::collections::HashSet;

use carvestone_core::IdScheme;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::refresh::{BATCH_FILES, refresh_in};
use crate::repo::{EngineError, Repo};
use crate::tiers;

/// Candidates read from the index before boosting and the budget.
const CANDIDATES: i64 = 1000;
const SYMBOL_CANDIDATES: i64 = 50;
const FROM_BOOST: f64 = 1.5;
const COMPONENT_BOOST: f64 = 1.3;
const SNIPPET_CHARS: usize = 100;
/// A query with more content words than this matches any word instead of every word.
const LONG_QUERY: usize = 3;
/// A long-query section covering every content word ranks at `1 + COVERAGE_WEIGHT` times its BM25.
const COVERAGE_WEIGHT: f64 = 1.0;
/// Docs, decisions and architecture items.
const TOP_PRIOR: f64 = 1.5;
/// Plans and milestones.
const PLAN_PRIOR: f64 = 1.0;
/// Deprecated, archived and superseded items, and done tasks.
const STALE_FACTOR: f64 = 0.75;
/// Symbols a long query shows, and how many sections come before them.
const LONG_SYMBOLS: usize = 3;
/// A long-query symbol must name at least this many distinct content words.
const LONG_SYMBOL_WORDS: usize = 2;
const LONG_SYMBOL_SLOT: usize = 8;

/// Lowercase English function words dropped from a query before matching, so a
/// plain-English question searches by its content words. Sorted for `binary_search`.
/// `why` and `how` are deliberately not here: feature docs head sections `## Why`
/// and How, so those words find them.
const STOPWORDS: &[&str] = &[
    "a", "about", "all", "also", "am", "an", "and", "are", "as", "at", "be", "because", "been", "being", "but", "by",
    "can", "could", "did", "do", "does", "for", "from", "had", "has", "have", "he", "her", "here", "him", "his", "i",
    "if", "in", "into", "is", "it", "its", "just", "me", "my", "no", "not", "of", "on", "only", "or", "our", "s",
    "she", "should", "so", "t", "than", "that", "the", "their", "them", "then", "there", "these", "they", "this",
    "those", "to", "us", "was", "we", "were", "what", "when", "where", "which", "while", "who", "will", "with",
    "would", "you", "your",
];

#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    pub text: String,
    /// Sections of items linked to this one (either direction) rank ahead.
    pub from: Option<String>,
    /// Only items that list this component or live under it.
    pub component: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    pub milestone: Option<String>,
    pub limit: usize,
    /// Stops adding hits once their printed lines would cost more than this
    /// (chars / 4); at least one hit is always returned.
    pub budget: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Hit {
    pub id: String,
    pub anchor: Option<String>,
    pub path: String,
    pub lines: [u32; 2],
    pub kind: String,
    pub snippet: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub exactness: Option<String>,
}

impl Hit {
    /// `<id>[#anchor]  L<start>-<end>  <kind>  <snippet>`, the line CLI, MCP and HTTP print.
    pub fn line(&self) -> String {
        // Code hits carry exactness: `<qname|path>  <path>:L<a>-<b>  <kind>  <exact|inferred>  <detail>`.
        if let Some(exactness) = &self.exactness {
            let line = format!(
                "{}  {}:L{}-{}  {}  {exactness}  {}",
                self.id, self.path, self.lines[0], self.lines[1], self.kind, self.snippet
            );
            return line.trim_end().to_string();
        }
        let anchor = self.anchor.as_ref().map_or(String::new(), |a| format!("#{a}"));
        format!(
            "{}{anchor}  L{}-{}  {}  {}",
            self.id, self.lines[0], self.lines[1], self.kind, self.snippet
        )
    }

    /// Tokens the printed line costs an agent.
    pub fn cost(&self) -> usize {
        tiers::tokens(&self.line())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SearchResult {
    pub query: String,
    pub hits: Vec<Hit>,
    /// The limit or the budget cut hits off.
    pub truncated: bool,
    /// How many hits the limit or the budget left out.
    #[serde(skip_serializing_if = "crate::code::is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<usize>", optional))]
    pub omitted: usize,
    /// The size of the hits the limit or the budget left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub left_out: Option<tiers::LeftOut>,
    /// The index returned its full candidate cap, so more hits may exist that were never read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub uncounted: bool,
}

struct Candidate {
    hit: Hit,
    item_id: String,
    milestone: Option<String>,
    status: Option<String>,
    rank: f64,
    title: String,
    item_title: String,
    text: String,
}

pub fn search(repo: &Repo, q: &SearchQuery) -> Result<SearchResult, EngineError> {
    let words = words_of(&q.text);
    if words.is_empty() {
        return Err(EngineError::EmptyQuery);
    }
    let content = content_words(&words);
    let long = content.len() > LONG_QUERY;
    let scheme = repo.store.config.scheme();
    let index = repo.index()?;
    refresh_in(repo, &index, BATCH_FILES, None)?;
    let conn = index.conn();

    let from = match &q.from {
        Some(input) => Some(resolve_from(conn, &scheme, input)?),
        None => None,
    };
    let linked: HashSet<String> = match &from {
        Some(id) => linked_items(conn, id)?,
        None => HashSet::new(),
    };
    let component = q.component.as_deref().map(|c| canonical(&scheme, c));
    let in_component: HashSet<String> = match &component {
        Some(c) => component_items(conn, c)?,
        None => HashSet::new(),
    };
    let milestone = q.milestone.as_deref().map(|m| canonical(&scheme, m));

    let mut found = if long {
        let mut found = candidates(conn, &fts_or(&content), q)?;
        let n = content.len() as f64;
        for c in &mut found {
            let share = (covered(&content, &[&c.item_title, &c.title, &c.text]).max(1) - 1) as f64 / (n - 1.0);
            c.rank *= 1.0 + COVERAGE_WEIGHT * share;
        }
        found
    } else {
        let mut found = candidates(conn, &fts_and(&content), q)?;
        if found.is_empty() && content.len() > 1 {
            found = candidates(conn, &fts_or(&content), q)?;
        }
        found
    };
    // Read before the filters below: a full cap means the index holds more than was read.
    let mut uncounted = found.len() as i64 >= CANDIDATES;
    let in_comp = |item_id: &str| {
        component.as_ref().is_some_and(|comp| {
            in_component.contains(item_id) || item_id == comp || item_id.starts_with(&format!("{comp}/"))
        })
    };
    found.retain(|c| {
        (component.is_none() || in_comp(&c.item_id))
            && milestone
                .as_ref()
                .is_none_or(|m| c.milestone.as_deref().map(|v| canonical(&scheme, v)).as_ref() == Some(m))
    });
    // BM25 scores are negative, so a factor above 1 ranks a hit further ahead and
    // one below 1 further back.
    for c in &mut found {
        c.rank *= type_prior(&c.hit.kind) * stale_factor(&c.hit.kind, c.status.as_deref());
        if linked.contains(&c.item_id) {
            c.rank *= FROM_BOOST;
        }
        if in_comp(&c.item_id) {
            c.rank *= COMPONENT_BOOST;
        }
    }
    found.sort_by(|a, b| {
        a.rank
            .total_cmp(&b.rank)
            .then_with(|| a.item_id.cmp(&b.item_id))
            .then_with(|| a.hit.lines[0].cmp(&b.hit.lines[0]))
    });
    // The same text in two items is one answer: keep the best-ranked copy.
    let mut seen = HashSet::new();
    found.retain(|c| {
        let body = body_of(&c.text).to_lowercase();
        body.is_empty() || seen.insert(format!("{}\n{body}", c.item_title.to_lowercase()))
    });

    // Symbols named like the query lead, the rest follow the sections; for a long
    // query they follow the first LONG_SYMBOL_SLOT sections, so code can reach the top 10.
    let (symbols, read) = symbol_hits(conn, &content, long, q)?;
    uncounted |= read as i64 >= SYMBOL_CANDIDATES;
    let (named, other_symbols): (Vec<_>, Vec<_>) = symbols.into_iter().partition(|(named, _)| *named);
    let later = found.split_off(if long {
        LONG_SYMBOL_SLOT.min(found.len())
    } else {
        found.len()
    });
    let ordered: Vec<Found> = named
        .into_iter()
        .map(|(_, hit)| Found::Symbol(hit))
        .chain(found.into_iter().map(Found::Section))
        .chain(other_symbols.into_iter().map(|(_, hit)| Found::Symbol(hit)))
        .chain(later.into_iter().map(Found::Section))
        .collect();
    let total = ordered.len();

    let limit = if q.limit == 0 { 10 } else { q.limit };
    let mut hits = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    let mut spent = 0;
    // Snippets come from the candidate rows, so a hit past the limit costs no query.
    let mut rest = ordered.into_iter().map(built);
    for hit in rest.by_ref() {
        let cost = hit.cost();
        if hits.len() == limit || q.budget.is_some_and(|b| !hits.is_empty() && spent + cost > b) {
            dropped.push(hit.line());
            break;
        }
        spent += cost;
        hits.push(hit);
    }
    dropped.extend(rest.map(|hit| hit.line()));
    let omitted = total - hits.len();
    Ok(SearchResult {
        query: q.text.clone(),
        hits,
        truncated: omitted > 0,
        omitted,
        left_out: tiers::left_out("hits", &dropped),
        uncounted,
    })
}

enum Found {
    Section(Candidate),
    Symbol(Hit),
}

fn built(item: Found) -> Hit {
    match item {
        Found::Symbol(hit) => hit,
        Found::Section(c) => {
            let mut hit = c.hit;
            hit.snippet = snippet(&c.title, &c.text);
            hit
        }
    }
}

/// Symbols for the content words, best first, each flagged when its name or qualified name is
/// the whole query, with the number of rows read. A short query matches every word in any
/// column; a long one matches any word but `why` and `how` (they name fields like `HOW`, not
/// answers) in the name or qualified name, drops symbols whose names hold fewer than
/// `LONG_SYMBOL_WORDS` distinct content words and keeps the `LONG_SYMBOLS` holding the most,
/// ties in BM25 order. They only answer queries that no section filter narrows.
fn symbol_hits(
    conn: &Connection,
    words: &[String],
    long: bool,
    q: &SearchQuery,
) -> Result<(Vec<(bool, Hit)>, usize), EngineError> {
    if q.status.is_some()
        || q.milestone.is_some()
        || q.component.is_some()
        || q.kind.as_deref().is_some_and(|kind| kind != "symbol")
    {
        return Ok((Vec::new(), 0));
    }
    let mut stmt = conn.prepare(
        "SELECT s.qname, s.name, s.signature, s.line_start, s.line_end, f.path, \
                bm25(symbols_fts, 10.0, 5.0, 2.0, 1.0) \
         FROM symbols_fts JOIN symbols s ON s.id = symbols_fts.rowid JOIN files f ON f.id = s.file_id \
         WHERE symbols_fts MATCH ?1 AND s.kind NOT IN ('file', 'project') \
         ORDER BY 7, s.qname, f.path, s.line_start LIMIT ?2",
    )?;
    let whole = q.text.trim().to_lowercase();
    let symbol_words: Vec<String> = if long {
        words
            .iter()
            .filter(|w| !matches!(w.to_lowercase().as_str(), "why" | "how"))
            .cloned()
            .collect()
    } else {
        words.to_vec()
    };
    let words = symbol_words.as_slice();
    if long && (LONG_SYMBOLS == 0 || words.len() < LONG_SYMBOL_WORDS) {
        return Ok((Vec::new(), 0));
    }
    let fts = if long {
        format!("{{name qname}} : ({})", fts_or(words))
    } else {
        fts_and(words)
    };
    let rows = stmt.query_map(params![fts, SYMBOL_CANDIDATES], |row| {
        let qname: String = row.get(0)?;
        let name: String = row.get(1)?;
        let named = name.to_lowercase() == whole || qname.to_lowercase() == whole;
        Ok((
            named,
            Hit {
                id: qname,
                anchor: None,
                path: row.get(5)?,
                lines: [row.get(3)?, row.get(4)?],
                kind: "symbol".to_string(),
                snippet: row.get(2)?,
                exactness: None,
            },
        ))
    })?;
    let mut hits: Vec<(bool, Hit)> = rows.collect::<Result<_, _>>()?;
    let read = hits.len();
    if long {
        let named_words = |hit: &Hit| {
            let tokens: HashSet<String> = hit
                .id
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .filter(|t| !t.is_empty())
                .map(str::to_lowercase)
                .collect();
            words.iter().filter(|w| tokens.contains(&w.to_lowercase())).count()
        };
        // A stable sort keeps the BM25 order among symbols naming as many words.
        let mut counted: Vec<(usize, (bool, Hit))> = hits.into_iter().map(|h| (named_words(&h.1), h)).collect();
        counted.retain(|(n, _)| *n >= LONG_SYMBOL_WORDS);
        counted.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        hits = counted.into_iter().take(LONG_SYMBOLS).map(|(_, h)| h).collect();
    }
    Ok((hits, read))
}

/// The query words minus stopwords and repeats (case-insensitive, the first kept); all of
/// `words` when nothing is left, so a query of only stopwords still searches.
fn content_words(words: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let content: Vec<String> = words
        .iter()
        .filter(|w| {
            let lower = w.to_lowercase();
            STOPWORDS.binary_search(&lower.as_str()).is_err() && seen.insert(lower)
        })
        .cloned()
        .collect();
    if content.is_empty() { words.to_vec() } else { content }
}

/// How many distinct content words occur as a whole word of any of `texts` (the item title,
/// the heading and the body, as FTS matches them), ignoring case; the last word also counts
/// as a prefix, as `fts_terms` matches it.
fn covered(content: &[String], texts: &[&str]) -> usize {
    let found: HashSet<String> = texts
        .iter()
        .flat_map(|t| words_of(t))
        .map(|w| w.to_lowercase())
        .collect();
    let last = content.len().saturating_sub(1);
    let mut counted = HashSet::new();
    content
        .iter()
        .enumerate()
        .filter(|(i, w)| {
            let w = w.to_lowercase();
            let hit = found.contains(&w) || (*i == last && found.iter().any(|f| f.starts_with(&w)));
            hit && counted.insert(w)
        })
        .count()
}

/// Ranking factor for an item type: architecture, docs and decisions answer more questions
/// than task notes.
fn type_prior(kind: &str) -> f64 {
    match kind {
        "doc" | "decision" | "component" | "container" | "system" => TOP_PRIOR,
        "plan" | "milestone" => PLAN_PRIOR,
        _ => 1.0,
    }
}

/// Ranking factor for an item that is no longer current.
fn stale_factor(kind: &str, status: Option<&str>) -> f64 {
    match status {
        Some("deprecated" | "archived" | "superseded") => STALE_FACTOR,
        Some("done") if kind == "task" => STALE_FACTOR,
        _ => 1.0,
    }
}

/// Words the FTS table can match: the tokenizer keeps `-` and `_` inside words.
fn words_of(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
        .map(|w| w.trim_matches('-'))
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(str::to_string)
        .collect()
}

/// Every word quoted, the last one also as a prefix.
fn fts_terms(words: &[String]) -> Vec<String> {
    let last = words.len() - 1;
    words
        .iter()
        .enumerate()
        .map(|(i, w)| format!("\"{w}\"{}", if i == last { "*" } else { "" }))
        .collect()
}

fn fts_and(words: &[String]) -> String {
    fts_terms(words).join(" AND ")
}

fn fts_or(words: &[String]) -> String {
    fts_terms(words).join(" OR ")
}

fn candidates(conn: &Connection, fts: &str, q: &SearchQuery) -> Result<Vec<Candidate>, EngineError> {
    let mut stmt = conn.prepare(
        "SELECT s.item_id, s.anchor, f.path, s.line_start, s.line_end, s.kind, s.milestone, s.title, s.text, \
                bm25(fts, 10.0, 5.0, 1.0), s.status, fts.title \
         FROM fts JOIN sections s ON s.id = fts.rowid JOIN files f ON f.id = s.file_id \
         WHERE fts MATCH ?1 AND (?2 IS NULL OR s.kind = ?2) AND (?3 IS NULL OR s.status = ?3) \
         ORDER BY 10 LIMIT ?4",
    )?;
    let rows = stmt.query_map(params![fts, q.kind, q.status, CANDIDATES], |row| {
        let item_id: String = row.get(0)?;
        let anchor: String = row.get(1)?;
        Ok(Candidate {
            hit: Hit {
                id: item_id.clone(),
                anchor: (!anchor.is_empty()).then_some(anchor),
                path: row.get(2)?,
                lines: [row.get(3)?, row.get(4)?],
                kind: row.get(5)?,
                snippet: String::new(),
                exactness: None,
            },
            item_id,
            milestone: row.get(6)?,
            status: row.get(10)?,
            rank: row.get(9)?,
            title: row.get(7)?,
            item_title: row.get(11)?,
            text: row.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The section text without its heading lines, whitespace collapsed.
fn body_of(text: &str) -> String {
    let body = text
        .lines()
        .skip_while(|l| l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ");
    body.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `body_of` the section cut to `SNIPPET_CHARS`; the title when the section has no other text.
fn snippet(title: &str, text: &str) -> String {
    let flat = body_of(text);
    let flat = if flat.is_empty() { title.to_string() } else { flat };
    if flat.chars().count() > SNIPPET_CHARS {
        let cut: String = flat.chars().take(SNIPPET_CHARS).collect();
        format!("{}…", cut.trim_end())
    } else {
        flat
    }
}

fn canonical(scheme: &IdScheme, text: &str) -> String {
    match scheme.parse(text) {
        Ok(r) => r.id.as_str().to_string(),
        Err(_) => text.to_lowercase(),
    }
}

fn resolve_from(conn: &Connection, scheme: &IdScheme, input: &str) -> Result<String, EngineError> {
    let not_found = || EngineError::NotFound {
        id: input.to_string(),
        suggestion: None,
    };
    let id = scheme.parse(input).map_err(|_| not_found())?.id;
    let known: Option<i64> = conn
        .query_row("SELECT 1 FROM files WHERE item_id = ?1", [id.as_str()], |r| r.get(0))
        .optional()?;
    known.map(|_| id.as_str().to_string()).ok_or_else(not_found)
}

fn linked_items(conn: &Connection, id: &str) -> Result<HashSet<String>, EngineError> {
    let mut stmt = conn.prepare(
        "SELECT dst_item FROM links WHERE src_item = ?1 UNION SELECT src_item FROM links WHERE dst_item = ?1",
    )?;
    let rows = stmt.query_map([id], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn component_items(conn: &Connection, component: &str) -> Result<HashSet<String>, EngineError> {
    let mut stmt = conn.prepare("SELECT src_item FROM links WHERE kind = 'components' AND dst_item = ?1")?;
    let rows = stmt.query_map([component], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn helpers() {
        assert!(STOPWORDS.windows(2).all(|w| w[0] < w[1]), "STOPWORDS is sorted");
        assert!(
            STOPWORDS.iter().all(|w| *w == w.to_lowercase()),
            "STOPWORDS is lowercase"
        );
        assert!(STOPWORDS.binary_search(&"why").is_err() && STOPWORDS.binary_search(&"how").is_err());

        let cases: [(&str, Vec<String>, Vec<String>); 3] = [
            (
                "stopwords and repeats go",
                content_words(&words_of("What is the Installer and the installer")),
                strings(&["Installer"]),
            ),
            (
                "only stopwords stay",
                content_words(&strings(&["the", "of"])),
                strings(&["the", "of"]),
            ),
            (
                "why and how stay",
                content_words(&words_of("why and how")),
                strings(&["why", "how"]),
            ),
        ];
        for (what, got, want) in cases {
            assert_eq!(got, want, "{what}");
        }

        let content = strings(&["cache", "cold", "warm"]);
        let counts = [
            (
                "each word once",
                covered(&content, &["Cache", "cache cache cold cold"]),
                2,
            ),
            ("case ignored", covered(&content, &["", "CACHE COLD"]), 2),
            ("last word as prefix", covered(&content, &["", "cache warming"]), 2),
            (
                "only the last word as prefix",
                covered(&content, &["", "caches colder"]),
                0,
            ),
            ("heading counts", covered(&content, &["Warm cache", "cold"]), 3),
            (
                "item title counts",
                covered(&content, &["Warm", "Notes", "cache cold"]),
                3,
            ),
        ];
        for (what, got, want) in counts {
            assert_eq!(got, want, "{what}");
        }
    }
}
