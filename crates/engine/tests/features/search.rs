//! Search: finding sections by words, through the public `search` function.

use carvestone_engine::EngineError;
use carvestone_engine::edit::Edit;
use carvestone_engine::search::{Hit, SearchQuery, search};
use carvestone_engine::tiers::LeftOut;

use crate::support::Store;

const GUIDE: &str = "---\ntype: doc\ntitle: Guide\n---\n\nIntro text.\n\n## Install\n\nRun the installer with sudo.\n\n## Usage\n\nCall the tool daily.\n";

fn query(text: &str) -> SearchQuery {
    SearchQuery {
        text: text.into(),
        ..SearchQuery::default()
    }
}

fn ids(hits: &[Hit]) -> Vec<&str> {
    hits.iter().map(|hit| hit.id.as_str()).collect()
}

#[test]
fn a_word_finds_its_section_with_anchor_and_lines() {
    let store = Store::new();
    store.write("stone/docs/guide.md", GUIDE);
    let repo = store.repo();

    let found = search(&repo, &query("installer")).unwrap();
    assert_eq!(
        found.hits,
        [Hit {
            id: "docs/guide".into(),
            anchor: Some("install".into()),
            path: "stone/docs/guide.md".into(),
            lines: [8, 11],
            kind: "doc".into(),
            snippet: "Run the installer with sudo.".into(),
            exactness: None,
        }]
    );
    assert!(!found.truncated);
    assert_eq!(
        found.hits[0].line(),
        "docs/guide#install  L8-11  doc  Run the installer with sudo."
    );

    let found = search(&repo, &query("daily")).unwrap();
    assert_eq!(ids(&found.hits), ["docs/guide"]);
    assert_eq!(found.hits[0].anchor.as_deref(), Some("usage"));
    assert_eq!(found.hits[0].lines, [12, 14]);
}

#[test]
fn a_title_match_ranks_above_a_body_match() {
    let store = Store::new();
    // The body match sorts first by id, so only the rank can put the title match ahead.
    store.write(
        "stone/docs/alpha.md",
        "---\ntype: doc\ntitle: Notes\n---\n\n## Warm\n\nThe cache is cold.\n",
    );
    store.write("stone/docs/zeta.md", "---\ntype: doc\ntitle: Cache\n---\n");
    let repo = store.repo();

    let found = search(&repo, &query("cache")).unwrap();
    assert_eq!(ids(&found.hits), ["docs/zeta", "docs/alpha"]);
    assert_eq!(found.hits[0].anchor, None);
    assert_eq!(found.hits[1].anchor.as_deref(), Some("warm"));
}

#[test]
fn a_budget_limits_the_output_and_counts_what_it_left_out() {
    let store = Store::new();
    for n in 1..=4 {
        store.write(
            &format!("stone/docs/d{n}.md"),
            &format!("---\ntype: doc\ntitle: D{n}\n---\n\n## Part\n\nshared word here\n"),
        );
    }
    let repo = store.repo();

    // Each printed hit line is 41 chars, so 11 tokens: two fit in 25, a third does not.
    let all = search(&repo, &query("shared")).unwrap();
    assert_eq!(ids(&all.hits), ["docs/d1", "docs/d2", "docs/d3", "docs/d4"]);
    assert_eq!((all.truncated, all.omitted), (false, 0));
    assert_eq!(all.left_out, None);
    assert!(!all.uncounted);

    let two = search(
        &repo,
        &SearchQuery {
            budget: Some(25),
            ..query("shared")
        },
    )
    .unwrap();
    assert_eq!(ids(&two.hits), ["docs/d1", "docs/d2"]);
    assert_eq!((two.truncated, two.omitted), (true, 2));
    // Two lines of 41 chars joined by a newline: 83 chars, 21 tokens.
    let two_out = Some(LeftOut {
        name: "hits".into(),
        lines: 2,
        tokens: 21,
    });
    assert_eq!(two.left_out, two_out);
    assert!(!two.uncounted);

    let one = search(
        &repo,
        &SearchQuery {
            budget: Some(1),
            ..query("shared")
        },
    )
    .unwrap();
    assert_eq!(ids(&one.hits), ["docs/d1"]);
    assert_eq!((one.truncated, one.omitted), (true, 3));
    // Three lines of 41 chars and two newlines: 125 chars, 32 tokens.
    assert_eq!(
        one.left_out,
        Some(LeftOut {
            name: "hits".into(),
            lines: 3,
            tokens: 32,
        })
    );
    assert!(!one.uncounted);

    // The limit counts like the budget.
    let limited = search(
        &repo,
        &SearchQuery {
            limit: 2,
            ..query("shared")
        },
    )
    .unwrap();
    assert_eq!(ids(&limited.hits), ["docs/d1", "docs/d2"]);
    assert_eq!(limited.left_out, two_out);
    assert!(!limited.uncounted);
}

