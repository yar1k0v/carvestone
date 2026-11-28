//! Search: finding sections by words, through the public `search` function.

use carvestone_engine::edit::Edit;
use carvestone_engine::search::{Hit, SearchQuery, search};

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
fn a_word_finds_its_section() {
    let store = Store::new();
    store.write("stone/docs/guide.md", GUIDE);
    let repo = store.repo();

    let found = search(&repo, &query("installer")).unwrap();
    assert_eq!(ids(&found.hits), ["docs/guide"]);
    assert_eq!(found.hits[0].anchor.as_deref(), Some("install"));

    let found = search(&repo, &query("daily")).unwrap();
    assert_eq!(ids(&found.hits), ["docs/guide"]);
    assert_eq!(found.hits[0].anchor.as_deref(), Some("usage"));
}

#[test]
fn an_edit_shows_in_the_next_search() {
    let store = Store::new();
    store.write("stone/docs/guide.md", GUIDE);
    let repo = store.repo();
    assert_eq!(ids(&search(&repo, &query("sudo")).unwrap().hits), ["docs/guide"]);

    let rewrite = Edit {
        section: Some(("Install".into(), "Open the setup wizard.\n\nThen wait.".into())),
        ..Edit::default()
    };
    repo.edit("docs/guide", &rewrite, false).unwrap();
    assert!(search(&repo, &query("sudo")).unwrap().hits.is_empty());
    assert_eq!(ids(&search(&repo, &query("wizard")).unwrap().hits), ["docs/guide"]);

    // A file changed outside stone shows too.
    store.write("stone/docs/guide.md", &GUIDE.replace("daily", "hourly"));
    assert!(search(&repo, &query("daily")).unwrap().hits.is_empty());
    assert_eq!(ids(&search(&repo, &query("hourly")).unwrap().hits), ["docs/guide"]);
}

#[test]
fn word_forms_find_each_other() {
    let store = Store::new();
    store.write(
        "stone/docs/guide.md",
        "---\ntype: doc\ntitle: Guide\n---\n\n## Tools\n\nGrepping the tables of the index.\n",
    );
    let repo = store.repo();
    for word in ["grep", "table", "indexes"] {
        let found = search(&repo, &query(word)).unwrap();
        assert_eq!(ids(&found.hits), ["docs/guide"], "{word}");
    }
}
