//! Documents: one stored type with a kind, `stone migrate`, attributes and templates (CS-330..CS-332).

use carvestone_engine::create::NewItem;
use carvestone_engine::fields::SetValue;
use carvestone_engine::query::{GetResult, ListFilter};

use crate::support::Store;

const FORMAT_2: &str = "project: t\ntask_prefix: CS\nformat: 2\n";
const FORMAT_3: &str = "project: t\ntask_prefix: CS\nformat: 3\n";
const TASK: &str = "---\ntype: task\ntitle: Ship\nstatus: todo\nplan: plans/cut\nlinks: [docs/guide, refs/book]\n---\n\nSee [[docs/guide]].\n";

/// A format-2 store with one doc, one plan and one reference in the old shape, and a task linking them.
fn old_store() -> Store {
    let store = Store::new();
    store.write("stone/config.yml", FORMAT_2);
    store.write("stone/docs/guide.md", "---\ntype: doc\ntitle: Guide\n---\n\nText.\n");
    store.write(
        "stone/plans/cut.md",
        "---\ntype: plan\ntitle: Cutover\nstatus: active\n---\n\n## Goal\n\nMove.\n",
    );
    store.write("stone/refs/book.md", "---\ntype: reference\ntitle: Book\n---\n");
    store.write("stone/tasks/CS-1.md", TASK);
    store
}

/// (id, type label) of every list row, in list order.
fn labels(store: &Store, filter: &ListFilter) -> Vec<(String, String)> {
    store
        .repo()
        .list(filter)
        .unwrap()
        .into_iter()
        .map(|row| (row.id, row.type_name))
        .collect()
}

fn of_type(name: &str) -> ListFilter {
    ListFilter {
        item_type: Some(name.into()),
        ..ListFilter::default()
    }
}

fn new(type_name: &str, title: &str, set: &[(&str, &str)]) -> NewItem {
    NewItem {
        type_name: type_name.into(),
        title: title.into(),
        set: set
            .iter()
            .map(|(k, v)| ((*k).to_string(), SetValue::from(*v)))
            .collect(),
        ..NewItem::default()
    }
}

const FILES: [&str; 4] = [
    "stone/docs/guide.md",
    "stone/plans/cut.md",
    "stone/refs/book.md",
    "stone/tasks/CS-1.md",
];

fn texts(store: &Store) -> Vec<String> {
    FILES
        .iter()
        .map(|f| store.read(f))
        .chain([store.read("stone/config.yml")])
        .collect()
}

#[test]
fn a_migration_rewrites_old_types_once_and_keeps_ids_and_links() {
    let store = old_store();
    let before = labels(&store, &ListFilter::default());

    let done = store.repo().migrate(false).unwrap();
    assert_eq!((done.from_format, done.to_format), (2, 3));
    assert_eq!(
        done.rewritten,
        ["stone/docs/guide.md", "stone/plans/cut.md", "stone/refs/book.md"]
    );
    let plan = store.read("stone/plans/cut.md");
    assert!(plan.contains("type: document") && plan.contains("kind: plan"), "{plan}");
    assert!(store.read("stone/config.yml").contains("format: 3"));
    assert_eq!(store.read("stone/tasks/CS-1.md"), TASK);

    // Same ids and the same labels, and the task's links still resolve.
    assert_eq!(labels(&store, &ListFilter::default()), before);
    let repo = store.repo();
    for id in ["plans/cut", "docs/guide", "refs/book"] {
        assert!(matches!(repo.get(id).unwrap(), GetResult::Item(_)), "{id}");
    }
    let GetResult::Item(view) = repo.get("plans/cut").unwrap() else {
        panic!("plans/cut is an item");
    };
    assert!(
        view.backlinks.iter().any(|b| b.path == "stone/tasks/CS-1.md"),
        "{:?}",
        view.backlinks
    );

    // A second run is a no-op: nothing changes on disk.
    let written = texts(&store);
    let again = store.repo().migrate(false).unwrap();
    assert!(!again.changed(), "{again:?}");
    assert!(again.rewritten.is_empty());
    assert_eq!(texts(&store), written);
}

#[test]
fn a_dry_run_and_a_kind_that_differs_write_nothing() {
    let store = old_store();
    let untouched = texts(&store);
    let dry = store.repo().migrate(true).unwrap();
    assert_eq!(dry.rewritten.len(), 3);
    assert_eq!(texts(&store), untouched);

    store.write("stone/docs/guide.md", "---\ntype: doc\nkind: plan\ntitle: Guide\n---\n");
    let blocked = texts(&store);
    let err = store.repo().migrate(false).unwrap_err().to_string();
    assert!(err.contains("stone/docs/guide.md"), "{err}");
    assert_eq!(texts(&store), blocked, "a blocked migration writes nothing");
}

