//! sync: rebuild the graph from the vault and the git history, then swap it in.
//! Several stone processes can work on one product: one builds at a time, the others wait and read its graph.
//! Tracker issues reach the graph as notes of the vault; another tool writes them there.

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use indexmap::IndexMap;
use relate::Value;
use serde_json::json;

use crate::graph::{Graph, row, s};
use crate::lock::{Acquire, Lock, beside, unique};
use crate::product::Product;
use crate::scan::{self, Scan};

const INDEXES: [&str; 5] = [
    "CREATE INDEX file_path IF NOT EXISTS FOR (f:File) ON (f.path)",
    "CREATE INDEX import_Folder_path IF NOT EXISTS FOR (f:Folder) ON (f.path)",
    "CREATE INDEX import_Section_id IF NOT EXISTS FOR (s:Section) ON (s.id)",
    "CREATE INDEX import_Person_email IF NOT EXISTS FOR (p:Person) ON (p.email)",
    "CREATE INDEX import_Commit_sha IF NOT EXISTS FOR (c:Commit) ON (c.sha)",
];
const SEARCH_INDEXES: [&str; 5] = [
    "CREATE FULLTEXT INDEX commit_subject IF NOT EXISTS FOR (c:Commit) ON EACH [c.subject, c.body]",
    "CREATE FULLTEXT INDEX item_text IF NOT EXISTS FOR (f:File) ON EACH [f.title, f.content]",
    "CREATE FULLTEXT INDEX section_text IF NOT EXISTS FOR (s:Section) ON EACH [s.heading, s.text]",
    "CREATE INDEX item_id IF NOT EXISTS FOR (f:Item) ON (f.item_id)",
    "CREATE INDEX task_key IF NOT EXISTS FOR (f:Task) ON (f.key)",
];

/// How long a command waits for a sync of another process before it gives up on it.
const WAIT: Duration = Duration::from_secs(120);
/// How long a reader tries again when the graph or the report is missing: a sync swaps them in a moment.
const RETRY: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(50);

/// sync: rebuilds the graph and writes last-sync.json. Returns the report.
/// When another process was syncing, this one waits for it and returns its report instead of building again.
pub fn sync(p: &Product) -> Result<serde_json::Value> {
    let before = std::fs::read(&p.report).ok();
    match Lock::acquire(&p.graph, WAIT)? {
        Acquire::Got { lock, waited } => {
            let stamp = scan::fingerprint(p)?;
            let after = std::fs::read(&p.report).ok();
            if waited
                && after != before
                && let Some(report) = current(p, &stamp)
            {
                eprintln!("stone: another stone synced this graph a moment ago; this is its report");
                return Ok(report);
            }
            build(p, &lock, &stamp)
        }
        Acquire::Busy { pid, seconds } => bail!(
            "another stone (process {pid}) has been syncing {} for over {seconds} s; try again later. When no stone runs, delete {}",
            p.graph.display(),
            beside(&p.graph, ".lock").display()
        ),
    }
}

/// Rebuilds the graph when the sources changed since the last sync, or when there is no graph.
/// When another process is syncing, this one waits and reads what that one built.
pub fn fresh(p: &Product) -> Result<()> {
    let mut stamp = scan::fingerprint(p)?;
    if current(p, &stamp).is_some() {
        return Ok(());
    }
    let report = match Lock::acquire(&p.graph, WAIT)? {
        Acquire::Got { lock, waited } => {
            if waited {
                stamp = scan::fingerprint(p)?;
            }
            // Another process may have built it between the look above and the lock.
            if current(p, &stamp).is_some() {
                return Ok(());
            }
            match build(p, &lock, &stamp) {
                Ok(report) => report,
                // The sources changed, but the graph cannot be replaced now. An older graph answers
                // better than no graph: the command reads it and says so.
                Err(e) if e.is::<Held>() && p.graph.is_dir() => {
                    eprintln!("stone: {e:#}");
                    eprintln!("stone: reading the graph as it was before the last changes");
                    return Ok(());
                }
                Err(e) => return Err(e),
            }
        }
        Acquire::Busy { pid, seconds } => {
            if !p.graph.is_dir() {
                bail!(
                    "another stone (process {pid}) has been syncing for over {seconds} s and there is no graph yet at {}; try again later",
                    p.graph.display()
                );
            }
            eprintln!("stone: another stone (process {pid}) is still syncing; reading the graph as it is");
            return Ok(());
        }
    };
    say!("(graph rebuilt in {:.1}s)", report["seconds"].as_f64().unwrap_or(0.0));
    Ok(())
}

/// The report, when the graph is in place and was built from the sources as they are now.
fn current(p: &Product, stamp: &str) -> Option<serde_json::Value> {
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(&p.report).ok()?).ok()?;
    (report["fingerprint"].as_str() == Some(stamp) && p.graph.is_dir()).then_some(report)
}

