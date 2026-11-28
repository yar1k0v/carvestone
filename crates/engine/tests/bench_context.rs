//! Plain-question benchmark: for each question in `bench/questions/carvestone.yml` it asks every
//! answerer, then reports recall at 10, mean reciprocal rank, mean tokens and recall per level.
//!
//! Each question lists the items a top-down answer must include, tagged with a level from
//! business down to code. An expected item counts as found when the answerer returns it. Only
//! `search` answers today; later tasks add `brief` climbs and `context` as rows in [`ANSWERERS`].
//!
//! The test fails only when the file does not parse, holds fewer than 20 questions, or names an
//! item or code path that does not exist. There is no recall gate yet.
//!
//! Run with `cargo test -p carvestone-engine --test bench_context -- --nocapture` to see the numbers.
#![allow(clippy::print_stdout)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use carvestone_engine::Repo;
use carvestone_engine::resolve::Snapshot;
use carvestone_engine::search::{SearchQuery, search};
use serde::Deserialize;

const LEVELS: [&str; 8] = [
    "business", "product", "feature", "spec", "decision", "arch", "work", "code",
];
const KINDS: [&str; 3] = ["feature", "how", "why"];
const TOP: usize = 10;
const MIN_QUESTIONS: usize = 20;

#[derive(Debug, Deserialize)]
struct Question {
    q: String,
    kind: String,
    expect: Vec<Expect>,
}

#[derive(Debug, Deserialize)]
struct Expect {
    id: String,
    level: String,
}

/// What an answerer returns for one question: distinct items in rank order and what they cost.
/// A store item is its entry id, a code hit is its path relative to the repository root.
struct Answer {
    items: Vec<String>,
    tokens: usize,
}

type Answerer = fn(&Repo, &Snapshot, &str) -> Answer;

/// Named answerers, one table row each in `bench/questions/results.md`.
const ANSWERERS: [(&str, Answerer); 1] = [("search", by_search)];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn questions() -> Vec<Question> {
    let path = root().join("bench").join("questions").join("carvestone.yml");
    let text = fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    serde_norway::from_str(&text).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// The entry id an item input names, or the input itself when the store has no such item.
fn entry_id(snap: &Snapshot, input: &str) -> String {
    snap.resolve(input)
        .map_or_else(|_| input.to_string(), |(entry, _)| entry.id.as_str().to_string())
}

fn by_search(repo: &Repo, snap: &Snapshot, question: &str) -> Answer {
    let result = search(
        repo,
        &SearchQuery {
            text: question.to_string(),
            limit: TOP,
            ..SearchQuery::default()
        },
    )
    .unwrap_or_else(|err| panic!("search {question:?}: {err}"));
    let mut items: Vec<String> = Vec::new();
    for hit in &result.hits {
        // Search symbol hits carry no exactness (only `code uses` hits do), so the kind tells them apart.
        let item = if hit.kind == "symbol" || hit.exactness.is_some() {
            hit.path.replace('\\', "/")
        } else {
            entry_id(snap, &hit.id)
        };
        if !items.contains(&item) {
            items.push(item);
        }
    }
    let tokens = result.hits.iter().map(|hit| hit.cost()).sum();
    Answer { items, tokens }
}

/// Whether `item` answers the expectation: the same store item (an `#anchor` names a
/// section of it, the item is what counts), or for level code the same path with any `#Symbol` removed.
fn matches(snap: &Snapshot, expect: &Expect, item: &str) -> bool {
    if expect.level == "code" {
        item == expect.id.split_once('#').map_or(expect.id.as_str(), |(path, _)| path)
    } else {
        item == entry_id(snap, &expect.id)
    }
}

#[derive(Default)]
struct Totals {
    expected: usize,
    found: usize,
    reciprocal: f64,
    tokens: usize,
    questions: usize,
    levels: BTreeMap<&'static str, (usize, usize)>,
}

impl Totals {
    fn recall(&self) -> f64 {
        self.found as f64 / self.expected.max(1) as f64
    }
    fn mrr(&self) -> f64 {
        self.reciprocal / self.questions.max(1) as f64
    }
    fn mean_tokens(&self) -> f64 {
        self.tokens as f64 / self.questions.max(1) as f64
    }
    fn level_recall(&self, level: &str) -> Option<f64> {
        self.levels
            .get(level)
            .map(|(found, expected)| *found as f64 / (*expected).max(1) as f64)
    }
}

fn run(name: &str, answer: Answerer, repo: &Repo, snap: &Snapshot, questions: &[Question]) -> Totals {
    let mut totals = Totals::default();
    for (n, q) in questions.iter().enumerate() {
        let got = answer(repo, snap, &q.q);
        let mut found = 0;
        let mut first: Option<usize> = None;
        let mut misses: Vec<&str> = Vec::new();
        for expect in &q.expect {
            let level = LEVELS.iter().find(|l| **l == expect.level).unwrap();
            let at = got.items.iter().position(|item| matches(snap, expect, item));
            let entry = totals.levels.entry(level).or_default();
            entry.1 += 1;
            match at {
                Some(rank) => {
                    found += 1;
                    entry.0 += 1;
                    first = Some(first.map_or(rank + 1, |f| f.min(rank + 1)));
                }
                None => misses.push(&expect.id),
            }
        }
        totals.expected += q.expect.len();
        totals.found += found;
        totals.reciprocal += first.map_or(0.0, |rank| 1.0 / rank as f64);
        totals.tokens += got.tokens;
        totals.questions += 1;
        println!(
            "{name} Q{:02} [{}] found {found}/{}  first {}  tokens {}  misses {misses:?}",
            n + 1,
            q.kind,
            q.expect.len(),
            first.map_or("-".to_string(), |r| r.to_string()),
            got.tokens
        );
    }
    totals
}

#[test]
fn plain_questions_recall() {
    let questions = questions();
    assert!(
        questions.len() >= MIN_QUESTIONS,
        "only {} questions, want at least {MIN_QUESTIONS}",
        questions.len()
    );
    let repo = Repo::open(&root()).unwrap();
    let snap = repo.snapshot().unwrap();

    let mut bad = Vec::new();
    for q in &questions {
        if !KINDS.contains(&q.kind.as_str()) {
            bad.push(format!("{:?}: unknown kind {}", q.q, q.kind));
        }
        if q.expect.is_empty() {
            bad.push(format!("{:?}: nothing expected", q.q));
        }
        for expect in &q.expect {
            if !LEVELS.contains(&expect.level.as_str()) {
                bad.push(format!("{}: unknown level {}", expect.id, expect.level));
            } else if expect.level == "code" {
                let path = expect.id.split_once('#').map_or(expect.id.as_str(), |(path, _)| path);
                if !root().join(path).is_file() {
                    bad.push(format!("{}: no such file", expect.id));
                }
            } else if snap.resolve(&expect.id).is_err() {
                bad.push(format!("{}: no such item", expect.id));
            }
        }
    }
    assert!(bad.is_empty(), "bad expectations:\n{}", bad.join("\n"));

    for (name, answer) in ANSWERERS {
        let t = run(name, answer, &repo, &snap, &questions);
        let levels: Vec<String> = LEVELS
            .iter()
            .filter_map(|l| t.level_recall(l).map(|r| format!("{l} {r:.2}")))
            .collect();
        println!(
            "{name}: {} questions, {}/{} expected found  recall@{TOP} {:.2}  MRR {:.2}  mean tokens {:.0}",
            t.questions,
            t.found,
            t.expected,
            t.recall(),
            t.mrr(),
            t.mean_tokens()
        );
        println!("{name}: per level  {}", levels.join("  "));
    }
}
