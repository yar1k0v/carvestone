//! Finding memories: the close ones `stone remember` shows before it writes, and `stone recall`.
//! BM25 runs in memory over the memory files; a bank holds hundreds of short files, so no index.

use std::collections::HashSet;

use serde::Serialize;

use crate::brief::stem;
use crate::memory::{self, Bank, Memory, NewMemory, first_line, is_date};
use crate::repo::{EngineError, Repo};
use crate::search::{content_words, words_of};
use crate::tiers::tokens;

const K1: f64 = 1.2;
const B: f64 = 0.75;
/// Score a close memory gains for each `about` entry it shares exactly.
pub const ABOUT_SHARE: f64 = 2.0;
/// Score a close memory gains for each key it shares (case-insensitive).
pub const KEY_SHARE: f64 = 1.0;
/// Recall weight of a memory scoped to the current project.
pub const PROJECT_BOOST: f64 = 1.5;
/// Recall weight of a team memory.
pub const TEAM_BOOST: f64 = 1.2;
const DEFAULT_LIMIT: usize = 5;
const MAX_LIMIT: usize = 15;
/// Characters of a memory title, from the first line of its text.
const TITLE_CHARS: usize = 80;

/// Lowercase, stemmed content words.
fn terms(text: &str) -> Vec<String> {
    content_words(&words_of(text))
        .iter()
        .map(|w| stem(&w.to_lowercase()))
        .collect()
}

fn doc_terms(m: &Memory) -> Vec<String> {
    terms(&format!(
        "{} {} {} {}",
        m.title,
        m.body,
        m.category.as_deref().unwrap_or_default(),
        m.keys.join(" ")
    ))
}

/// Okapi BM25 of each doc for the query; any query term counts.
fn bm25(docs: &[Vec<String>], query: &[String]) -> Vec<f64> {
    if docs.is_empty() {
        return Vec::new();
    }
    let n = docs.len() as f64;
    let avg = docs.iter().map(Vec::len).sum::<usize>() as f64 / n;
    let avg = if avg > 0.0 { avg } else { 1.0 };
    let mut seen = HashSet::new();
    let query: Vec<&str> = query.iter().map(String::as_str).filter(|q| seen.insert(*q)).collect();
    let df: Vec<f64> = query
        .iter()
        .map(|q| docs.iter().filter(|d| d.iter().any(|t| t.as_str() == *q)).count() as f64)
        .collect();
    docs.iter()
        .map(|doc| {
            let len = doc.len() as f64;
            query
                .iter()
                .zip(&df)
                .map(|(q, df)| {
                    let df = *df;
                    let tf = doc.iter().filter(|t| t.as_str() == *q).count() as f64;
                    if tf == 0.0 {
                        return 0.0;
                    }
                    let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
                    idf * tf * (K1 + 1.0) / (tf + K1 * (1.0 - B + B * len / avg))
                })
                .sum::<f64>()
        })
        .collect()
}

/// The title of a memory written from free text: its first non-blank line, cut to 80 characters.
pub fn title_of(text: &str) -> String {
    first_line(text, TITLE_CHARS)
}

fn best_first(scored: &mut [(f64, Memory)]) {
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
}

/// The current facts and rules closest to `new`, best first, at most `n`; episodes and tombstones are
/// never candidates. BM25 over title, body and keys,
/// plus [`ABOUT_SHARE`] per shared `about` entry and [`KEY_SHARE`] per shared key.
pub fn similar(repo: &Repo, new: &NewMemory, n: usize) -> Result<Vec<Memory>, EngineError> {
    let current: Vec<Memory> = memory::list(repo, None, None)?
        .into_iter()
        .filter(|m| !matches!(m.kind.as_str(), "episode" | "tombstone"))
        .collect();
    let docs: Vec<Vec<String>> = current.iter().map(doc_terms).collect();
    let query = terms(&format!("{} {} {}", new.title, new.body, new.keys.join(" ")));
    let scores = bm25(&docs, &query);
    let keys: HashSet<String> = new.keys.iter().map(|k| k.trim().to_lowercase()).collect();
    let mut scored: Vec<(f64, Memory)> = current
        .into_iter()
        .zip(scores)
        .map(|(m, score)| {
            let about = m.about.iter().filter(|a| new.about.contains(a)).count() as f64;
            let shared = m
                .keys
                .iter()
                .filter(|k| keys.contains(&k.trim().to_lowercase()))
                .count() as f64;
            (score + ABOUT_SHARE * about + KEY_SHARE * shared, m)
        })
        .filter(|(score, _)| *score > 0.0)
        .collect();
    best_first(&mut scored);
    Ok(scored.into_iter().take(n).map(|(_, m)| m).collect())
}

