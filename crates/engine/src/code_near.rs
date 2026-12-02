//! The names closest to a query that matched no definition: several words that never stand together in
//! the code, or a name written from memory. A name is scored by the query words among its parts
//! (`TenantCodeGenerator` holds `tenant`, `code`, `generator`) and among the parts of its path,
//! rarer words counting more (BM25), plus the names a few edits away from the whole query.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use rayon::prelude::*;

use crate::code_find::{KeptTexts, holds_ignoring_case, kept_texts, line_parts, read_text, short_qname};
use crate::code_rank::is_test_path;
use crate::repo::{EngineError, Repo};

/// How many names are offered.
const NEAR_SHOWN: usize = 5;
/// A query word in the name counts this much more than one in the path.
const NAME_WEIGHT: f64 = 10.0;
const PATH_WEIGHT: f64 = 3.0;
/// A query word in the doc comment: what the name is about, said in other words than its own.
const DOC_WEIGHT: f64 = 2.0;
/// A query word in the lines of the body: what the code does, whatever it is called.
const BODY_WEIGHT: f64 = 4.0;
/// Endings a word loses before two forms of it are compared.
const ENDINGS: &[&str] = &[
    "ations", "ation", "ions", "ion", "ures", "ure", "ages", "age", "ings", "ing", "ments", "ment", "ers", "er", "ed",
    "es", "s",
];
/// What is left of a word must be this long to stand for it.
const ROOT_CHARS: usize = 4;
/// Words of a question that name nothing in code.
const FILLER: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "do", "does", "each", "for", "from", "how", "in", "into", "is",
    "it", "of", "on", "or", "per", "that", "the", "this", "to", "what", "when", "where", "which", "who", "why", "with",
];
/// A word that only shares its start with a part (`sort`, `sorting`) counts less than the word itself.
const STEM_MATCH: f64 = 0.8;
/// Names in tests rank below the code they test.
const TEST_FACTOR: f64 = 0.5;
/// BM25 term saturation and length normalisation.
const K1: f64 = 1.2;
const B: f64 = 0.75;
/// A misspelled name is at most this many edits from the real one.
const MAX_EDITS: usize = 2;

/// A name close to the query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Near {
    pub symbol: String,
    pub kind: String,
    pub path: String,
    pub line: u32,
}

/// How well each query word matches a name, its path and its doc comment, and how many parts the
/// name has.
type Matched = (Vec<f64>, Vec<f64>, Vec<f64>, usize);

/// The word without its ending, when enough of it is left.
fn root(word: &str) -> &str {
    for ending in ENDINGS {
        if let Some(rest) = word.strip_suffix(ending)
            && rest.chars().count() >= ROOT_CHARS
        {
            return rest;
        }
    }
    word
}

/// A name that can be offered, with its parts and those of its path split once.
struct Row {
    id: i64,
    name: String,
    qname: String,
    kind: String,
    path: String,
    line: u32,
    last: u32,
    name_parts: Vec<String>,
    path_parts: Vec<String>,
    /// The distinct words of its doc comment.
    doc_parts: Vec<String>,
}

