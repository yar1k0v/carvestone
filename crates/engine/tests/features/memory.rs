//! The shared memory store: lock-free writes, supersede and forget, and session episodes.
//! Every bank is a temp folder opened with `memory::open_at`; no test reads STONE_MEMORY or
//! touches ~/.stone.

use std::fs;

use carvestone_engine::create::today;
use carvestone_engine::memory::{self, NewMemory};
use carvestone_engine::session::{self, Close};
use carvestone_engine::{EngineError, Repo};

use crate::support::Store;

fn fact(title: &str, scope: &str) -> NewMemory {
    NewMemory {
        title: title.into(),
        kind: "fact".into(),
        scope: scope.into(),
        body: title.into(),
        ..Default::default()
    }
}

fn ids(repo: &Repo, project: Option<&str>) -> Vec<String> {
    let mut ids: Vec<String> = memory::list(repo, None, project)
        .unwrap()
        .into_iter()
        .map(|m| m.id)
        .collect();
    ids.sort();
    ids
}

#[test]
fn sixteen_threads_write_sixteen_files() {
    let store = Store::new();
    let root = store.path("bank");
    let written: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..16)
            .map(|_| {
                s.spawn(|| {
                    let bank = memory::open_at(&root).unwrap();
                    memory::write(&bank, &fact("lock wait 30s", "team"))
                        .unwrap()
                        .to_string()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut distinct = written.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), 16, "{written:?}");
    let files: Vec<String> = fs::read_dir(root.join("stone/mem"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(files.iter().filter(|f| f.ends_with(".md")).count(), 16, "{files:?}");
    assert!(
        files.iter().all(|f| f.ends_with(".md")),
        "a temp file is left: {files:?}"
    );
    assert_eq!(
        memory::list(&memory::open_at(&root).unwrap(), None, None)
            .unwrap()
            .len(),
        16
    );
}

#[test]
fn supersede_chain_and_tombstone() {
    // The bank sits inside a project root: it must open its own store and leave the project's alone.
    let project = Store::new();
    project.write("stone/tasks/CS-1.md", "---\ntype: task\ntitle: T\nstatus: todo\n---\n");
    let bank = memory::open_at(&project.path("bank")).unwrap();
    assert_eq!(
        bank.store.layout.root,
        std::path::absolute(project.path("bank")).unwrap()
    );

    let a = memory::write(&bank, &fact("first", "team")).unwrap().to_string();
    let b = memory::write(
        &bank,
        &NewMemory {
            supersedes: Some(a.clone()),
            ..fact("second", "team")
        },
    )
    .unwrap()
    .to_string();
    let c = memory::write(
        &bank,
        &NewMemory {
            supersedes: Some(b),
            ..fact("third", "team")
        },
    )
    .unwrap()
    .to_string();
    let d = memory::write(&bank, &fact("elsewhere", "project:other"))
        .unwrap()
        .to_string();
    assert_eq!(ids(&bank, None), {
        let mut want = vec![c.clone(), d];
        want.sort();
        want
    });
    assert_eq!(ids(&bank, Some("demo")), vec![c.clone()]);

    memory::forget(&bank, &c).unwrap();
    assert!(ids(&bank, Some("demo")).is_empty());
    assert_eq!(memory::all(&bank).unwrap().len(), 5, "forget keeps every file");

    let refused = [
        memory::write(
            &bank,
            &NewMemory {
                supersedes: Some("mem/nope".into()),
                ..fact("x", "team")
            },
        ),
        memory::write(
            &bank,
            &NewMemory {
                kind: "note".into(),
                ..fact("x", "team")
            },
        ),
        memory::write(&bank, &fact("x", "project:")),
    ];
    assert!(
        matches!(refused[0], Err(EngineError::NotFound { .. })),
        "{:?}",
        refused[0]
    );
    assert!(matches!(refused[1], Err(EngineError::Invalid(_))), "{:?}", refused[1]);
    assert!(matches!(refused[2], Err(EngineError::Invalid(_))), "{:?}", refused[2]);

    let snapshot = project.repo().snapshot().unwrap();
    assert!(snapshot.entries.iter().all(|e| !e.id.as_str().starts_with("mem/")));
    assert!(
        fs::read_to_string(&project.path("stone/config.yml"))
            .unwrap()
            .contains("project: t")
    );
}

#[test]
fn session_close_writes_one_episode() {
    let project = Store::new();
    project.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: A\nstatus: in-progress\n---\n",
    );
    project.write(
        "stone/tasks/CS-2.md",
        &format!("---\ntype: task\ntitle: B\nstatus: done\nclosed: {}\n---\n", today()),
    );
    project.write("stone/tasks/CS-3.md", "---\ntype: task\ntitle: C\nstatus: todo\n---\n");
    let bank = memory::open_at(&project.path("bank")).unwrap();
    let close = Close {
        summary: "Fixed the lock wait.\nIt was the index.".into(),
        decisions: Some("Keep 30s".into()),
        harness: "codex".into(),
        ..Default::default()
    };
    let first = session::close(&project.repo(), &bank, &close).unwrap();
    let path = bank.store.layout.item_path(&first);
    let text = fs::read_to_string(&path).unwrap();

    let episodes = session::list(&bank, Some("t"), None).unwrap();
    assert_eq!(episodes.len(), 1);
    let episode = &episodes[0];
    assert_eq!(episode.kind, "episode");
    assert_eq!(episode.scope, "project:t");
    assert_eq!(episode.harness.as_deref(), Some("codex"));
    assert!(
        episode.about.iter().any(|a| a.starts_with("t:") && a.ends_with("CS-1")),
        "{:?}",
        episode.about
    );
    assert!(
        episode.about.iter().any(|a| a.starts_with("t:") && a.ends_with("CS-2")),
        "{:?}",
        episode.about
    );
    assert!(
        !episode.about.iter().any(|a| a.ends_with("CS-3")),
        "{:?}",
        episode.about
    );
    assert!(episode.body.contains("Keep 30s"));

    let second = session::close(&project.repo(), &bank, &close).unwrap();
    assert_ne!(second, first);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        text,
        "an episode is never rewritten"
    );
    assert!(session::list(&bank, Some("t"), Some("2999-01-01")).unwrap().is_empty());

    let blank = Close {
        summary: "  ".into(),
        ..close
    };
    assert!(matches!(
        session::close(&project.repo(), &bank, &blank),
        Err(EngineError::Invalid(_))
    ));
}
