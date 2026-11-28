//! The answer renderer: the best item of each level and the rules survive any budget.

use carvestone_engine::answer::{Answer, Level, Memory, PathItem, render};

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

#[test]
fn the_never_cut_set_survives_a_small_budget() {
    for budget in [500, 50] {
        let text = render(&fixture(), Some(budget));
        assert!(text.contains("rule 1: keep it plain"), "{budget}:\n{text}");
        for best in [
            "docs/biz-1",
            "docs/feat-1",
            "plans/spec-1",
            "arch/a-1",
            "CS-1",
            "crates/c-1.rs",
        ] {
            assert!(text.contains(best), "{budget}: {best} missing:\n{text}");
        }
    }
}