#[test]
fn an_edit_shows_in_the_next_search() {
    let store = Store::new();
    store.write("stone/docs/guide.md", GUIDE);
    let repo = store.repo();
    assert_eq!(ids(&search(&repo, &query("installer")).unwrap().hits), ["docs/guide"]);

    let rewrite = Edit {
        section: Some(("Install".into(), "Open the setup wizard.\n\nThen wait.".into())),
        ..Edit::default()
    };
    repo.edit("docs/guide", &rewrite, false).unwrap();
    assert!(search(&repo, &query("installer")).unwrap().hits.is_empty());
    let found = search(&repo, &query("wizard")).unwrap();
    assert_eq!(found.hits.len(), 1);
    assert_eq!(found.hits[0].anchor.as_deref(), Some("install"));
    // The edit adds a `generated:` line to the front matter, so the heading moves down one line.
    assert_eq!(found.hits[0].lines, [9, 14]);

    // A file changed outside stone shows too.
    store.write("stone/docs/guide.md", &GUIDE.replace("daily", "hourly"));
    assert!(search(&repo, &query("daily")).unwrap().hits.is_empty());
    assert_eq!(ids(&search(&repo, &query("hourly")).unwrap().hits), ["docs/guide"]);
}

#[test]
fn errors() {
    let store = Store::new();
    store.write("stone/docs/guide.md", GUIDE);
    let repo = store.repo();
    let from = |id: &str| SearchQuery {
        from: Some(id.into()),
        ..query("installer")
    };
    let cases: [(&str, EngineError, &str); 4] = [
        (
            "empty query",
            search(&repo, &query("")).unwrap_err(),
            "query has no words; give at least one search term",
        ),
        (
            "only punctuation",
            search(&repo, &query("?! --")).unwrap_err(),
            "query has no words; give at least one search term",
        ),
        (
            "unknown from",
            search(&repo, &from("CS-99")).unwrap_err(),
            "CS-99 not found",
        ),
        (
            "unknown doc as from",
            search(&repo, &from("docs/none")).unwrap_err(),
            "docs/none not found",
        ),
    ];
    for (what, err, want) in cases {
        assert!(err.to_string().contains(want), "{what}: {err}");
    }
}

#[test]
fn a_long_question_ranks_the_doc_above_the_task_note() {
    let store = Store::new();
    store.write(
        "stone/docs/overview.md",
        "---\ntype: doc\ntitle: Overview\n---\n\n## Who uses it\n\nTeams use stone to plan work and record decisions.\n",
    );
    // The note repeats the words, so its BM25 alone beats the doc's.
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: Note\nstatus: todo\n---\n\n## Notes\n\nUses stone: plan work, record decisions. \
         Stone uses plan work; record decisions in stone.\n",
    );
    let repo = store.repo();

    let found = search(&repo, &query("who uses stone to plan the work and record decisions")).unwrap();
    assert_eq!(ids(&found.hits), ["docs/overview", "tasks/CS-1"]);
    assert_eq!(found.hits[0].anchor.as_deref(), Some("who-uses-it"));
}

#[test]
fn stopwords_are_ignored() {
    let store = Store::new();
    store.write("stone/docs/guide.md", GUIDE);
    let repo = store.repo();

    let plain = search(&repo, &query("installer")).unwrap();
    let question = search(&repo, &query("what is the installer")).unwrap();
    assert_eq!(ids(&plain.hits), ["docs/guide"]);
    assert_eq!(question.hits, plain.hits);
    // A query of only stopwords still searches.
    assert!(search(&repo, &query("the of")).is_ok());
}

