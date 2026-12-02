//! The file watcher: `notify` over `stone/`, the code roots and the doc roots, debounced, feeding the event bus.
//!
//! Events are built from the paths of a batch, not from what the refresh changed: another
//! process may have indexed first, and a deleted file has nothing left to compare. The watcher
//! only refreshes the derived index; it never takes the store lock. After a batch of code files
//! it also tells `native::Auto` which repos changed, which starts their native pass once they
//! have been quiet for a while.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use carvestone_engine::Repo;
use carvestone_engine::api::{CodeEvent, ErrorEvent, ItemsEvent};
use carvestone_engine::changes::{code_paths, ids_for_paths, is_doc_file, repo_relative};
use carvestone_engine::code_native::Warm;
use carvestone_engine::query::etag_of;
use carvestone_engine::refresh::refresh;
use notify::event::{AccessKind, AccessMode};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};

use crate::ServerError;
use crate::events::{Bus, Change};
use crate::native::{Auto, Native};

/// Saves closer together than this are one batch.
const QUIET: Duration = Duration::from_millis(200);
/// A batch is closed after this long even when changes keep coming.
const MAX_BATCH: Duration = Duration::from_secs(2);
/// Folders no change inside which matters.
const IGNORED: [&str; 4] = [".git", ".stone", "target", "node_modules"];

/// How long a read waits for the watcher to index what it has heard of.
const SETTLE: Duration = Duration::from_secs(1);

/// The changes the watcher has heard of and not yet indexed.
#[derive(Clone, Default)]
pub(crate) struct Quiet(Arc<AtomicUsize>);

