//! The answer renderer: layout, tier caps and the cut order.

use carvestone_engine::answer::{Answer, Level, Memory, PathItem, render, render_at};
use carvestone_engine::tiers::tokens;

const HEADINGS: [&str; 6] = [
    "## Rules",
    "## Path, top first",
    "## Memory, oldest first",
    "## Gaps",
    "## Left out",
    "## Next",
];

fn item(level: Level, id: &str, status: Option<&str>, code: bool) -> PathItem {
    PathItem {
        level,
        id: id.to_string(),
        purpose: format!("purpose of {id}"),
        status: status.map(str::to_string),
        excerpt: (1..=3).map(|n| format!("excerpt {id} line {n}")).collect(),
        outline: if code {
            (0..60)
                .map(|n| format!("{:<100}", format!("fn {id}_outline_{n:02}")))
                .collect()
        } else {
            Vec::new()
        },
    }
}

fn memory(n: usize) -> Memory {
    Memory {
        id: format!("mem-{n:02}"),
        // Mixed order, with a few equal dates to hold the stable sort.
        date: format!("2026-{:02}-{:02}", 1 + (n % 5) * 2, 1 + n % 5),
        category: ["decision", "gotcha", "fact"][n % 3].to_string(),
        text: format!("fact number {n}"),
        extras: Some(format!("extras-of mem-{n:02} | about: crates/x.rs")),
    }
}

/// Twelve path items over six levels (no product, no decision), best first.
fn path() -> Vec<PathItem> {
    vec![
        item(Level::Feature, "docs/feat-1", Some("draft"), false),
        item(Level::Spec, "plans/spec-1", None, false),
        item(Level::Work, "CS-1", Some("in-progress"), false),
        item(Level::Arch, "arch/a-1", None, false),
        item(Level::Business, "docs/biz-1", None, false),
        item(Level::Code, "crates/c-1.rs", None, true),
        item(Level::Feature, "docs/feat-2", None, false),
        item(Level::Work, "CS-2", Some("todo"), false),
        item(Level::Spec, "plans/spec-2", Some("draft"), false),
        item(Level::Arch, "arch/a-2", None, false),
        item(Level::Code, "crates/c-2.rs", None, true),
        item(Level::Work, "CS-3", None, false),
    ]
}

/// Ids of the path items that are not the best of their level.
const NOT_BEST: [&str; 6] = [
    "docs/feat-2",
    "CS-2",
    "plans/spec-2",
    "arch/a-2",
    "crates/c-2.rs",
    "CS-3",
];

fn fixture() -> Answer {
    Answer {
        command: "context".to_string(),
        question: "how is agent memory stored".to_string(),
        store: "carvestone".to_string(),
        date: "2026-11-28".to_string(),
        found: 40,
        rules: (1..=4).map(|n| format!("rule {n}: keep it plain")).collect(),
        path: path(),
        memory: (0..16).map(memory).collect(),
        episodes: (1..=3)
            .map(|n| format!("episode {n}: {}", "word ".repeat(800)))
            .collect(),
        gaps: vec!["no caller found for stone context".to_string()],
        next: vec![
            "stone get docs/feat-1".to_string(),
            "stone context \"how is agent memory stored\" --budget 2000".to_string(),
            "stone get CS-1".to_string(),
        ],
    }
}

fn heading_positions(text: &str) -> Vec<usize> {
    HEADINGS
        .iter()
        .map(|heading| {
            text.find(&format!("\n{heading}\n"))
                .unwrap_or_else(|| panic!("no {heading} in:\n{text}"))
        })
        .collect()
}

/// The lines of the block under `heading`.
fn block<'a>(text: &'a str, heading: &str) -> Vec<&'a str> {
    text.split("\n\n")
        .find(|block| block.starts_with(&format!("{heading}\n")))
        .map(|block| block.lines().skip(1).collect())
        .unwrap_or_default()
}