/// The names of one kind, or the functions, methods and types when `kind` is `None`.
fn rows(conn: &Connection, kind: Option<&str>) -> Result<Vec<Row>, EngineError> {
    let mut stmt = conn.prepare(
        "SELECT s.name, s.qname, s.kind, f.path, s.line_start, s.id, s.doc, s.line_end FROM symbols s JOIN files f ON f.id = s.file_id \
         WHERE (?1 IS NULL AND s.kind IN ('function', 'method', 'type')) OR s.kind = ?1",
    )?;
    let rows = stmt
        .query_map(params![kind], |row| {
            let name: String = row.get(0)?;
            let path: String = row.get(3)?;
            let doc: Option<String> = row.get(6)?;
            let mut doc_parts = doc.as_deref().map(parts_of).unwrap_or_default();
            doc_parts.sort_unstable();
            doc_parts.dedup();
            Ok(Row {
                doc_parts,
                name_parts: parts_of(&name),
                path_parts: parts_of(&path),
                name,
                qname: row.get(1)?,
                kind: row.get(2)?,
                path,
                line: row.get(4)?,
                last: row.get(7)?,
                id: row.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// How well a query word matches one part of a name: 1 for the word itself, `STEM_MATCH` when they
/// share a start long enough to be the same word in another form, else 0.
pub(crate) fn part_match(word: &str, part: &str) -> f64 {
    if word == part {
        return 1.0;
    }
    let common = word.chars().zip(part.chars()).take_while(|(a, b)| a == b).count();
    let (short, long) = {
        let (a, b) = (word.chars().count(), part.chars().count());
        (a.min(b), a.max(b))
    };
    let stem = common >= 4 && common * 10 >= short * 7;
    let (shorter, longer) = if word.len() <= part.len() {
        (word, part)
    } else {
        (part, word)
    };
    let ending = longer.strip_prefix(shorter).unwrap_or("x");
    let plural = common == short && short >= 3 && long - short <= 2 && matches!(ending, "s" | "es");
    let same_root = root(word) == root(part) && root(word).chars().count() >= ROOT_CHARS;
    if stem || plural || same_root { STEM_MATCH } else { 0.0 }
}

/// Edits (insert, delete, replace, swap of neighbours) between two texts, or `None` above `max`.
fn edits(a: &[char], b: &[char], max: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let mut before: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                cur[j] = cur[j].min(before[j - 2] + 1);
            }
        }
        if cur.iter().min().is_some_and(|least| *least > max) {
            return None;
        }
        before = prev;
        prev = cur;
    }
    Some(prev[b.len()]).filter(|n| *n <= max)
}

/// The best match of each query word among `parts`.
fn word_matches(words: &[String], parts: &[String], cache: &mut HashMap<String, Vec<f64>>) -> Vec<f64> {
    let mut best = vec![0.0; words.len()];
    for part in parts {
        let scores = cache
            .entry(part.clone())
            .or_insert_with(|| words.iter().map(|word| part_match(word, part)).collect());
        for (slot, score) in best.iter_mut().zip(scores.iter()) {
            if *score > *slot {
                *slot = *score;
            }
        }
    }
    best
}

/// For each name, how many lines of its body hold each query word. Only files that hold a word are
/// split into lines, and only lines that hold one are split into words.
fn body_counts(
    root_dir: &std::path::Path,
    kept: Option<&KeptTexts>,
    rows: &[Row],
    words: &[String],
) -> Vec<Option<Vec<u32>>> {
    let in_memory: HashMap<&str, &[u8]> = kept
        .map(|texts| {
            texts
                .iter()
                .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
                .collect()
        })
        .unwrap_or_default();
    let needles: Vec<&str> = words.iter().map(|word| root(word)).collect();
    let mut by_path: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        by_path.entry(row.path.as_str()).or_default().push(index);
    }
    let files: Vec<(&str, Vec<usize>)> = by_path.into_iter().collect();
    let found: Vec<(usize, Vec<u32>)> = files
        .par_iter()
        .flat_map_iter(|(path, indexes)| {
            let mut counts: HashMap<usize, Vec<u32>> = HashMap::new();
            let read;
            let bytes: &[u8] = match in_memory.get(path) {
                Some(bytes) => bytes,
                None => match read_text(root_dir, path) {
                    Some(bytes) => {
                        read = bytes;
                        &read
                    }
                    None => return Vec::new(),
                },
            };
            if !needles
                .iter()
                .any(|needle| holds_ignoring_case(bytes, needle.as_bytes()))
            {
                return Vec::new();
            }
            let text = String::from_utf8_lossy(bytes).to_lowercase();
            for (at, line) in text.lines().enumerate() {
                if !needles.iter().any(|needle| line.contains(needle)) {
                    continue;
                }
                let parts = parts_of(line);
                let held: Vec<bool> = words
                    .iter()
                    .map(|word| parts.iter().any(|part| part_match(word, part) > 0.0))
                    .collect();
                if !held.iter().any(|hit| *hit) {
                    continue;
                }
                let number = at as u32 + 1;
                for index in indexes {
                    let row = &rows[*index];
                    if row.line <= number && number <= row.last {
                        let tally = counts.entry(*index).or_insert_with(|| vec![0; words.len()]);
                        for (slot, hit) in tally.iter_mut().zip(&held) {
                            *slot += u32::from(*hit);
                        }
                    }
                }
            }
            counts.into_iter().collect::<Vec<_>>()
        })
        .collect();
    let mut out: Vec<Option<Vec<u32>>> = vec![None; rows.len()];
    for (index, tally) in found {
        out[index] = Some(tally);
    }
    out
}

/// The name with its type: a module-path qualified name (`src/a/b::load`) loses the path.
fn short_name(qname: &str) -> String {
    let short = short_qname(qname);
    match short.rsplit_once("::") {
        Some((_, name)) if !name.is_empty() => name.to_string(),
        _ => short,
    }
}

pub(crate) fn parts_of(text: &str) -> Vec<String> {
    line_parts(text).into_iter().map(|part| part.text).collect()
}

/// The functions, methods and types closest to `text`, best first. `kind` narrows them to one kind.
/// A server keeps the names between calls.
pub(crate) fn near(repo: &Repo, conn: &Connection, text: &str, kind: Option<&str>) -> Result<Vec<Near>, EngineError> {
    Ok(ranked(repo, conn, text, kind, NEAR_SHOWN)?
        .into_iter()
        .map(|(_, near)| near)
        .collect())
}

/// The words of a query that can name code: its parts, without repeats, and for a question
/// without the words that name nothing. A single word is taken as written.
pub(crate) fn query_words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for part in parts_of(text) {
        if part.chars().count() >= 2 && !words.contains(&part) {
            words.push(part);
        }
    }
    let named: Vec<String> = words
        .iter()
        .filter(|word| !FILLER.contains(&word.as_str()))
        .cloned()
        .collect();
    if words.len() > 1 && !named.is_empty() {
        words = named;
    }
    words
}

