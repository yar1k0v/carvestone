//! Paragraph links: `stone link <doc>#<section>/<n>` writes one anchor comment that survives
//! edits, and the index and the item view carry its links (CS-333, CS-335).

use carvestone_engine::query::GetResult;

use crate::support::Store;

const SPEC: &str = "---\ntype: doc\ntitle: Spec\n---\n\n## Rules\n\nFirst rule here.\n\nSecond rule here.\n";
const TASK: &str = "---\ntype: task\ntitle: T\nstatus: todo\n---\n";

fn store() -> Store {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");
    store.write("src/x.rs", "pub struct Foo {\n    pub a: u32,\n}\n");
    store.write("stone/docs/spec.md", SPEC);
    store.write("stone/tasks/CS-1.md", TASK);
    store.write("stone/tasks/CS-2.md", TASK);
    store
}

fn targets(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| (*t).to_string()).collect()
}

/// The anchor the link answer names: `docs/spec#^k3f9` gives `^k3f9`.
fn anchor_of(id: &str) -> String {
    id.split_once('#').map(|(_, a)| a.to_string()).unwrap_or_default()
}

#[test]
fn a_link_writes_the_comment_once_and_a_second_link_adds_to_it() {
    let store = store();
    let repo = store.repo();
    let first = repo.link("docs/spec#rules/1", &targets(&["CS-1"]), false).unwrap();
    let anchor = anchor_of(&first.id);
    assert!(anchor.starts_with('^'), "{}", first.id);
    let text = store.read("stone/docs/spec.md");
    assert!(
        text.contains(&format!("First rule here. <!-- {anchor} CS-1 -->")),
        "{text}"
    );
    assert_eq!(text.matches("<!-- ^").count(), 1, "{text}");

    repo.link("docs/spec#rules/1", &targets(&["CS-2"]), false).unwrap();
    let text = store.read("stone/docs/spec.md");
    assert!(text.contains(&format!("<!-- {anchor} CS-1 CS-2 -->")), "{text}");
    assert_eq!(text.matches("<!-- ^").count(), 1, "{text}");

    // The same link again, by its anchor, changes nothing.
    let again = repo
        .link(&format!("docs/spec#{anchor}"), &targets(&["CS-2"]), false)
        .unwrap();
    assert!(!again.changed);
    assert_eq!(store.read("stone/docs/spec.md"), text);
}

#[test]
fn a_paragraph_keeps_its_address_and_backlink_through_edits() {
    let store = store();
    let repo = store.repo();
    let anchor = anchor_of(&repo.link("docs/spec#rules/1", &targets(&["CS-1"]), false).unwrap().id);

    let edited = store
        .read("stone/docs/spec.md")
        .replace(
            "## Rules\n\n",
            "## Rules\n\nA new paragraph above.\n\n- a bullet above\n\n",
        )
        .replace("First rule here.", "First rule, now longer.");
    store.write("stone/docs/spec.md", &edited);

    let GetResult::Section(view) = repo.get(&format!("docs/spec#{anchor}")).unwrap() else {
        panic!("docs/spec#{anchor} is a paragraph");
    };
    assert!(view.text.contains("now longer"), "{}", view.text);
    assert!(!view.text.contains("above"), "{}", view.text);

    let GetResult::Item(task) = repo.get("CS-1").unwrap() else {
        panic!("CS-1 is an item");
    };
    assert!(
        task.backlinks
            .iter()
            .any(|b| b.path == "stone/docs/spec.md" && b.anchor.as_deref() == Some(anchor.as_str())),
        "{:?}",
        task.backlinks
    );
}

#[test]
fn a_section_with_two_paragraphs_or_a_missing_target_writes_nothing() {
    let store = store();
    let repo = store.repo();
    let err = repo
        .link("docs/spec#rules", &targets(&["CS-1"]), false)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("docs/spec#rules/1") && err.contains("docs/spec#rules/2"),
        "{err}"
    );
    assert_eq!(store.read("stone/docs/spec.md"), SPEC);

    assert!(
        repo.link("docs/spec#rules/1", &targets(&["CS-1", "CS-99"]), false)
            .is_err()
    );
    assert_eq!(store.read("stone/docs/spec.md"), SPEC);
}

#[test]
fn a_code_target_shows_in_the_backlinks_of_the_file() {
    let store = store();
    let repo = store.repo();
    repo.link("docs/spec#rules/2", &targets(&["code:src/x.rs"]), false)
        .unwrap();
    let GetResult::Code(view) = repo.get("src/x.rs").unwrap() else {
        panic!("src/x.rs is code");
    };
    assert!(
        view.backlinks.iter().any(|b| b.path == "stone/docs/spec.md"),
        "{:?}",
        view.backlinks
    );
}

#[test]
fn the_item_view_lists_paragraph_links_from_their_anchor() {
    let store = store();
    let repo = store.repo();
    let anchor = anchor_of(&repo.link("docs/spec#rules/1", &targets(&["CS-1"]), false).unwrap().id);
    let GetResult::Item(view) = repo.get("docs/spec").unwrap() else {
        panic!("docs/spec is an item");
    };
    let from_para: Vec<&str> = view
        .links
        .iter()
        .filter(|l| l.from.as_deref() == Some(anchor.as_str()))
        .map(|l| l.id.as_str())
        .collect();
    assert!(
        from_para.iter().all(|id| id.ends_with("CS-1")) && from_para.len() == 1,
        "{:?}",
        view.links
    );
    assert!(view.links.iter().any(|l| l.kind == "paragraph"), "{:?}", view.links);
}