#[test]
fn an_answer_prints_its_sections_in_order_at_each_tier() {
    let expected_500 = "\
        # context: \"how is agent memory stored\"\n\
        store: carvestone | as of: 2026-11-28 | budget: 500 | shown: 11 of 40 items\n\
        \n\
        ## Rules\n\
        - rule 1: keep it plain\n\
        - rule 2: keep it plain\n\
        - rule 3: keep it plain\n\
        \n\
        ## Path, top first\n\
        - business: docs/biz-1 - purpose of docs/biz-1\n\
        - feature: docs/feat-1 - purpose of docs/feat-1 [draft]\n\
        - feature: docs/feat-2 - purpose of docs/feat-2\n\
        - spec: plans/spec-1 - purpose of plans/spec-1\n\
        - arch: arch/a-1 - purpose of arch/a-1\n\
        - work: CS-1 - purpose of CS-1 [in-progress]\n\
        - work: CS-2 - purpose of CS-2 [todo]\n\
        - code: crates/c-1.rs - purpose of crates/c-1.rs\n\
        \n\
        ## Memory, oldest first\n\
        - [mem-00] 2026-01-01 decision: fact number 0\n\
        - [mem-01] 2026-03-02 gotcha: fact number 1\n\
        - [mem-02] 2026-05-03 fact: fact number 2\n\
        \n\
        ## Gaps\n\
        - no product item\n\
        - no decision item\n\
        - no caller found for stone context\n\
        \n\
        ## Left out\n\
        - 33 items, about 6700 tokens: 1 rule, 1 code outline, 3 episodes, 3 memory extras, 8 excerpts, 13 memories, 1 spec item, 1 arch item, 1 work item, 1 code item\n\
        \n\
        ## Next\n\
        - stone get docs/feat-1\n\
        - stone context \"how is agent memory stored\" --budget 2000\n\
    ";
    assert_eq!(render(&fixture(), Some(500)), expected_500);

    // Memories print oldest first, equal dates in rank order.
    let text = render(&fixture(), Some(8000));
    let order: Vec<(&str, &str)> = block(&text, "## Memory, oldest first")
        .into_iter()
        .filter_map(|line| line.strip_prefix("- [mem-"))
        .map(|rest| (&rest[4..14], &rest[..2]))
        .collect();
    assert_eq!(order.len(), 15);
    assert!(order.windows(2).all(|w| w[0] <= w[1]), "{order:?}");
    assert_eq!(order[0], ("2026-01-01", "00"));

    for budget in [Some(2000), Some(8000), None] {
        let text = render(&fixture(), budget);
        let positions = heading_positions(&text);
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{budget:?}:\n{text}");
        assert_eq!(block(&text, "## Next").len(), 2, "{budget:?}");
        assert!(text.ends_with("--budget 2000\n"), "{budget:?}:\n{text}");
        assert!(text.rfind("## Next").unwrap() > text.rfind("## Left out").unwrap());
    }
    let default = render(&fixture(), None);
    assert_eq!(default, render(&fixture(), Some(1000)));
    assert_eq!(default.lines().nth(1).map(|l| l.contains("budget: 1000")), Some(true));
}

#[test]
fn the_never_cut_set_survives_at_500() {
    for budget in [500, 50] {
        let text = render(&fixture(), Some(budget));
        assert!(
            text.starts_with(
                "# context: \"how is agent memory stored\"\nstore: carvestone | as of: 2026-11-28 | budget:"
            )
        );
        let rules = block(&text, "## Rules");
        assert_eq!(
            rules,
            [
                "- rule 1: keep it plain",
                "- rule 2: keep it plain",
                "- rule 3: keep it plain"
            ]
        );
        for best in [
            "- business: docs/biz-1 - ",
            "- feature: docs/feat-1 - ",
            "- spec: plans/spec-1 - ",
            "- arch: arch/a-1 - ",
            "- work: CS-1 - ",
            "- code: crates/c-1.rs - ",
        ] {
            assert!(text.lines().any(|l| l.starts_with(best)), "{budget}: {best}\n{text}");
        }
        let gaps = block(&text, "## Gaps");
        assert_eq!(
            gaps,
            [
                "- no product item",
                "- no decision item",
                "- no caller found for stone context"
            ]
        );
        assert_eq!(block(&text, "## Left out").len(), 1, "{budget}");
        assert_eq!(
            block(&text, "## Next"),
            [
                "- stone get docs/feat-1",
                "- stone context \"how is agent memory stored\" --budget 2000"
            ]
        );
    }

    // A quote in the question is escaped.
    let mut answer = fixture();
    answer.question = "what is \"memory\"".to_string();
    let text = render(&answer, Some(500));
    assert_eq!(text.lines().next(), Some("# context: \"what is \\\"memory\\\"\""));
}

