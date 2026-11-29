//! Drill benchmark (CS-320): can an agent reach the item a question is about in at most
//! [`MAX_STEPS`] commands, starting from the map and following only the drill commands it prints?
//!
//! The agent is a fixed rule, not a model, so the run is the same every time. Step 1 is what
//! `stone map --tree` prints at its default budget, with the prefetched brief. Each later step
//! runs `stone brief <id>` for the candidate whose line shares the most question words with the
//! question and was not opened yet. A candidate is an id a line names: a drill command on a map
//! line, or an id at the start of a brief line. A question is reached at the step whose output is
//! the brief of the expected item, or at step 1 when the prefetch is that brief.
//!
//! The test fails when the questions do not parse, name an item that does not exist, or when fewer
//! than [`MIN_REACHED`] questions are reached in [`MAX_STEPS`] steps. Run with
//! `cargo test -p carvestone-engine --test bench_drill -- --nocapture` to see each path.
#![allow(clippy::print_stdout)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use carvestone_engine::Repo;
use carvestone_engine::brief::{DEFAULT_BUDGET, brief};
use carvestone_engine::prefetch::PREFETCH_BUDGET;
use carvestone_engine::project_tree::render_tree;
use carvestone_engine::tiers;
use serde::Deserialize;

/// Commands an agent may run to reach the answer, the map included.
const MAX_STEPS: usize = 3;
/// Questions that must be reached in [`MAX_STEPS`]: the first run's 9 of 12, so a change that loses
/// one fails. Milestones and done tasks under a feature miss while the 600-token tree has no room
/// for work lines (CS-320 notes).
const MIN_REACHED: usize = 9;
/// The map budget of `stone map --tree` without --budget.
const MAP_BUDGET: usize = 600;
/// Function words, which say nothing about which line to open.
const STOP: [&str; 20] = [
    "which", "where", "what", "that", "with", "from", "this", "into", "before", "after", "does", "the", "and", "are",
    "for", "how", "its", "was", "who", "one",
];

#[derive(Debug, Deserialize)]
struct Question {
    q: String,
    expect: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Lowercase words of three letters or more, without the stop words.
fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.len() >= 3 && !STOP.contains(&w.as_str()))
        .map(|w| w.trim_end_matches('s').to_string())
        .collect()
}

/// Whether `token` reads as a store id: `CS-12`, `M-3`, `ADR-4` or a path id like `docs/x`.
fn is_id(token: &str) -> bool {
    let numbered = token.split_once('-').is_some_and(|(prefix, n)| {
        !prefix.is_empty()
            && prefix.chars().all(|c| c.is_ascii_uppercase())
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
    });
    let path = ["docs/", "arch/", "plans/"].iter().any(|p| token.starts_with(p));
    numbered || path
}

/// (id, line) for each id a line names: after `stone brief `, or as the first word of the line.
fn candidates(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut ids: Vec<String> = Vec::new();
        for (at, _) in line.match_indices("stone brief ") {
            let rest = &line[at + "stone brief ".len()..];
            let id: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '`').collect();
            ids.push(id);
        }
        if let Some(first) = line.split_whitespace().next() {
            let first = first.trim_matches(|c: char| c == '[' || c == ']' || c == ',' || c == ':');
            if is_id(first) {
                ids.push(first.to_string());
            }
        }
        for id in ids.into_iter().filter(|id| is_id(id) && id != "<id>") {
            out.push((id, line.to_string()));
        }
    }
    out
}

fn brief_text(repo: &Repo, id: &str) -> String {
    match brief(repo, id) {
        Ok(found) => tiers::fit(&found.parts, Some(DEFAULT_BUDGET)).text,
        Err(err) => format!("error: {err}"),
    }
}

/// The steps to reach `expect`, with the ids opened on the way and the tokens read.
fn drill(repo: &Repo, start: &str, prefetched: Option<&str>, q: &Question) -> (Option<usize>, Vec<String>, usize) {
    let wanted = words(&q.q);
    let mut opened: Vec<String> = Vec::new();
    let mut seen: Vec<(String, String)> = candidates(start);
    let mut tokens = tiers::tokens(start);
    if prefetched == Some(q.expect.as_str()) {
        return (Some(1), opened, tokens);
    }
    for step in 2..=MAX_STEPS {
        let best = seen
            .iter()
            .filter(|(id, _)| !opened.contains(id))
            .map(|(id, line)| (words(line).intersection(&wanted).count(), id.clone()))
            .filter(|(score, _)| *score > 0)
            .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
        let Some((_, id)) = best else { break };
        let text = brief_text(repo, &id);
        tokens += tiers::tokens(&text);
        opened.push(id.clone());
        if id == q.expect {
            return (Some(step), opened, tokens);
        }
        seen.extend(candidates(&text));
    }
    (None, opened, tokens)
}

#[test]
fn an_agent_reaches_each_answer_in_three_steps() {
    let path = root().join("bench/questions/drill.yml");
    let text = fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    let questions: Vec<Question> = serde_norway::from_str(&text).unwrap_or_else(|err| panic!("{err}"));
    assert!(questions.len() >= 10, "the set holds too few questions");

    let repo = Repo::open(&root()).unwrap();
    let snapshot = repo.snapshot().unwrap();
    for q in &questions {
        assert!(snapshot.resolve(&q.expect).is_ok(), "{} names no item", q.expect);
    }

    let mut start = render_tree(&repo.project_tree().unwrap(), MAP_BUDGET);
    let prefetch = repo.prefetch(PREFETCH_BUDGET).unwrap();
    if let Some(found) = &prefetch {
        start.push_str(&found.text);
    }
    let prefetched = prefetch.as_ref().map(|found| found.id.as_str());

    let mut missed = Vec::new();
    let mut reached = 0;
    let mut total_tokens = 0;
    for q in &questions {
        let (steps, path, tokens) = drill(&repo, &start, prefetched, q);
        total_tokens += tokens;
        match steps {
            Some(n) => {
                reached += 1;
                println!("{n} steps  {tokens:>5} tokens  {}  via {}", q.expect, path.join(" > "));
            }
            None => {
                println!("missed   {tokens:>5} tokens  {}  tried {}", q.expect, path.join(" > "));
                missed.push(q.expect.clone());
            }
        }
    }
    println!(
        "drill: {reached}/{} reached in at most {MAX_STEPS} steps, mean {} tokens",
        questions.len(),
        total_tokens / questions.len()
    );
    assert!(
        reached >= MIN_REACHED,
        "only {reached} reached in {MAX_STEPS} steps (at least {MIN_REACHED}); missed {missed:?}"
    );
}