impl Quiet {
    fn heard(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn handled(&self, count: usize) {
        self.0.fetch_sub(count, Ordering::SeqCst);
    }

    /// Waits until every change heard so far is in the index; false when that took longer than
    /// `SETTLE` (a build writing files without a pause).
    pub(crate) async fn wait(&self) -> bool {
        let started = Instant::now();
        while self.0.load(Ordering::SeqCst) > 0 {
            if started.elapsed() >= SETTLE {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        true
    }
}

/// A language server nobody needed for this long is stopped; the next edit starts it again.
const IDLE: Duration = Duration::from_secs(600);

/// The thread that makes the edges of changed files exact through the running language server:
/// one update per wake-up, however many batches asked for it meanwhile.
fn warm(repo: &Repo, bus: &Bus, wake: &mpsc::Receiver<()>) {
    let servers = Warm::default();
    loop {
        match wake.recv_timeout(IDLE) {
            Ok(()) => {}
            Err(RecvTimeoutError::Timeout) => {
                servers.stop();
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while wake.try_recv().is_ok() {}
        match servers.update(repo) {
            Ok(report) if report.files > 0 => {
                eprintln!(
                    "native: {} changed files exact again in {} ms ({} edges)",
                    report.files, report.millis, report.edges
                );
                // Code answers may have changed, as after a full pass.
                if let Some(gate) = repo.freshness() {
                    gate.touch();
                }
                bus.publish(Change::Code(CodeEvent { paths: Vec::new() }));
            }
            Ok(_) => {}
            Err(err) => eprintln!("native: the language server update failed: {err}"),
        }
    }
}

/// Keeps the watcher running; dropping it stops the watcher and its thread.
pub struct Watcher {
    _watcher: RecommendedWatcher,
}

enum Msg {
    Path(PathBuf),
    Failed(String),
}

/// `web/dist` and the folders in `IGNORED`, anywhere in a repo-relative path.
fn ignored(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts.iter().any(|part| IGNORED.contains(part)) || parts.windows(2).any(|pair| pair == ["web", "dist"])
}

/// The folders to watch: `stone/`, each code root and each doc root, minus any inside another.
fn roots(repo: &Repo) -> Vec<PathBuf> {
    let base = &repo.store.layout.root;
    let config = &repo.store.config;
    let mut roots = vec![repo.store.layout.data_dir.clone()];
    for root in config.code_roots.iter().chain(&config.doc_roots) {
        let root = root.trim().trim_start_matches("./").trim_end_matches('/');
        roots.push(if root.is_empty() || root == "." {
            base.clone()
        } else {
            base.join(root)
        });
    }
    roots.sort_by_key(|root| root.components().count());
    let mut kept: Vec<PathBuf> = Vec::new();
    for root in roots {
        if root.is_dir() && !kept.iter().any(|outer| root.starts_with(outer)) {
            kept.push(root);
        }
    }
    kept
}

/// A path no reader waits for: inside `.stone`, `target` or `node_modules`, or one of those
/// folders itself. Every run of `stone` writes `.stone`, and a read that waited for the watcher
/// to handle that would wait on itself. `.git` is kept: its log says that HEAD moved.
fn noise(base: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(base) else {
        return false;
    };
    rel.components().any(|part| {
        part.as_os_str()
            .to_str()
            .is_some_and(|name| name != ".git" && IGNORED.contains(&name))
    })
}

pub(crate) fn start(repo: Repo, bus: Bus, native: Native, quiet: Quiet) -> Result<Watcher, ServerError> {
    let (tx, rx) = mpsc::channel::<Msg>();
    let heard = quiet.clone();
    let within = repo.store.layout.root.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| match res {
        // Linux reports a finished write as `Access(Close(Write))`; every other access (open,
        // read) changes nothing.
        Ok(event) if matches!(event.kind, EventKind::Access(kind) if kind != AccessKind::Close(AccessMode::Write)) => {}
        Ok(event) => {
            for path in event.paths {
                if noise(&within, &path) {
                    continue;
                }
                heard.heard();
                let _ = tx.send(Msg::Path(path));
            }
        }
        Err(err) => {
            heard.heard();
            let _ = tx.send(Msg::Failed(err.to_string()));
        }
    })?;
    let watched = roots(&repo);
    for root in &watched {
        watcher.watch(root, RecursiveMode::Recursive)?;
    }
    // The root's own README, CLAUDE.md and AGENTS.md, when no root above covers it.
    let base = &repo.store.layout.root;
    if !watched.iter().any(|root| base.starts_with(root)) {
        watcher.watch(base, RecursiveMode::NonRecursive)?;
    }
    // A commit, checkout or reset appends to `.git/logs/HEAD`; nothing else tells the watcher
    // that history and the file listing moved. A worktree or submodule has no such folder and
    // is noticed by age.
    for one in repo.repos().all() {
        let logs = base.join(one.dir()).join(".git").join("logs");
        if logs.is_dir() {
            let _ = watcher.watch(&logs, RecursiveMode::NonRecursive);
        }
    }
    let auto = Auto::start(repo.clone(), bus.clone(), native).map_err(ServerError::Io)?;
    let (wake, woken) = mpsc::channel::<()>();
    {
        let (repo, bus) = (repo.clone(), bus.clone());
        std::thread::Builder::new()
            .name("stone-warm".to_string())
            .spawn(move || warm(&repo, &bus, &woken))
            .map_err(ServerError::Io)?;
    }
    std::thread::Builder::new()
        .name("stone-watch".to_string())
        .spawn(move || debounce(&repo, &bus, &auto, &wake, &rx, &quiet))
        .map_err(ServerError::Io)?;
    Ok(Watcher { _watcher: watcher })
}

/// Collects messages until the folder is quiet for `QUIET`, handles the batch, repeats. Ends when
/// the watcher (the sender) is dropped.
fn debounce(repo: &Repo, bus: &Bus, auto: &Auto, wake: &mpsc::Sender<()>, rx: &mpsc::Receiver<Msg>, quiet: &Quiet) {
    while let Ok(first) = rx.recv() {
        let started = Instant::now();
        let mut batch = Batch::default();
        batch.add(first);
        loop {
            let left = MAX_BATCH.saturating_sub(started.elapsed()).min(QUIET);
            if left.is_zero() {
                break;
            }
            match rx.recv_timeout(left) {
                Ok(msg) => batch.add(msg),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    let heard = batch.heard;
                    batch.handle(repo, bus, auto, wake);
                    quiet.handled(heard);
                    return;
                }
            }
        }
        let heard = batch.heard;
        batch.handle(repo, bus, auto, wake);
        quiet.handled(heard);
    }
}

#[derive(Default)]
struct Batch {
    paths: BTreeSet<PathBuf>,
    failure: Option<String>,
    /// Messages in the batch, so `Quiet` can be told they are handled.
    heard: usize,
}

impl Batch {
    fn add(&mut self, msg: Msg) {
        self.heard += 1;
        match msg {
            Msg::Path(path) => {
                self.paths.insert(path);
            }
            Msg::Failed(err) => self.failure = Some(err),
        }
    }

    /// Refreshes the index, then tells the clients what the paths of the batch were.
    fn handle(self, repo: &Repo, bus: &Bus, auto: &Auto, wake: &mpsc::Sender<()>) {
        // Item files and doc-root files both announce items; only the store's own are ones the
        // server may have just written. A doc-root file inside a code root is both an item for
        // the clients and a code file, so it goes down both paths.
        let in_stone = |path: &PathBuf| repo_relative(repo, path).is_some_and(|rel| rel.starts_with("stone/"));
        let items: Vec<&PathBuf> = self
            .paths
            .iter()
            .filter(|path| in_stone(path) || repo_relative(repo, path).is_some_and(|rel| is_doc_file(repo, &rel)))
            .filter(|path| !written_here(repo, bus, path))
            .collect();
        let ids = ids_for_paths(repo, &items);
        let others: Vec<PathBuf> = self.paths.iter().filter(|path| !in_stone(path)).cloned().collect();
        let mut code = code_paths(repo, &watched_files(repo, &others));
        // A `.git` entry that appears or goes away is a repo that came or left; its history and
        // file listings change although no watched file did.
        let repos = repos_moved(repo, &self.paths);
        // HEAD moved: commits to cache, and files a checkout brought or took away.
        let head = self
            .paths
            .iter()
            .any(|path| path.ends_with(Path::new(".git/logs/HEAD")));
        if ids.is_empty() && code.is_empty() && repos.is_empty() && self.failure.is_none() && !head {
            return;
        }
        if let Some(gate) = repo.freshness() {
            gate.invalidate();
        }
        if let Err(err) = refresh(repo) {
            bus.publish(Change::Error(ErrorEvent { error: err.to_string() }));
            return;
        }
        if !ids.is_empty() {
            bus.publish(Change::Items(ItemsEvent { ids }));
        }
        // The changed files get exact edges from the running language server at once; their
        // repos get the full pass, which corrects the rest, after a quiet spell.
        if !code.is_empty() {
            let _ = wake.send(());
        }
        let owners = repo.repos();
        auto.touched(
            code.iter()
                .filter_map(|path| owners.repo_of(path))
                .map(|(owner, _)| owner.dir().to_string())
                .collect::<BTreeSet<String>>(),
        );
        code.extend(repos);
        code.sort();
        code.dedup();
        if !code.is_empty() {
            bus.publish(Change::Code(CodeEvent { paths: code }));
        }
        if let Some(err) = self.failure {
            bus.publish(Change::Error(ErrorEvent {
                error: format!("the file watcher lost track of changes ({err}); reload the page"),
            }));
        }
    }
}

/// The root-relative folders (`.` for the root itself) whose `.git` entry itself is among
/// `paths`: a repo was created, cloned or removed there. Changes inside `.git` do not count.
fn repos_moved(repo: &Repo, paths: &BTreeSet<PathBuf>) -> Vec<String> {
    let mut out: Vec<String> = paths
        .iter()
        .filter_map(|path| repo_relative(repo, path))
        .filter_map(|rel| {
            let folder = if rel == ".git" {
                Some("")
            } else {
                rel.strip_suffix("/.git")
            }?;
            Some(if folder.is_empty() {
                ".".to_string()
            } else {
                folder.to_string()
            })
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// True when `path` holds the bytes a write route just saved: that route already told the clients.
fn written_here(repo: &Repo, bus: &Bus, path: &Path) -> bool {
    let (Some(rel), Ok(text)) = (repo_relative(repo, path), std::fs::read_to_string(path)) else {
        return false;
    };
    bus.take_own_write(&rel, &etag_of(&text))
}

/// Paths outside the ignored folders that are not folders themselves (a folder event says
/// nothing about which file changed).
fn watched_files(repo: &Repo, paths: &[PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|path| !path.is_dir())
        .filter(|path| repo_relative(repo, path).is_some_and(|rel| !ignored(&rel)))
        .cloned()
        .collect()
}