/// How many lines of each cut stage a text holds, in cut order: outlines, episodes, extras,
/// excerpts, memories, path items that are not the best of their level.
fn stage_counts(text: &str) -> [usize; 6] {
    let count = |on: &dyn Fn(&str) -> bool| text.lines().filter(|l| on(l)).count();
    [
        count(&|l| l.contains("_outline_")),
        count(&|l| l.starts_with("- episode ")),
        count(&|l| l.contains("extras-of ")),
        count(&|l| l.contains(" excerpt ") || l.starts_with("  excerpt ")),
        count(&|l| l.starts_with("- [mem-")),
        count(&|l| {
            NOT_BEST
                .iter()
                .any(|id| l.contains(&format!(": {id} - ")) && l.starts_with("- "))
        }),
    ]
}

#[test]
fn cuts_follow_the_degradation_order() {
    let whole = render_at(&fixture(), 8000, 20000);
    let base = stage_counts(&whole);
    assert_eq!(base, [120, 2, 15, 36, 15, 6], "{whole}");
    // Only the 8000 caps dropped anything: the 16th memory (with its extras) and the 3rd episode.
    let left = block(&whole, "## Left out");
    assert_eq!(left.len(), 1);
    assert!(left[0].starts_with("- 2 items, about "), "{left:?}");
    assert!(left[0].ends_with(" tokens: 1 episode, 1 memory"), "{left:?}");

    let mut stages_cut = [false; 6];
    for budget in (0..=20000).step_by(100) {
        let counts = stage_counts(&render_at(&fixture(), 8000, budget));
        for stage in 0..6 {
            if counts[stage] < base[stage] {
                stages_cut[stage] = true;
                assert!(
                    counts[..stage].iter().all(|n| *n == 0),
                    "budget {budget}: stage {stage} lost lines while an earlier one is left: {counts:?}"
                );
            }
        }
    }
    assert_eq!(stages_cut, [true; 6]);
    assert_eq!(stage_counts(&render_at(&fixture(), 8000, 0)), [0, 0, 0, 0, 0, 0]);
}

#[test]
fn an_empty_memory_section_is_omitted() {
    let mut answer = fixture();
    answer.memory.clear();
    answer.episodes.clear();
    for tier in [500, 2000, 8000] {
        let text = render_at(&answer, tier, tier);
        assert!(!text.contains("## Memory"), "{tier}:\n{text}");
        assert!(text.contains("## Gaps\n"), "{tier}");
    }

    let mut full = fixture();
    full.path = Level::ALL
        .into_iter()
        .map(|level| item(level, &format!("id-{}", level.as_str()), None, false))
        .collect();
    full.gaps.clear();
    full.found = 8;
    let text = render(&full, Some(2000));
    assert_eq!(block(&text, "## Gaps"), ["- none"]);
}

#[test]
fn token_cost_stays_within_the_budget() {
    for budget in (500..=20000).step_by(250) {
        let text = render(&fixture(), Some(budget));
        assert!(tokens(&text) <= budget, "{budget}: {} tokens", tokens(&text));
        assert!(!text.contains("(over budget)"), "{budget}");
    }

    for budget in [500, 1000, 2000, 8000] {
        let text = render(&fixture(), Some(budget));
        assert!(tokens(&text) <= budget, "{budget}: {} tokens", tokens(&text));
    }

    // Nothing but the never-cut set is left, so the budget only shows in line 2.
    let (tiny, one) = (render(&fixture(), Some(50)), render(&fixture(), Some(1)));
    assert_eq!(tiny.replace("budget: 50 ", "budget: 1 "), one);
    assert!(
        tiny.lines().nth(1).unwrap().contains("budget: 50 (over budget) |"),
        "{tiny}"
    );
    assert!(!tiny.contains("## Memory"));
    assert_eq!(tiny.lines().filter(|l| l.contains(" - purpose of ")).count(), 6);
}