/// The `shown` closest names with the ids of their symbols, best first.
pub(crate) fn ranked(
    repo: &Repo,
    conn: &Connection,
    text: &str,
    kind: Option<&str>,
    shown: usize,
) -> Result<Vec<(i64, Near)>, EngineError> {
    let words = query_words(text);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    // Several words are a topic, which a doc comment may describe in words the name lacks.
    let topic = words.len() > 1;
    let rows = match (repo.freshness(), kind) {
        (Some(gate), None) => gate.kept("names", || rows(conn, None))?,
        _ => std::sync::Arc::new(rows(conn, kind)?),
    };
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let bodies = if topic {
        let kept = kept_texts(repo)?;
        body_counts(&repo.store.layout.root, kept.as_ref(), &rows, &words)
    } else {
        vec![None; rows.len()]
    };
    let mut cache: HashMap<String, Vec<f64>> = HashMap::new();
    let mut matched: Vec<Matched> = Vec::with_capacity(rows.len());
    let mut holding = vec![0usize; words.len()];
    let mut name_parts_total = 0usize;
    let mut span_total = 0usize;
    for (row, body) in rows.iter().zip(&bodies) {
        span_total += (row.last.saturating_sub(row.line) + 1) as usize;
        let in_name = word_matches(&words, &row.name_parts, &mut cache);
        let in_path = word_matches(&words, &row.path_parts, &mut cache);
        let in_doc = if topic {
            word_matches(&words, &row.doc_parts, &mut cache)
        } else {
            vec![0.0; words.len()]
        };
        for (i, count) in holding.iter_mut().enumerate() {
            let in_body = body.as_ref().is_some_and(|tally| tally[i] > 0);
            if in_name[i] > 0.0 || in_path[i] > 0.0 || in_doc[i] > 0.0 || in_body {
                *count += 1;
            }
        }
        name_parts_total += row.name_parts.len();
        matched.push((in_name, in_path, in_doc, row.name_parts.len()));
    }
    let total = rows.len() as f64;
    let average = (name_parts_total as f64 / total).max(1.0);
    let average_span = (span_total as f64 / total).max(1.0);
    let rarity: Vec<f64> = holding
        .iter()
        .map(|held| (1.0 + (total - *held as f64 + 0.5) / (*held as f64 + 0.5)).ln())
        .collect();

    // A name written from memory: one token, compared whole.
    let whole: Option<Vec<char>> = (!text.trim().contains(char::is_whitespace))
        .then(|| text.trim().to_lowercase().chars().collect::<Vec<char>>())
        .filter(|chars| chars.len() >= 4);

    let mut scored: Vec<(f64, &Row)> = Vec::new();
    for ((row, (in_name, in_path, in_doc, name_len)), body) in rows.iter().zip(&matched).zip(&bodies) {
        let span = (row.last.saturating_sub(row.line) + 1) as f64;
        let length = (K1 + 1.0) / (1.0 + K1 * (1.0 - B + B * *name_len as f64 / average));
        let mut score = 0.0;
        let mut words_matched = 0usize;
        let mut named = false;
        let (mut rarity_matched, mut rarity_known) = (0.0, 0.0);
        for i in 0..words.len() {
            let lines = body.as_ref().map_or(0.0, |tally| f64::from(tally[i]));
            let in_body = if lines > 0.0 {
                lines / (lines + K1 * (1.0 - B + B * span / average_span))
            } else {
                0.0
            };
            if in_name[i] > 0.0 || in_path[i] > 0.0 || in_doc[i] > 0.0 || in_body > 0.0 {
                words_matched += 1;
                rarity_matched += rarity[i];
            }
            if holding[i] > 0 {
                rarity_known += rarity[i];
            }
            named = named || in_name[i] > 0.0 || in_doc[i] > 0.0 || in_body > 0.0;
            score += rarity[i]
                * (NAME_WEIGHT * in_name[i] * length
                    + PATH_WEIGHT * in_path[i]
                    + DOC_WEIGHT * in_doc[i]
                    + BODY_WEIGHT * in_body);
        }
        // A file's path alone would offer every name in the file.
        if !named {
            score = 0.0;
        }
        // A topic is the words together: a name holding one of four says little.
        let share = words_matched as f64 / words.len() as f64;
        score *= if topic {
            let known = if rarity_known > 0.0 {
                rarity_matched / rarity_known
            } else {
                0.0
            };
            0.2 + 0.8 * known * known
        } else {
            0.5 + 0.5 * share
        };
        if let Some(whole) = &whole {
            let name: Vec<char> = row.name.to_lowercase().chars().collect();
            if let Some(n) = edits(whole, &name, MAX_EDITS) {
                let closeness = 1.0 - n as f64 / whole.len().min(name.len()).max(1) as f64;
                score += 100.0 * NAME_WEIGHT * closeness;
            }
        }
        if score <= 0.0 {
            continue;
        }
        if is_test_path(&row.path) {
            score *= TEST_FACTOR;
        }
        scored.push((score, row));
    }
    scored.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| (&a.1.path, a.1.line).cmp(&(&b.1.path, b.1.line)))
    });
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    let mut out = Vec::new();
    for (_, row) in scored {
        if !seen.insert((row.name.as_str(), row.path.as_str())) {
            continue;
        }
        out.push((
            row.id,
            Near {
                symbol: short_name(&row.qname),
                kind: row.kind.clone(),
                path: row.path.clone(),
                line: row.line,
            },
        ));
        if out.len() == shown {
            break;
        }
    }
    Ok(out)
}