/// Opens the graph for reading. A sync of another process moves the old folder away and the new one in;
/// between the two the graph is missing for a moment, so a failed open is tried again for a few seconds.
pub fn open(p: &Product) -> Result<Graph> {
    let started = Instant::now();
    loop {
        match Graph::open(&p.graph) {
            Ok(graph) => return Ok(graph),
            Err(e) if started.elapsed() >= RETRY => return Err(e),
            Err(_) => std::thread::sleep(PAUSE),
        }
    }
}

/// The graph and the report of the sync that built it. A sync that ends between the two reads is seen
/// by the report having changed, and both are read again.
pub fn open_with_report(p: &Product) -> Result<(Graph, serde_json::Value)> {
    let mut tries = 0;
    loop {
        tries += 1;
        let before = read_report(p)?;
        let graph = open(p)?;
        let after = read_report(p)?;
        if before == after || tries == 3 {
            let unreadable = || format!("cannot read {}; run stone sync to write it again", p.report.display());
            return Ok((graph, serde_json::from_slice(&after).with_context(unreadable)?));
        }
    }
}

/// last-sync.json as bytes. A sync removes it just before it swaps the graph and writes it just after.
fn read_report(p: &Product) -> Result<Vec<u8>> {
    let started = Instant::now();
    loop {
        match std::fs::read(&p.report) {
            Ok(bytes) => return Ok(bytes),
            Err(e) if started.elapsed() >= RETRY => {
                return Err(e)
                    .with_context(|| format!("cannot read {}; run stone sync to write it again", p.report.display()));
            }
            Err(_) => std::thread::sleep(PAUSE),
        }
    }
}

/// Builds the graph in a folder of its own beside the graph and swaps it in. The caller holds the lock.
fn build(p: &Product, lock: &Lock, stamp: &str) -> Result<serde_json::Value> {
    let started = Instant::now();
    let built = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    sweep(p);
    let scan = scan::scan(p)?;
    let scanned = started.elapsed();
    lock.renew();

    let id = unique();
    let new = beside(&p.graph, &format!(".build-{id}"));
    let report_new = beside(&p.report, &format!(".tmp-{id}"));
    let done = (|| {
        let (nodes, relationships) = fill(p, &new, &scan)?;
        let seconds = scanned.as_secs_f64();
        let report = report(&scan, &built, stamp, started, seconds, nodes, relationships);
        // The report is complete on disk before anything is replaced, so a full disk stops the sync here.
        std::fs::write(&report_new, crate::text::json_text(&report)?)
            .with_context(|| format!("cannot write {}", report_new.display()))?;
        if !lock.mine() {
            bail!(
                "the lock {} was taken over by another stone while this one was building; nothing was replaced",
                lock.path().display()
            );
        }
        lock.renew();
        swap(p, &new, &report_new)?;
        Ok(report)
    })();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&new);
        let _ = std::fs::remove_file(&report_new);
    }
    done
}

/// Writes the whole graph into a new folder and closes it. Returns the numbers of nodes and relationships.
fn fill(p: &Product, dir: &Path, scan: &Scan) -> Result<(i64, i64)> {
    let mut graph = Graph::create(dir)?;
    load(&mut graph, scan)?;
    for statement in SEARCH_INDEXES {
        graph.query(statement, [])?;
    }
    let ontology = format!("{}/.relate/ontology.yaml", p.root);
    if let Ok(bytes) = std::fs::read(&ontology) {
        graph
            .set_ontology(&crate::text::normalise(&bytes))
            .with_context(|| format!("{ontology} was refused"))?;
    }
    let nodes = graph.count("MATCH (n) RETURN count(n) AS n")?;
    let relationships = graph.count("MATCH ()-[r]->() RETURN count(r) AS n")?;
    graph.save()?;
    Ok((nodes, relationships))
}

