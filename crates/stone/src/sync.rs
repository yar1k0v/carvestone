//! sync: rebuild the graph from the vault and the git history, then swap it in.
//! Tracker issues reach the graph as notes of the vault; another tool writes them there.

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use indexmap::IndexMap;
use relate::Value;
use serde_json::json;

use crate::graph::{Graph, row, s};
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

/// Rebuilds the graph and writes last-sync.json. Returns the report.
pub fn sync(p: &Product) -> Result<serde_json::Value> {
    let started = Instant::now();
    let built = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let stamp = scan::fingerprint(p)?;
    let scan = scan::scan(p)?;
    let scanned = started.elapsed();

    let new = beside(&p.graph, ".new");
    let old = beside(&p.graph, ".old");
    remove(&new)?;
    if let Some(parent) = p.graph.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("cannot create {}", parent.display()))?;
    }
    let mut graph = Graph::create(&new)?;
    load(&mut graph, &scan)?;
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

    remove(&old)?;
    if p.graph.is_dir() {
        std::fs::rename(&p.graph, &old).with_context(|| {
            format!(
                "cannot replace {}: is another program writing to it?",
                p.graph.display()
            )
        })?;
    }
    std::fs::rename(&new, &p.graph)
        .with_context(|| format!("cannot move {} to {}", new.display(), p.graph.display()))?;
    remove(&old)?;

    let report = report(
        &scan,
        &built,
        &stamp,
        started,
        scanned.as_secs_f64(),
        nodes,
        relationships,
    );
    std::fs::write(&p.report, crate::text::json_text(&report)?)
        .with_context(|| format!("cannot write {}", p.report.display()))?;
    Ok(report)
}

/// Rebuilds the graph when the sources changed since the last sync, or when there is no graph.
pub fn fresh(p: &Product) -> Result<()> {
    let last: Option<serde_json::Value> = std::fs::read(&p.report)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let last = last.as_ref().and_then(|r| r["fingerprint"].as_str());
    if last != Some(scan::fingerprint(p)?.as_str()) || !p.graph.is_dir() {
        let report = sync(p)?;
        println!("(graph rebuilt in {:.1}s)", report["seconds"].as_f64().unwrap_or(0.0));
    }
    Ok(())
}

fn beside(graph: &Path, suffix: &str) -> PathBuf {
    let mut name = graph.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn remove(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("cannot remove {}", dir.display()))
        }
        _ => Ok(()),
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