#[test]
fn a_format_2_store_reads_documents_with_the_old_labels() {
    let store = old_store();
    let mut all = labels(&store, &of_type("document"));
    all.sort();
    assert_eq!(
        all,
        [
            ("docs/guide".to_string(), "doc".to_string()),
            ("plans/cut".to_string(), "plan".to_string()),
            ("refs/book".to_string(), "reference".to_string()),
        ]
    );
    assert_eq!(
        labels(&store, &of_type("plan")),
        [("plans/cut".to_string(), "plan".to_string())]
    );
    let GetResult::Item(view) = store.repo().get("refs/book").unwrap() else {
        panic!("refs/book is an item");
    };
    assert_eq!(view.type_name, "reference");
}

#[test]
fn a_new_plan_takes_the_shape_of_its_store_format() {
    let old = old_store();
    old.repo().create(&new("plan", "Next", &[]), false).unwrap();
    let text = old.read("stone/plans/next.md");
    assert!(text.contains("type: plan") && !text.contains("kind:"), "{text}");
    assert!(
        old.read("stone/config.yml").contains("format: 2"),
        "stone new never raises the format"
    );

    let current = Store::new();
    current.write("stone/config.yml", FORMAT_3);
    current.repo().create(&new("plan", "Next", &[]), false).unwrap();
    let text = current.read("stone/plans/next.md");
    assert!(text.contains("type: document") && text.contains("kind: plan"), "{text}");
}

#[test]
fn an_attribute_filter_keeps_only_documents_that_carry_it() {
    let store = Store::new();
    store.write("stone/config.yml", FORMAT_3);
    store.write("stone/docs/a.md", "---\ntype: document\nkind: notes\ntitle: A\n---\n");
    store.write(
        "stone/docs/b.md",
        "---\ntype: document\nkind: doc\ntitle: B\nattributes: [audience=developers]\n---\n",
    );
    store.write("stone/docs/c.md", "---\ntype: document\nkind: doc\ntitle: C\n---\n");
    store.write("stone/tasks/CS-1.md", "---\ntype: task\ntitle: T\nstatus: todo\n---\n");
    let ids = |attrs: &[(&str, &str)]| -> Vec<String> {
        let filter = ListFilter {
            attrs: attrs
                .iter()
                .map(|(n, v)| ((*n).to_string(), (*v).to_string()))
                .collect(),
            ..ListFilter::default()
        };
        store
            .repo()
            .list(&filter)
            .unwrap()
            .into_iter()
            .map(|row| row.id)
            .collect()
    };
    assert_eq!(ids(&[("kind", "notes")]), ["docs/a"]);
    assert_eq!(ids(&[("audience", "developers")]), ["docs/b"]);
    assert!(
        ids(&[("kind", "notes"), ("audience", "developers")]).is_empty(),
        "every pair must match"
    );
}

#[test]
fn an_attribute_or_a_template_in_a_format_2_store_is_refused() {
    let store = old_store();
    let repo = store.repo();
    let attribute = repo
        .create(&new("attribute", "Audience", &[]), false)
        .unwrap_err()
        .to_string();
    assert!(attribute.contains("stone migrate"), "{attribute}");
    let template = repo
        .create(&new("template", "FRD", &[]), false)
        .unwrap_err()
        .to_string();
    assert!(template.contains("stone migrate"), "{template}");
    assert!(!store.exists("stone/attrs/audience.md") && !store.exists("stone/templates/frd.md"));
    assert!(store.read("stone/config.yml").contains("format: 2"));
}

/// A format-3 store with template `frd`: two sections and one default attribute.
fn with_template() -> Store {
    let store = Store::new();
    store.write("stone/config.yml", FORMAT_3);
    store.write(
        "stone/templates/frd.md",
        "---\ntype: template\ntitle: FRD\nattributes: [audience=developers]\n---\n\n## Goal\n\nWhat it is for.\n\n## Requirements\n\n- one\n",
    );
    store
}

#[test]
fn a_document_from_a_template_gets_its_sections_and_default_attributes() {
    let store = with_template();
    store
        .repo()
        .create(&new("document", "Login", &[("template", "FRD")]), false)
        .unwrap();
    let text = store.read("stone/docs/login.md");
    for piece in [
        "template: frd",
        "audience=developers",
        "## Goal",
        "What it is for.",
        "## Requirements",
    ] {
        assert!(text.contains(piece), "no `{piece}` in:\n{text}");
    }
}

#[test]
fn an_unknown_template_is_refused_with_the_known_ones() {
    let store = with_template();
    let err = store
        .repo()
        .create(&new("document", "Login", &[("template", "nope")]), false)
        .unwrap_err()
        .to_string();
    assert!(err.contains("frd"), "{err}");
    assert!(!store.exists("stone/docs/login.md"));
}

#[test]
fn a_section_given_overrides_the_same_template_section() {
    let store = with_template();
    let req = NewItem {
        sections: vec![("Goal".into(), "Mine.".into())],
        ..new("document", "Login", &[("template", "frd")])
    };
    store.repo().create(&req, false).unwrap();
    let text = store.read("stone/docs/login.md");
    assert!(text.contains("Mine.") && !text.contains("What it is for."), "{text}");
    assert!(text.contains("## Requirements"), "{text}");
    assert_eq!(text.matches("## Goal").count(), 1, "{text}");
}