/// Puts the new graph and its report in place. No file system swaps two folders in one step from here, so
/// the old graph is renamed away and the new one renamed in; readers try again over the gap between them.
/// The report is never on disk beside a graph it does not describe: it is removed before the new graph
/// comes in and written after. A sync that dies in between leaves no report, and the next command builds again.
fn swap(p: &Product, new: &Path, report_new: &Path) -> Result<()> {
    let old = beside(&p.graph, &format!(".old-{}", unique()));
    let had = p.graph.is_dir();
    if had {
        // On Windows a folder cannot be renamed while a reader has it open; readers are done in a moment.
        retry(|| std::fs::rename(&p.graph, &old)).map_err(|e| {
            Held(format!(
                "cannot replace {}: another program has it open (a relate server or a viewer on the graph?); stop it and run stone sync again. Nothing was replaced ({e})",
                p.graph.display()
            ))
        })?;
    }
    if let Err(e) = retry(|| remove_file(&p.report)).and_then(|()| retry(|| std::fs::rename(new, &p.graph))) {
        if had {
            let _ = std::fs::rename(&old, &p.graph);
        }
        return Err(e).with_context(|| format!("cannot move {} to {}", new.display(), p.graph.display()));
    }
    retry(|| std::fs::rename(report_new, &p.report)).with_context(|| {
        format!(
            "the graph is in place, but {} cannot be written; run stone sync again",
            p.report.display()
        )
    })?;
    // A reader can still have the old graph open, and Windows then refuses to delete it: the next sync does.
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// The graph folder could not be moved away: a program that is not a short stone command keeps it open.
#[derive(Debug)]
struct Held(String);

impl std::fmt::Display for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Held {}

/// A file system call that another process can block for a moment, tried again for a few seconds.
fn retry(call: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    let started = Instant::now();
    loop {
        match call() {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound && started.elapsed() < RETRY => {
                std::thread::sleep(PAUSE);
            }
            result => return result,
        }
    }
}

fn remove_file(file: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Removes what earlier syncs left beside the graph: build folders of syncs that died, old graphs a reader
/// still had open, the folders of stone before it built under unique names. Whatever cannot be removed
/// stays for the next sync. The caller holds the lock, so no other sync is building.
fn sweep(p: &Product) {
    let old_enough = |entry: &std::fs::DirEntry| {
        let age = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        age.is_some_and(|age| age > Duration::from_secs(600))
    };
    let names = |path: &Path| {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let entries = path.parent().and_then(|dir| std::fs::read_dir(dir).ok());
        name.zip(entries.map(|e| e.flatten().collect::<Vec<_>>()))
    };
    if let Some((graph, entries)) = names(&p.graph) {
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(rest) = name.strip_prefix(&graph) else {
                continue;
            };
            if rest.starts_with(".build-") || rest.starts_with(".old-") || rest == ".new" || rest == ".old" {
                let _ = std::fs::remove_dir_all(entry.path());
            } else if rest.starts_with(".lock.stale-") && old_enough(&entry) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    if let Some((report, entries)) = names(&p.report) {
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.strip_prefix(&report).is_some_and(|rest| rest.starts_with(".tmp-")) && old_enough(&entry) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Nodes first, then the lookup indexes, then the relationships, which find their ends through those indexes.
fn load(g: &mut Graph, scan: &Scan) -> Result<()> {
    let mut by_labels: IndexMap<&[String], Vec<Value>> = IndexMap::new();
    for (path, n) in &scan.files {
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut props = vec![
            ("path", s(path)),
            ("name", s(name)),
            ("extension", s(crate::text::extension(name))),
            ("repo", s(&n.repo)),
            ("exists", Value::Bool(n.exists)),
        ];
        props.push(("size_bytes", n.size.map_or(Value::Null, Value::Int)));
        props.push(("content", n.content.as_deref().map_or(Value::Null, s)));
        props.extend(n.props.iter().map(|(k, v)| (*k, s(v))));
        let keep = props
            .into_iter()
            .filter(|(_, v)| !matches!(v, Value::Null) && v.as_string() != Some(""));
        let map: std::collections::BTreeMap<String, Value> = keep.map(|(k, v)| (k.to_string(), v)).collect();
        by_labels
            .entry(n.labels.as_slice())
            .or_default()
            .push(Value::Map(map.into()));
    }
    for (labels, rows) in by_labels {
        g.nodes(labels, rows)?;
    }
    // A path that is a file and a folder at once (a file deleted, a folder of that name added later) stays a file.
    let folders = scan.folders.iter().filter(|(path, _)| !scan.files.contains_key(*path));
    g.nodes(
        &["Folder".into()],
        folders
            .map(|(path, (name, depth))| row([("path", s(path)), ("name", s(name)), ("depth", Value::Int(*depth))]))
            .collect(),
    )?;
    let mut seen = std::collections::HashSet::new();
    let sections = scan.sections.iter().filter(|x| seen.insert(x.id.as_str()));
    g.nodes(
        &["Section".into()],
        sections
            .map(|x| {
                row([
                    ("id", s(&x.id)),
                    ("heading", s(&x.heading)),
                    ("level", Value::Int(x.level)),
                    ("text", s(&x.text)),
                ])
            })
            .collect(),
    )?;
    g.nodes(
        &["Person".into()],
        scan.persons
            .iter()
            .map(|(email, name)| row([("email", s(email)), ("name", s(name))]))
            .collect(),
    )?;
    let mut seen = std::collections::HashSet::new();
    let commits = scan.commits.iter().filter(|c| seen.insert(c.sha.as_str()));
    g.commits(
        commits
            .map(|c| {
                let files = Value::Int(c.files as i64);
                row([
                    ("sha", s(&c.sha)),
                    ("repo", s(&c.repo)),
                    ("subject", s(&c.subject)),
                    ("body", s(&c.body)),
                    ("authored_at", s(&c.date)),
                    ("files_changed", files),
                ])
            })
            .collect(),
    )?;
    for statement in INDEXES {
        g.query(statement, [])?;
    }

    let (file, folder) = (("File", "path"), ("Folder", "path"));
    let pair = |a: &str, b: &str| row([("a", s(a)), ("b", s(b))]);
    let parent = |path: &str| path.rsplit_once('/').map(|(dir, _)| pair(dir, path));
    g.links(
        "CONTAINS",
        folder,
        folder,
        &[],
        scan.folders.keys().filter_map(|f| parent(f)).collect(),
    )?;
    g.links(
        "CONTAINS",
        folder,
        file,
        &[],
        scan.files.keys().filter_map(|f| parent(f)).collect(),
    )?;
    g.links(
        "HAS_SECTION",
        file,
        ("Section", "id"),
        &[],
        scan.sections.iter().map(|x| pair(&x.path, &x.id)).collect(),
    )?;
    g.links(
        "AUTHORED",
        ("Person", "email"),
        ("Commit", "sha"),
        &[],
        scan.commits.iter().map(|c| pair(&c.email, &c.sha)).collect(),
    )?;
    let touched = scan
        .touches
        .iter()
        .map(|(sha, path, status)| row([("a", s(sha)), ("b", s(path)), ("status", s(status))]));
    g.links("TOUCHED", ("Commit", "sha"), file, &["status"], touched.collect())?;
    let path_of = |i: &usize| scan.files.get_index(*i).map_or("", |(path, _)| path.as_str());
    let pairs = scan
        .pairs
        .iter()
        .map(|((x, y), n)| row([("a", s(path_of(x))), ("b", s(path_of(y))), ("count", Value::Int(*n))]));
    g.links("CO_CHANGED", file, file, &["count"], pairs.collect())?;
    let covers = scan
        .covers
        .iter()
        .map(|(item, dir, glob)| row([("a", s(item)), ("b", s(dir)), ("glob", s(glob))]));
    g.links("COVERS", file, folder, &["glob"], covers.collect())?;
    g.links(
        "ENTRY",
        file,
        file,
        &[],
        scan.entries.iter().map(|(a, b)| pair(a, b)).collect(),
    )?;
    g.links(
        "REFS",
        ("Commit", "sha"),
        file,
        &[],
        scan.refs.iter().map(|(a, b)| pair(a, b)).collect(),
    )?;
    let mut by_kind: IndexMap<&str, Vec<Value>> = IndexMap::new();
    for (a, b, kind) in &scan.links {
        by_kind.entry(kind).or_default().push(pair(a, b));
    }
    for (kind, rows) in by_kind {
        g.links(kind, file, file, &[], rows)?;
    }
    Ok(())
}

fn report(
    scan: &Scan,
    built: &str,
    stamp: &str,
    started: Instant,
    scan_seconds: f64,
    nodes: i64,
    relationships: i64,
) -> serde_json::Value {
    let mut per_repo: IndexMap<&str, i64> = IndexMap::new();
    for c in &scan.commits {
        *per_repo.entry(&c.repo).or_insert(0) += 1;
    }
    let mut items: IndexMap<&str, i64> = IndexMap::new();
    for n in scan.files.values().filter(|n| n.labels.len() > 1) {
        *items.entry(n.labels.last().map_or("", String::as_str)).or_insert(0) += 1;
    }
    let top = |counter| {
        scan::most_common(counter, 10)
            .into_iter()
            .map(|(k, n)| json!([k, n]))
            .collect::<Vec<_>>()
    };
    let round = |seconds: f64| (seconds * 10.0).round() / 10.0;
    json!({
        "built": built,
        "seconds": round(started.elapsed().as_secs_f64()),
        "scan_seconds": round(scan_seconds),
        "fingerprint": stamp,
        "commits": per_repo,
        "commits_total": scan.commits.len(),
        "commits_naming_a_task": scan.commits_naming_a_task,
        "files": scan.files.len(),
        "folders": scan.folders.len(),
        "people": scan.persons.len(),
        "items": items,
        "sections": scan.sections.len(),
        "item_links": scan.link_kinds,
        "component_folders": scan.covers.len(),
        "component_entry_files": scan.entries.len(),
        "commit_task_links": scan.refs.len(),
        "dangling_links": scan.dangling.values().sum::<i64>(),
        "dangling_top": top(&scan.dangling),
        "task_keys_in_commits_without_a_task": top(&scan.unknown_keys),
        "warnings": scan.warnings,
        "nodes": nodes,
        "relationships": relationships,
    })
}
