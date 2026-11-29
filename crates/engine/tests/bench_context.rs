//! Plain-question benchmark: for each question set in [`SETS`] it asks every answerer, then reports
//! recall at 10, mean reciprocal rank, mean tokens, recall per level, how many absence questions
//! were answered right, and what one point of recall is worth in items.
//!
//! Each question lists the items a top-down answer must include, tagged with a level from
//! business down to code. An expected item counts as found when the answerer returns it. An
//! absence question lists the levels that must have no hit in the top ten. Three answerers run:
//! `search` (its top ten hits), `search@500` (hits up to about the tokens a context answer spends)
//! and `context` (the path items the route map shows at the default budget, not those it leaves
//! out); later tasks add more as rows in [`ANSWERERS`].
//!
//! The sets, who wrote them, how done tasks count and the held-out rule are in
//! `bench/questions/README.md`. A held-out set prints totals only, so nobody tunes to it.
//!
//! The test fails only when a file does not parse, holds too few questions, or names an item or
//! code path that does not exist in its store. There is no recall gate yet.
//!
//! Run with `cargo test -p carvestone-engine --test bench_context -- --nocapture` to see the numbers.
#![allow(clippy::print_stdout)]

#[path = "it/common/mod.rs"]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use carvestone_core::{DocKind, ItemType};
use carvestone_engine::answer::{self, Level};
use carvestone_engine::context::context;
use carvestone_engine::resolve::Snapshot;
use carvestone_engine::search::{SearchQuery, search};
use carvestone_engine::tiers;
use carvestone_engine::{Repo, Severity};
use common::Tmp;
use serde::Deserialize;

const LEVELS: [&str; 8] = [
    "business", "product", "feature", "spec", "decision", "arch", "work", "code",
];
const KINDS: [&str; 4] = ["feature", "how", "why", "absence"];
/// The kind of a question whose right answer is that these levels do not exist.
const ABSENCE: &str = "absence";
const TOP: usize = 10;
/// A change counts when it moves this many expected items (see the README, section Noise).
const NOISE_ITEMS: usize = 3;

#[derive(Debug, Deserialize)]
struct Question {
    q: String,
    kind: String,
    /// Items a top-down answer must include; empty for an absence question.
    #[serde(default)]
    expect: Vec<Expect>,
    /// Levels that must have no hit in the top ten; only for an absence question.
    #[serde(default)]
    absent: Vec<String>,
}

impl Question {
    fn is_absence(&self) -> bool {
        self.kind == ABSENCE
    }
}

#[derive(Debug, Deserialize)]
struct Expect {
    id: String,
    level: String,
}