#[test]
fn identical_sections_collapse_to_one_hit() {
    let store = Store::new();
    for (name, body) in [
        ("a", "shared words here"),
        ("b", "shared words here"),
        ("c", "shared words elsewhere"),
    ] {
        store.write(
            &format!("stone/docs/{name}.md"),
            &format!("---\ntype: doc\ntitle: Notes\n---\n\n## Part\n\n{body}\n"),
        );
    }
    let repo = store.repo();

    let found = search(&repo, &query("shared")).unwrap();
    // Ties sort by id, so the copy in docs/a is the one kept.
    assert_eq!(ids(&found.hits), ["docs/a", "docs/c"]);
    assert_eq!((found.truncated, found.omitted), (false, 0));
}

#[test]
fn stale_items_rank_below_current_ones() {
    let store = Store::new();
    // Each stale item sorts first by id, so only the factor can put the current one ahead.
    store.write(
        "stone/docs/a-old.md",
        "---\ntype: doc\ntitle: Old\nstatus: deprecated\n---\n\n## Part\n\nThe cache is cold.\n",
    );
    store.write(
        "stone/docs/b-new.md",
        "---\ntype: doc\ntitle: New\nstatus: stable\n---\n\n## Part\n\nThe cache is warm.\n",
    );
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: One\nstatus: done\n---\n\n## Notes\n\nThe cache is cold.\n",
    );
    store.write(
        "stone/tasks/CS-2.md",
        "---\ntype: task\ntitle: Two\nstatus: todo\n---\n\n## Notes\n\nThe cache is warm.\n",
    );
    let repo = store.repo();

    let found = search(&repo, &query("cache")).unwrap();
    let got = ids(&found.hits);
    let at = |id: &str| {
        got.iter()
            .position(|g| *g == id)
            .unwrap_or_else(|| panic!("{id} in {got:?}"))
    };
    assert!(at("docs/b-new") < at("docs/a-old"), "{got:?}");
    assert!(at("tasks/CS-2") < at("tasks/CS-1"), "{got:?}");
}

#[test]
fn short_queries_keep_every_word() {
    let store = Store::new();
    for (name, body) in [("one", "alpha"), ("three", "alpha beta gamma"), ("two", "alpha beta")] {
        store.write(
            &format!("stone/docs/{name}.md"),
            &format!("---\ntype: doc\ntitle: Doc\n---\n\n## Part\n\n{body}\n"),
        );
    }
    let repo = store.repo();

    assert_eq!(
        ids(&search(&repo, &query("alpha beta gamma")).unwrap().hits),
        ["docs/three"]
    );
    // No section holds both words, so any word matches.
    let fallback = search(&repo, &query("alpha zeta")).unwrap();
    let mut alpha = ids(&fallback.hits);
    alpha.sort_unstable();
    assert_eq!(alpha, ["docs/one", "docs/three", "docs/two"]);
    // Four words: any word matches, and covering more of them ranks first.
    let long = search(&repo, &query("alpha beta gamma delta")).unwrap();
    assert_eq!(ids(&long.hits).len(), 3);
    assert_eq!(long.hits[0].id, "docs/three");
}

#[test]
fn a_long_query_ranks_the_section_covering_more_words_first() {
    let store = Store::new();
    // BM25 alone ranks the short section that repeats two words first (gamma and delta are in
    // many sections), so only the coverage bonus can put the section with all four ahead.
    store.write(
        "stone/docs/a-two.md",
        "---\ntype: doc\ntitle: Two\n---\n\n## Part\n\nalpha beta, alpha beta.\n",
    );
    store.write(
        "stone/docs/b-four.md",
        "---\ntype: doc\ntitle: Four\n---\n\n## Part\n\nalpha beta gamma delta in one sentence.\n",
    );
    for n in 1..=6 {
        store.write(
            &format!("stone/docs/c-filler-{n}.md"),
            &format!("---\ntype: doc\ntitle: Filler {n}\n---\n\n## Part\n\ngamma delta {n} and other filler text.\n"),
        );
    }
    let repo = store.repo();

    let found = search(&repo, &query("alpha beta gamma delta")).unwrap();
    assert_eq!(&ids(&found.hits)[..2], ["docs/b-four", "docs/a-two"]);
}