/// What `stone recall` asks for.
#[derive(Debug, Clone, Default)]
pub struct RecallQuery {
    pub text: String,
    /// Keep exactly this scope.
    pub scope: Option<String>,
    /// The current project: its memories rank first; other projects' are left out.
    pub project: Option<String>,
    /// Every project's memories too.
    pub all: bool,
    pub since: Option<String>,
    pub until: Option<String>,
    /// 0 = 5; at most 15.
    pub limit: usize,
    /// Tokens the printed lines may take; at least one memory is shown.
    pub budget: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recalled {
    pub memory: Memory,
    /// The memory this one superseded, unless that was a tombstone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced: Option<Memory>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recall {
    pub query: String,
    /// Oldest first.
    pub shown: Vec<Recalled>,
    /// Memories that matched before the limit.
    pub matched: usize,
}

/// The memories that match `q.text`, this project before team before personal, cut to the limit
/// and the budget, then printed oldest first.
pub fn recall(repo: &Repo, q: &RecallQuery) -> Result<Recall, EngineError> {
    recall_in(&[repo], q)
}

/// [`recall`] over several banks: a project bank's memories rank as this project's.
pub fn recall_in(banks: &[&Repo], q: &RecallQuery) -> Result<Recall, EngineError> {
    let query = terms(&q.text);
    if query.is_empty() {
        return Err(EngineError::EmptyQuery);
    }
    for (flag, value) in [("--since", &q.since), ("--until", &q.until)] {
        if let Some(day) = value
            && !is_date(day)
        {
            return Err(EngineError::Invalid(format!(
                "{flag} takes a date such as 2026-11-28, not `{day}`"
            )));
        }
    }
    let project = if q.all { None } else { q.project.as_deref() };
    let mut candidates = memory::list_in(banks, q.scope.as_deref(), project)?;
    if !q.all && q.project.is_none() && q.scope.is_none() {
        candidates.retain(|m| m.bank == Bank::Project || m.scope == "team" || m.scope == "personal");
    }
    candidates.retain(|m| {
        q.since.as_deref().is_none_or(|s| m.date() >= s) && q.until.as_deref().is_none_or(|u| m.date() <= u)
    });
    let docs: Vec<Vec<String>> = candidates.iter().map(doc_terms).collect();
    let scores = bm25(&docs, &query);
    let own = q.project.as_ref().map(|p| format!("project:{p}"));
    let mut scored: Vec<(f64, Memory)> = candidates
        .into_iter()
        .zip(scores)
        .map(|(m, score)| {
            let boost = if m.bank == Bank::Project || own.as_deref() == Some(m.scope.as_str()) {
                PROJECT_BOOST
            } else if m.scope == "team" {
                TEAM_BOOST
            } else {
                1.0
            };
            (score * boost, m)
        })
        .filter(|(score, _)| *score > 0.0)
        .collect();
    let matched = scored.len();
    best_first(&mut scored);
    let limit = if q.limit == 0 {
        DEFAULT_LIMIT
    } else {
        q.limit.min(MAX_LIMIT)
    };
    let mut every = Vec::new();
    for bank in banks {
        every.extend(memory::all(bank)?);
    }
    let mut shown: Vec<Recalled> = Vec::new();
    let mut used = 0;
    for (_, m) in scored.into_iter().take(limit) {
        let replaced = m
            .supersedes
            .as_ref()
            .and_then(|id| every.iter().find(|old| &old.id == id && old.bank == m.bank))
            .filter(|old| old.kind != "tombstone")
            .cloned();
        let recalled = Recalled { memory: m, replaced };
        if let Some(budget) = q.budget {
            let cost = tokens(&lines(&recalled));
            if !shown.is_empty() && used + cost > budget {
                break;
            }
            used += cost;
        }
        shown.push(recalled);
    }
    shown.sort_by(|a, b| (a.memory.date(), a.memory.id.as_str()).cmp(&(b.memory.date(), b.memory.id.as_str())));
    Ok(Recall {
        query: q.text.clone(),
        shown,
        matched,
    })
}

/// The body on one line, or the title when the body is empty.
fn one_line(m: &Memory) -> String {
    let text = m.body.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() { m.title.clone() } else { text }
}

/// `- [<id>] <date> <category or kind>: <text>`, and under it the memory it replaced.
pub fn lines(r: &Recalled) -> String {
    let m = &r.memory;
    let label = m.category.as_deref().unwrap_or(m.kind.as_str());
    let mut out = format!(
        "- [{}] {} {label} ({}): {}",
        m.id,
        m.date(),
        m.bank.as_str(),
        one_line(m)
    );
    if let Some(old) = &r.replaced {
        let text: String = one_line(old).chars().take(100).collect();
        out.push_str(&format!(
            "\n  replaces: [{}] {} {text} (ended {})",
            old.id,
            old.date(),
            m.date()
        ));
    }
    out
}