/// What a path that names no indexed file may have meant.
pub(crate) enum PathGuess {
    /// The one file whose path ends with the text: the start of the path was left out.
    One(String),
    /// Several files end with the text.
    Several(Vec<String>),
    /// No file ends with it: the files with the closest names, possibly none.
    Closest(Vec<String>),
}

/// How many paths a guess names.
const PATHS_SHOWN: usize = 3;

/// The indexed files `text` may have meant, letter case ignored.
pub(crate) fn guess_path(conn: &Connection, text: &str) -> Result<PathGuess, EngineError> {
    let given = text.trim_matches('/');
    let wanted = given.to_lowercase();
    let mut stmt = conn.prepare("SELECT path FROM files WHERE lang IS NOT NULL ORDER BY path")?;
    let paths: Vec<String> = stmt.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
    let tail = format!("/{wanted}");
    let ending: Vec<&String> = paths
        .iter()
        .filter(|path| {
            let lower = path.to_lowercase();
            lower == wanted || lower.ends_with(&tail)
        })
        .collect();
    match ending.as_slice() {
        [] => {}
        [one] => return Ok(PathGuess::One((*one).clone())),
        many => {
            return Ok(PathGuess::Several(
                many.iter().take(PATHS_SHOWN).map(|p| (*p).clone()).collect(),
            ));
        }
    }
    let (folders, file) = wanted.rsplit_once('/').unwrap_or(("", wanted.as_str()));
    let folders: HashSet<&str> = folders.split('/').filter(|s| !s.is_empty()).collect();
    let file_chars: Vec<char> = file.chars().collect();
    // Split as written: the capitals of `TimelineService.cs` are where its words end.
    let written = given.rsplit_once('/').map_or(given, |(_, name)| name);
    let file_parts: HashSet<String> = parts_of(written).into_iter().collect();
    let mut scored: Vec<(usize, &String)> = Vec::new();
    for path in &paths {
        let lower = path.to_lowercase();
        let (dirs, name) = lower.rsplit_once('/').unwrap_or(("", lower.as_str()));
        let name_chars: Vec<char> = name.chars().collect();
        let named = if name == file {
            100
        } else if edits(&file_chars, &name_chars, MAX_EDITS).is_some() {
            60
        } else {
            let (_, original) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
            let shared = parts_of(original)
                .iter()
                .filter(|part| file_parts.contains(*part))
                .count();
            // The extension alone is shared by every file of the language.
            if shared >= 2 { shared * 10 } else { 0 }
        };
        if named == 0 {
            continue;
        }
        let shared_folders = dirs.split('/').filter(|dir| folders.contains(dir)).count();
        scored.push((named + shared_folders * 5, path));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    Ok(PathGuess::Closest(
        scored
            .into_iter()
            .take(PATHS_SHOWN)
            .map(|(_, path)| path.clone())
            .collect(),
    ))
}
