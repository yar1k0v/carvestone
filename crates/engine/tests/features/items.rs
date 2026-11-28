//! Items: links, rename, delete and safe saves, through the public `Repo` API.

use std::thread;

use carvestone_engine::ErrorKind;
use carvestone_engine::create::NewItem;
use carvestone_engine::edit::Edit;
use carvestone_engine::query::GetResult;

use crate::support::Store;

const BARE: &str = "---\ntype: task\ntitle: Bare\nstatus: todo\n---\n";

fn new(type_name: &str, title: &str, slug: Option<&str>) -> NewItem {
    NewItem {
        type_name: type_name.into(),
        title: title.into(),
        slug: slug.map(Into::into),
        ..NewItem::default()
    }
}

fn set(key: &str, value: &str) -> Edit {
    Edit {
        set: vec![(key.into(), value.into())],
        ..Edit::default()
    }
}

#[test]
fn a_link_shows_as_a_backlink() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", BARE);
    store.write("stone/tasks/CS-2.md", BARE);
    let repo = store.repo();
    repo.edit("CS-2", &set("depends_on", "+CS-1"), false).unwrap();

    let GetResult::Item(view) = repo.get("CS-1").unwrap() else {
        panic!("CS-1 is an item");
    };
    let from: Vec<&str> = view.backlinks.iter().map(|b| b.path.as_str()).collect();
    assert_eq!(from, ["stone/tasks/CS-2.md"]);
}

#[test]
fn a_rename_updates_every_link() {
    let store = Store::new();
    store.write("stone/docs/old.md", "---\ntype: doc\ntitle: Old\n---\n");
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: A\nstatus: todo\nlinks: [docs/old]\n---\n\nSee [[docs/old]] here.\n",
    );
    store.repo().rename_item("docs/old", "docs/new", false).unwrap();

    assert!(!store.exists("stone/docs/old.md") && store.exists("stone/docs/new.md"));
    let task = store.read("stone/tasks/CS-1.md");
    assert!(task.contains("docs/new") && !task.contains("docs/old"), "{task}");
}

#[test]
fn a_delete_is_refused_while_an_item_links_to_it() {
    let store = Store::new();
    store.write("stone/docs/spec.md", "---\ntype: doc\ntitle: Spec\n---\n");
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: A\nstatus: todo\nlinks: [docs/spec]\n---\n",
    );
    let repo = store.repo();

    assert!(repo.delete_item("docs/spec", false, false).is_err());
    assert!(store.exists("stone/docs/spec.md"));

    repo.edit("CS-1", &set("links", ""), false).unwrap();
    repo.delete_item("docs/spec", false, false).unwrap();
    assert!(!store.exists("stone/docs/spec.md"));
}

#[test]
fn concurrent_writes_all_land() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", BARE);
    let repo = store.repo();

    thread::scope(|s| {
        for n in 0..8 {
            let repo = &repo;
            s.spawn(move || repo.create(&new("task", &format!("T{n}"), None), false).unwrap());
        }
    });
    assert!((2..=9).all(|n| store.exists(&format!("stone/tasks/CS-{n}.md"))));
    assert!(!store.exists("stone/tasks/CS-10.md"));

    thread::scope(|s| {
        for n in 2..=9 {
            let repo = &repo;
            s.spawn(move || {
                repo.edit("CS-1", &set("depends_on", &format!("+CS-{n}")), false)
                    .unwrap()
            });
        }
    });
    let text = store.read("stone/tasks/CS-1.md");
    for n in 2..=9 {
        assert!(text.contains(&format!("CS-{n}")), "CS-{n} is missing:\n{text}");
    }
}

#[test]
fn a_save_never_overwrites_a_newer_or_unreadable_file() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", BARE);
    store.write("stone/tasks/CS-2.md", BARE);
    let repo = store.repo();

    let stale = repo.etag("CS-1").unwrap();
    repo.edit("CS-1", &set("priority", "low"), false).unwrap();
    let kept = store.read("stone/tasks/CS-1.md");
    let err = repo
        .edit_if_match("CS-1", &set("priority", "high"), false, Some(&stale))
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Conflict);
    assert_eq!(store.read("stone/tasks/CS-1.md"), kept);

    let bad = b"---\ntype: task\ntitle: Caf\xe9\nstatus: todo\n---\n";
    std::fs::write(store.path("stone/tasks/CS-2.md"), bad).unwrap();
    assert!(repo.edit("CS-2", &set("priority", "low"), false).is_err());
    assert_eq!(std::fs::read(store.path("stone/tasks/CS-2.md")).unwrap(), bad);
}

#[test]
fn a_bad_write_is_refused_and_changes_nothing() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", BARE);
    let repo = store.repo();

    assert!(repo.create(&new("bogus", "x", None), false).is_err());
    assert!(repo.create(&new("task", " ", None), false).is_err());
    assert!(repo.edit("CS-99", &set("priority", "low"), false).is_err());
    assert!(repo.edit("CS-1", &set("colour", "red"), false).is_err());
    assert!(repo.edit("CS-1", &set("status", "bogus"), false).is_err());
    assert!(repo.edit("CS-1", &set("stale_after", "soon"), false).is_err());
    assert_eq!(store.read("stone/tasks/CS-1.md"), BARE);
    assert!(!store.exists("stone/tasks/CS-2.md"));
}