/// Where the items of a set live.
enum Store {
    /// This repository's own store.
    Carvestone,
    /// A made-up store under the given folder (relative to the root): its stone/ and src/ are copied
    /// to a temp repo for the run.
    Fixture(&'static str),
}

/// One file of questions, the store it is asked of and how it is scored.
struct Set {
    name: &'static str,
    /// Relative to the repository root.
    file: &'static str,
    store: Store,
    /// Fewest scored (not absence) questions the file must hold.
    min: usize,
    /// Print totals only, so nobody tunes to it.
    heldout: bool,
    /// Score the set only once this item is done; until then it is parsed and checked.
    after: Option<&'static str>,
}

const SETS: [Set; 4] = [
    Set {
        name: "carvestone",
        file: "bench/questions/carvestone.yml",
        store: Store::Carvestone,
        min: 20,
        heldout: false,
        after: None,
    },
    Set {
        name: "carvestone-heldout",
        file: "bench/questions/carvestone-heldout.yml",
        store: Store::Carvestone,
        min: 15,
        heldout: true,
        after: None,
    },
    Set {
        name: "carvestone-after-m23",
        file: "bench/questions/carvestone-after-m23.yml",
        store: Store::Carvestone,
        min: 2,
        heldout: false,
        after: Some("M-23"),
    },
    Set {
        name: "pedalpoint",
        file: "bench/questions/pedalpoint/questions.yml",
        store: Store::Fixture("bench/questions/pedalpoint"),
        min: 15,
        heldout: false,
        after: None,
    },
];

/// What an answerer returns for one question: distinct items in rank order and what they cost.
/// A store item is its entry id, a code hit is its path relative to the repository root. Each
/// carries its level, or none when it has no level (a reference, a doc without one).
struct Answer {
    items: Vec<(String, Option<&'static str>)>,
    tokens: usize,
}

type Answerer = fn(&Repo, &Snapshot, &str) -> Answer;

/// Named answerers, one table row each in `bench/questions/results.md`.
const ANSWERERS: [(&str, Answerer); 3] = [
    ("search", by_search),
    ("search@500", by_search_matched),
    ("context", by_context),
];
/// The token budget of the matched search row: about the mean tokens of a context answer.
const MATCHED_TOKENS: usize = 500;
/// Hits the matched search may read before its budget stops it.
const MATCHED_LIMIT: usize = 40;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn questions(set: &Set) -> Vec<Question> {
    let path = root().join(set.file);
    let text = fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    serde_norway::from_str(&text).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// The entry id an item input names, or the input itself when the store has no such item.
fn entry_id(snap: &Snapshot, input: &str) -> String {
    snap.resolve(input)
        .map_or_else(|_| input.to_string(), |(entry, _)| entry.id.as_str().to_string())
}

/// The level of a hit: a code hit is `code`; a store item takes it from its type, and a doc from
/// its `level` field (hld and lld are the arch level). A reference, a doc without a level and an
/// unknown item have none. The same table is in the README, section Levels.
fn level_of(snap: &Snapshot, item: &str, code: bool) -> Option<&'static str> {
    if code {
        return Some("code");
    }
    let (entry, _) = snap.resolve(item).ok()?;
    let item = entry.item.as_ref()?;
    match item.item_type()? {
        ItemType::Decision => Some("decision"),
        ItemType::System | ItemType::Container | ItemType::Component => Some("arch"),
        ItemType::Task | ItemType::Milestone => Some("work"),
        ItemType::Document if item.doc_kind() == Some(DocKind::Plan) => Some("spec"),
        ItemType::Document if item.doc_kind() == Some(DocKind::Reference) => None,
        ItemType::Document => match item.fields.level.as_deref()? {
            "business" => Some("business"),
            "product" => Some("product"),
            "feature" => Some("feature"),
            "spec" => Some("spec"),
            "hld" | "lld" => Some("arch"),
            _ => None,
        },
        ItemType::Memory | ItemType::Attribute | ItemType::Template => None,
    }
}

fn by_search(repo: &Repo, snap: &Snapshot, question: &str) -> Answer {
    search_with(repo, snap, question, TOP, None)
}

/// Search with as many tokens as a context answer spends, so the two compare at one cost.
fn by_search_matched(repo: &Repo, snap: &Snapshot, question: &str) -> Answer {
    search_with(repo, snap, question, MATCHED_LIMIT, Some(MATCHED_TOKENS))
}

fn search_with(repo: &Repo, snap: &Snapshot, question: &str, limit: usize, budget: Option<usize>) -> Answer {
    let result = search(
        repo,
        &SearchQuery {
            text: question.to_string(),
            limit,
            budget,
            ..SearchQuery::default()
        },
    )
    .unwrap_or_else(|err| panic!("search {question:?}: {err}"));
    let mut items: Vec<(String, Option<&'static str>)> = Vec::new();
    for hit in &result.hits {
        // Search symbol hits carry no exactness (only `code uses` hits do), so the kind tells them apart.
        let code = hit.kind == "symbol" || hit.exactness.is_some();
        let item = if code {
            hit.path.replace('\\', "/")
        } else {
            entry_id(snap, &hit.id)
        };
        if !items.iter().any(|(seen, _)| *seen == item) {
            let level = level_of(snap, &item, code);
            items.push((item, level));
        }
    }
    let tokens = result.hits.iter().map(|hit| hit.cost()).sum();
    Answer { items, tokens }
}

/// The path items the answer shows at the default budget (not Left out), in rank order.
fn by_context(repo: &Repo, snap: &Snapshot, question: &str) -> Answer {
    let answer = context(repo, question).unwrap_or_else(|err| panic!("context {question:?}: {err}"));
    let text = answer::render(&answer, None);
    let shown: BTreeSet<&str> = text
        .split("\n\n")
        .filter_map(|block| block.strip_prefix("## Path, top first\n"))
        .flat_map(str::lines)
        .filter_map(|line| line.strip_prefix("- ")?.split(' ').nth(1))
        .collect();
    let mut items: Vec<(String, Option<&'static str>)> = Vec::new();
    for item in answer.path.iter().filter(|item| shown.contains(item.id.as_str())) {
        let (id, level) = if item.level == Level::Code {
            let path = item.id.split_once('#').map_or(item.id.as_str(), |(path, _)| path);
            (path.replace('\\', "/"), Some("code"))
        } else {
            let id = entry_id(snap, &item.id);
            let level = level_of(snap, &id, false);
            (id, level)
        };
        if !items.iter().any(|(seen, _)| *seen == id) {
            items.push((id, level));
        }
    }
    let tokens = tiers::tokens(&text);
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
    /// Scored questions: the absence ones are left out of recall, MRR and tokens.
    questions: usize,
    levels: BTreeMap<&'static str, (usize, usize)>,
    /// Absence questions answered right, and asked.
    absence: (usize, usize),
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

fn run(name: &str, set: &Set, answer: Answerer, repo: &Repo, snap: &Snapshot, questions: &[Question]) -> Totals {
    let mut totals = Totals::default();
    let (mut scored, mut absent) = (0, 0);
    for q in questions {
        let got = answer(repo, snap, &q.q);
        if q.is_absence() {
            absent += 1;
            totals.absence.1 += 1;
            let wrong = got
                .items
                .iter()
                .find(|(_, level)| level.is_some_and(|l| q.absent.iter().any(|a| a == l)));
            if wrong.is_none() {
                totals.absence.0 += 1;
            }
            if !set.heldout {
                let verdict = wrong.map_or("correct".to_string(), |(item, level)| {
                    format!("wrong: {item} at {}", level.unwrap_or("-"))
                });
                println!(
                    "{name} {} A{absent:02} [absence] absent [{}] {verdict}",
                    set.name,
                    q.absent.join(", ")
                );
            }
            continue;
        }
        scored += 1;
        let mut found = 0;
        let mut first: Option<usize> = None;
        let mut misses: Vec<&str> = Vec::new();
        for expect in &q.expect {
            let level = LEVELS.iter().find(|l| **l == expect.level).unwrap();
            let at = got.items.iter().position(|(item, _)| matches(snap, expect, item));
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
        if !set.heldout {
            println!(
                "{name} {} Q{scored:02} [{}] found {found}/{}  first {}  tokens {}  misses {misses:?}",
                set.name,
                q.kind,
                q.expect.len(),
                first.map_or("-".to_string(), |r| r.to_string()),
                got.tokens
            );
        }
    }
    totals
}

/// The repo a set is asked of. A fixture lives in a temp copy that is removed on drop.
struct Opened {
    repo: Repo,
    /// Where the code files of the expectations are checked on disk.
    code_root: PathBuf,
    _tmp: Option<Tmp>,
}

fn open(store: &Store) -> Opened {
    match store {
        Store::Carvestone => Opened {
            repo: Repo::open(&root()).unwrap(),
            code_root: root(),
            _tmp: None,
        },
        Store::Fixture(dir) => {
            let from = root().join(dir);
            let tmp = Tmp::new("bench-ctx-fixture");
            common::copy_dir(&from.join("stone"), &tmp.0.join("stone"));
            common::copy_dir(&from.join("src"), &tmp.0.join("src"));
            // The ownership check lists code files through git, so the copy is a repository with its files added.
            for args in [&["init", "-q"][..], &["-c", "core.autocrlf=false", "add", "-A"]] {
                let done = Command::new("git").args(args).current_dir(&tmp.0).status().unwrap();
                assert!(done.success(), "git {args:?} failed in the fixture copy");
            }
            Opened {
                repo: Repo::open(&tmp.0).unwrap(),
                code_root: from,
                _tmp: Some(tmp),
            }
        }
    }
}

/// Everything wrong with the questions of a set, one line each.
fn problems(set: &Set, questions: &[Question], snap: &Snapshot, code_root: &Path) -> Vec<String> {
    let mut bad = Vec::new();
    let scored = questions.iter().filter(|q| !q.is_absence()).count();
    if scored < set.min {
        bad.push(format!(
            "{}: only {scored} scored questions, want at least {}",
            set.name, set.min
        ));
    }
    for q in questions {
        if !KINDS.contains(&q.kind.as_str()) {
            bad.push(format!("{:?}: unknown kind {}", q.q, q.kind));
        }
        if q.is_absence() {
            if q.absent.is_empty() {
                bad.push(format!("{:?}: an absence question names no absent level", q.q));
            }
            if !q.expect.is_empty() {
                bad.push(format!("{:?}: an absence question expects nothing", q.q));
            }
            for level in &q.absent {
                if !LEVELS.contains(&level.as_str()) {
                    bad.push(format!("{:?}: unknown absent level {level}", q.q));
                }
            }
        } else {
            if q.expect.is_empty() {
                bad.push(format!("{:?}: nothing expected", q.q));
            }
            if !q.absent.is_empty() {
                bad.push(format!("{:?}: only an absence question has absent levels", q.q));
            }
        }
        for expect in &q.expect {
            if !LEVELS.contains(&expect.level.as_str()) {
                bad.push(format!("{}: unknown level {}", expect.id, expect.level));
            } else if expect.level == "code" {
                let path = expect.id.split_once('#').map_or(expect.id.as_str(), |(path, _)| path);
                if !code_root.join(path).is_file() {
                    bad.push(format!("{}: no such file", expect.id));
                }
            } else if snap.resolve(&expect.id).is_err() {
                bad.push(format!("{}: no such item", expect.id));
            } else if level_of(snap, &expect.id, false) != Some(expect.level.as_str()) {
                bad.push(format!("{}: is not level {}", expect.id, expect.level));
            }
        }
    }
    bad
}

/// A fixture must be a valid store and must hold every level but code, or absence questions
/// would be scored against a store that cannot answer them.
fn check_fixture(set: &Set, opened: &Opened, snap: &Snapshot) {
    let errors: Vec<String> = opened
        .repo
        .check()
        .unwrap()
        .into_iter()
        .filter(|p| p.severity == Severity::Error)
        .map(|p| format!("{}:{} {}: {}", p.path, p.line, p.rule, p.message))
        .collect();
    assert!(
        errors.is_empty(),
        "{}: the fixture store has errors:\n{}",
        set.name,
        errors.join("\n")
    );
    let seen: BTreeSet<&str> = snap
        .entries
        .iter()
        .filter_map(|entry| level_of(snap, entry.id.as_str(), false))
        .collect();
    for level in LEVELS.iter().filter(|l| **l != "code") {
        assert!(
            seen.contains(level),
            "{}: no item of the fixture has level {level}",
            set.name
        );
    }
}

/// Whether the item that gates a set is done.
fn is_done(snap: &Snapshot, id: &str) -> bool {
    snap.resolve(id)
        .ok()
        .and_then(|(entry, _)| entry.item.as_ref())
        .is_some_and(|item| item.fields.status.as_deref() == Some("done"))
}

fn print_totals(name: &str, set: &Set, t: &Totals) {
    let levels: Vec<String> = LEVELS
        .iter()
        .filter_map(|l| t.level_recall(l).map(|r| format!("{l} {r:.2}")))
        .collect();
    println!(
        "{name} {}: {} questions, {}/{} expected found  recall@{TOP} {:.2}  MRR {:.2}  mean tokens {:.0}",
        set.name,
        t.questions,
        t.found,
        t.expected,
        t.recall(),
        t.mrr(),
        t.mean_tokens()
    );
    println!("{name} {}: per level  {}", set.name, levels.join("  "));
    if t.absence.1 > 0 {
        println!("{name} {}: absence {}/{} correct", set.name, t.absence.0, t.absence.1);
    }
    let expected = t.expected.max(1) as f64;
    println!(
        "{name} {}: noise: one point of recall (0.01) = {:.1} items; one item = {:.1} points; a change counts when it moves {NOISE_ITEMS} or more items",
        set.name,
        expected / 100.0,
        100.0 / expected
    );
}

#[test]
fn plain_questions_recall() {
    let mut bad = Vec::new();
    let mut ready = Vec::new();
    for set in &SETS {
        let questions = questions(set);
        let opened = open(&set.store);
        let snap = opened.repo.snapshot().unwrap();
        if matches!(set.store, Store::Fixture(_)) {
            check_fixture(set, &opened, &snap);
        }
        bad.extend(problems(set, &questions, &snap, &opened.code_root));
        match set.after.filter(|id| !is_done(&snap, id)) {
            Some(id) => println!("{}: skipped until {id} is done", set.name),
            None => ready.push((set, questions, opened, snap)),
        }
    }
    assert!(bad.is_empty(), "bad questions:\n{}", bad.join("\n"));

    for (set, questions, opened, snap) in &ready {
        for (name, answer) in ANSWERERS {
            let t = run(name, set, answer, &opened.repo, snap, questions);
            print_totals(name, set, &t);
        }
    }
}
