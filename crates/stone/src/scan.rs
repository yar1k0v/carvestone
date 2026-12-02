//! Reads the product: git history, the vault and the documents kept in the repositories.
//! The result is every node and link of the graph, held in memory. Nothing is written here.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::process::Command;

use anyhow::{Context, Result};
use indexmap::IndexMap;

use crate::product::{Product, SKIP};
use crate::text::{self, Front};

/// A file some commit touched, or a markdown document on disk.
pub struct FileNode {
    pub repo: String,
    /// File, then Item and the vault label, or RepoDoc.
    pub labels: Vec<String>,
    pub exists: bool,
    pub size: Option<i64>,
    pub content: Option<String>,
    /// title, status, item_id, key and the other text properties; empty ones are not stored.
    pub props: BTreeMap<&'static str, String>,
}

impl FileNode {
    fn prop(&self, key: &str) -> &str {
        self.props.get(key).map_or("", String::as_str)
    }
    fn is(&self, label: &str) -> bool {
        self.labels.iter().any(|l| l == label)
    }
}

pub struct Commit {
    pub sha: String,
    pub repo: String,
    pub email: String,
    pub date: String,
    pub subject: String,
    pub body: String,
    pub files: usize,
}

pub struct Section {
    pub id: String,
    pub path: String,
    pub heading: String,
    pub level: i64,
    pub text: String,
}

/// Counts in the order the keys were first seen.
pub type Counter = IndexMap<String, i64>;

#[derive(Default)]
pub struct Scan {
    pub files: IndexMap<String, FileNode>,
    /// path to (name, depth)
    pub folders: IndexMap<String, (String, i64)>,
    pub sections: Vec<Section>,
    pub persons: IndexMap<String, String>,
    pub commits: Vec<Commit>,
    /// (commit, file, A/M/D)
    pub touches: Vec<(String, String, String)>,
    /// two files changed in one commit, by index into files, with the number of such commits
    pub pairs: IndexMap<(usize, usize), i64>,
    /// (from file, to file, relationship type)
    pub links: Vec<(String, String, String)>,
    /// (component file, folder, glob)
    pub covers: Vec<(String, String, String)>,
    /// (component file, entry file)
    pub entries: Vec<(String, String)>,
    /// (commit, task file)
    pub refs: Vec<(String, String)>,
    pub link_kinds: Counter,
    pub dangling: Counter,
    pub unknown_keys: Counter,
    pub commits_naming_a_task: usize,
    /// What the map names and the scan did not find: a missing folder, a folder that is no repository.
    pub warnings: Vec<String>,
}

/// git in one repository. Ok(None): git ran and refused, as it does outside a repository or in one
/// with no commits. An error: git could not be started at all.
pub fn git(dir: &str, args: &[&str]) -> Result<Option<String>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .context("cannot run git; it must be installed and on PATH")?;
    Ok(out.status.success().then(|| text::normalise(&out.stdout)))
}

/// Every markdown file under root/rel, files of a folder first, then its subfolders.
/// skip holds the paths of the map's "skip" list: such a folder is not entered, such a file is not visited.
pub fn walk_md(root: &str, rel: &str, skip: &[String], visit: &mut dyn FnMut(&str, &std::fs::DirEntry)) {
    let Ok(entries) = std::fs::read_dir(format!("{root}/{rel}")) else {
        return;
    };
    let mut dirs = Vec::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = format!("{rel}/{name}");
        if skip.contains(&path) {
            continue;
        }
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if !SKIP.contains(&name.as_str()) {
                dirs.push(path);
            }
        } else if name.ends_with(".md") {
            visit(&path, &e);
        }
    }
    for d in dirs {
        walk_md(root, &d, skip, visit);
    }
}

fn file_index(files: &mut IndexMap<String, FileNode>, path: &str, repo: &str) -> usize {
    if let Some(i) = files.get_index_of(path) {
        return i;
    }
    let node = FileNode {
        repo: repo.to_string(),
        labels: vec!["File".into()],
        exists: false,
        size: None,
        content: None,
        props: BTreeMap::new(),
    };
    files.insert_full(path.to_string(), node).0
}

fn add(counter: &mut Counter, key: &str) {
    *counter.entry(key.to_string()).or_insert(0) += 1;
}

pub fn scan(p: &Product) -> Result<Scan> {
    let mut s = Scan::default();
    for repo in &p.map.repos {
        history(p, repo, &mut s)?;
    }
    let Notes { items, meta, mentions } = documents(p, &mut s)?;
    for path in s.files.keys() {
        let segs: Vec<&str> = path.split('/').collect();
        for i in 1..segs.len() {
            s.folders
                .entry(segs[..i].join("/"))
                .or_insert_with(|| (segs[i - 1].to_string(), i as i64));
        }
    }
    item_links(p, &mut s, &items, &meta, &mentions);
    components(&mut s, &items, &meta);
    commit_refs(p, &mut s, &items);
    Ok(s)
}

/// Commits on HEAD (no merges), the files each one changed, and the files that exist now.
fn history(p: &Product, repo: &str, s: &mut Scan) -> Result<()> {
    let dir = p.repo_dir(repo);
    if !std::path::Path::new(&dir).is_dir() {
        s.warnings.push(format!(
            "repository {repo}: the folder {dir} does not exist; see \"repos\" in .relate/map.json"
        ));
        return Ok(());
    }
    if git(&dir, &["rev-parse", "--git-dir"])?.is_none() {
        s.warnings.push(format!(
            "repository {repo}: {dir} is not a git repository; see \"repos\" in .relate/map.json"
        ));
        return Ok(());
    }
    let prefix = if repo == "." { String::new() } else { format!("{repo}/") };
    let format = "--format=%x1e%H%x1f%ae%x1f%an%x1f%aI%x1f%s%x1f%b%x1d";
    let log = git(
        &dir,
        &[
            "log",
            "-z",
            "--no-merges",
            "--no-renames",
            "--name-status",
            format,
            "HEAD",
        ],
    )?;
    if log.is_none() {
        s.warnings.push(format!("repository {repo}: no commits yet"));
    }
    let out = log.unwrap_or_default();
    for rec in out.split('\x1e').skip(1) {
        let (head, rest) = rec.split_once('\x1d').unwrap_or((rec, ""));
        let mut f = head.split('\x1f');
        let mut next = || f.next().unwrap_or("").to_string();
        let (sha, email, name, date, subject, body) = (next(), next(), next(), next(), next(), next());
        let email = Some(email.trim().to_lowercase())
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| "unknown".into());
        s.persons.entry(email.clone()).or_insert(name);
        // With -z git writes each path as it is, never quoted or escaped: "status NUL path NUL", and one
        // NUL and a line break between the message and the first status. --no-renames: one path per status.
        let mut changed = Vec::new();
        let mut parts = rest.split('\0');
        while let Some(status) = parts.next() {
            let status = status.trim();
            if status.is_empty() {
                continue;
            }
            let Some(path) = parts.next().filter(|path| !path.is_empty()) else {
                break;
            };
            let path = format!("{prefix}{path}");
            changed.push(file_index(&mut s.files, &path, repo));
            s.touches.push((sha.clone(), path, text::cut(status, 1).to_string()));
        }
        if changed.len() > 1 && changed.len() <= 50 {
            let mut set: Vec<usize> = changed.iter().copied().collect::<HashSet<_>>().into_iter().collect();
            set.sort_by(|a, b| {
                s.files
                    .get_index(*a)
                    .map(|e| e.0)
                    .cmp(&s.files.get_index(*b).map(|e| e.0))
            });
            for (i, x) in set.iter().enumerate() {
                for y in &set[i + 1..] {
                    *s.pairs.entry((*x, *y)).or_insert(0) += 1;
                }
            }
        }
        let body = text::cut(body.trim(), 4000).to_string();
        s.commits.push(Commit {
            sha,
            repo: repo.to_string(),
            email,
            date,
            subject,
            body,
            files: changed.len(),
        });
    }
    let tracked = git(&dir, &["ls-files", "-z"])?.unwrap_or_default();
    for path in tracked.split('\0').filter(|path| !path.is_empty()) {
        let i = file_index(&mut s.files, &format!("{prefix}{path}"), repo);
        s.files[i].exists = true;
    }
    Ok(())
}

type Items = IndexMap<String, String>;
type Meta = IndexMap<String, Front>;

/// The vault notes that carry a label.
struct Notes {
    /// item id to path
    items: Items,
    /// item id to front matter
    meta: Meta,
    /// (item id, [[link]] target in its text)
    mentions: Vec<(String, String)>,
}

/// The vault notes and the repository documents: their properties, sections and [[links]].
fn documents(p: &Product, s: &mut Scan) -> Result<Notes> {
    let (mut items, mut meta, mut mentions) = (Items::new(), Meta::new(), Vec::new());
    let vault = p.map.vault.as_str();
    let mut labels: Vec<(&String, &String)> = p.map.labels.iter().collect();
    labels.sort_by_key(|(folder, _)| std::cmp::Reverse(folder.chars().count()));
    for root0 in p.doc_roots() {
        if !std::path::Path::new(&format!("{}/{root0}", p.root)).is_dir() {
            let (what, fix) = if root0 == vault {
                (
                    "the vault",
                    "run stone init to make it, or correct \"vault\" in .relate/map.json",
                )
            } else {
                ("the document root", "see \"doc_roots\" in .relate/map.json")
            };
            s.warnings.push(format!("{what} {root0} does not exist; {fix}"));
            continue;
        }
        let mut paths = Vec::new();
        walk_md(&p.root, root0, &p.map.skip, &mut |path, _| paths.push(path.to_string()));
        for path in paths {
            let full = format!("{}/{path}", p.root);
            let text = text::normalise(&std::fs::read(&full).with_context(|| format!("cannot read {full}"))?);
            let (d, body) = text::front(&text);
            let stem = path.rsplit('/').next().unwrap_or("").trim_end_matches(".md");
            let iid = if root0 == vault {
                &path[vault.len() + 1..path.len() - 3]
            } else {
                ""
            };
            let label = labels
                .iter()
                .find(|(folder, _)| iid.starts_with(&format!("{folder}/")))
                .map(|(_, l)| l.as_str());
            let i = file_index(&mut s.files, &path, path.split('/').next().unwrap_or(""));
            let n = &mut s.files[i];
            n.exists = true;
            n.size = Some(text.len() as i64);
            n.content = Some(text::cut(&text, 65536).to_string());
            let mut set = |key: &'static str, value: String| {
                if value.is_empty() {
                    n.props.remove(key)
                } else {
                    n.props.insert(key, value)
                };
            };
            if let Some(label) = label {
                let task = label == "Task";
                let jira = !p.map.jira_folder.is_empty() && iid.starts_with(&format!("{}/", p.map.jira_folder));
                set("item_id", iid.to_string());
                for key in [
                    "title",
                    "status",
                    "created",
                    "technology",
                    "url",
                    "priority",
                    "assignee",
                    "updated",
                ] {
                    set(key, text::fm_str(&d, key));
                }
                set("kind", text::fm_first(&d, &["doc_type", "kind", "type"]));
                set("key", if task { stem.to_string() } else { String::new() });
                set(
                    "tracker",
                    if !task {
                        ""
                    } else if jira {
                        "jira"
                    } else {
                        "local"
                    }
                    .to_string(),
                );
                n.labels = vec!["File".into(), "Item".into(), label.to_string()];
                for raw in text::mentions(body) {
                    mentions.push((iid.to_string(), raw.trim().trim_end_matches('\\').to_string()));
                }
                items.insert(iid.to_string(), path.clone());
            } else {
                let title = Some(text::fm_str(&d, "title"))
                    .filter(|t| !t.is_empty())
                    .or_else(|| text::first_title(&text));
                set("title", title.unwrap_or_default());
                n.labels = vec!["File".into(), "RepoDoc".into()];
            }
            if !matches!(label, Some("Task" | "Milestone")) {
                for h in text::headings(body) {
                    s.sections.push(Section {
                        id: format!("{path}#{}", h.anchor),
                        path: path.clone(),
                        heading: h.heading,
                        level: h.level,
                        text: h.text,
                    });
                }
            }
            if label.is_some() {
                meta.insert(iid.to_string(), d);
            }
        }
    }
    Ok(Notes { items, meta, mentions })
}

/// Links between notes: front matter relation keys, [[links]] in the text, and task keys written in a document.
fn item_links(p: &Product, s: &mut Scan, items: &Items, meta: &Meta, mentions: &[(String, String)]) {
    let mut stems: HashMap<&str, Vec<&str>> = HashMap::new();
    for iid in items.keys() {
        stems
            .entry(iid.rsplit('/').next().unwrap_or(iid))
            .or_default()
            .push(iid);
    }
    let resolve = |target: &str| -> Option<&str> {
        if let Some((iid, _)) = items.get_key_value(target) {
            return Some(iid);
        }
        match stems
            .get(target.rsplit('/').next().unwrap_or(target))
            .map(Vec::as_slice)
        {
            Some([one]) => Some(one),
            _ => None,
        }
    };
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    let mut link = |s: &mut Scan, a: &str, b: &str, kind: &str| {
        if a != b && seen.insert((a.to_string(), b.to_string(), kind.to_string())) {
            add(&mut s.link_kinds, kind);
            s.links.push((items[a].clone(), items[b].clone(), kind.to_string()));
        }
    };
    for (iid, d) in meta {
        for (key, kind) in &p.map.relations {
            for target in text::fm_list(d, key).iter().filter_map(|v| text::link_target(v)) {
                match resolve(&target) {
                    Some(to) => link(s, iid, to, kind),
                    None => add(&mut s.dangling, &target),
                }
            }
        }
    }
    for (iid, target) in mentions {
        match resolve(target) {
            Some(to) => link(s, iid, to, "MENTIONS"),
            None => add(&mut s.dangling, target),
        }
    }
    let Some(keys) = p.map.key_pattern() else { return };
    let tasks = task_paths(s, items);
    let mut found = Vec::new();
    for (path, n) in &s.files {
        let Some(content) = n.content.as_deref().filter(|_| !n.is("Task")) else {
            continue;
        };
        let hay = format!("{}\n{content}", n.prop("title"));
        let mut mine: Vec<&str> = Vec::new();
        for k in keys.find_iter(&hay).map(|m| m.as_str()) {
            if mine.contains(&k) {
                continue;
            }
            mine.push(k);
            let Some(task) = tasks.get(k) else { continue };
            let (from, to) = (n.prop("item_id"), s.files[*task].prop("item_id"));
            if !from.is_empty() && !seen.insert((from.to_string(), to.to_string(), "MENTIONS".to_string())) {
                continue;
            }
            found.push((path.clone(), (*task).to_string(), "MENTIONS".to_string()));
        }
    }
    for _ in &found {
        add(&mut s.link_kinds, "MENTIONS");
    }
    s.links.extend(found);
}

/// Task key to the path of its note. Two notes with one key: the later one wins.
fn task_paths<'a>(s: &Scan, items: &'a Items) -> HashMap<&'a str, &'a str> {
    items
        .values()
        .filter(|path| s.files[path.as_str()].is("Task"))
        .map(|path| {
            (
                path.rsplit('/').next().unwrap_or("").trim_end_matches(".md"),
                path.as_str(),
            )
        })
        .collect()
}

/// Component to the folders its "code" globs name, and to its entry files.
fn components(s: &mut Scan, items: &Items, meta: &Meta) {
    for (iid, d) in meta {
        for glob in text::fm_list(d, "code") {
            let base = glob.strip_suffix("/**").unwrap_or(&glob);
            let depth = base.matches('/').count();
            for folder in s.folders.keys() {
                if folder.matches('/').count() == depth && text::glob_match(base, folder) {
                    s.covers.push((items[iid].clone(), folder.clone(), glob.clone()));
                }
            }
        }
        for entry in text::fm_list(d, "entry") {
            if s.files.contains_key(&entry) {
                s.entries.push((items[iid].clone(), entry));
            }
        }
    }
}

/// Commit to task, by the task key in the commit message.
fn commit_refs(p: &Product, s: &mut Scan, items: &Items) {
    let Some(keys) = p.map.key_pattern() else { return };
    let tasks = task_paths(s, items);
    let (mut refs, mut unknown, mut named) = (Vec::new(), Counter::new(), 0);
    for c in &s.commits {
        let message = format!("{}\n{}", c.subject, c.body);
        let mut mine: Vec<&str> = Vec::new();
        let mut hit = false;
        for k in keys.find_iter(&message).map(|m| m.as_str()) {
            if mine.contains(&k) {
                continue;
            }
            mine.push(k);
            match tasks.get(k) {
                Some(task) => {
                    refs.push((c.sha.clone(), (*task).to_string()));
                    hit = true;
                }
                None => add(&mut unknown, k),
            }
        }
        named += usize::from(hit);
    }
    (s.refs, s.unknown_keys, s.commits_naming_a_task) = (refs, unknown, named);
}

/// The n largest counts, largest first; equal counts keep the order they were first seen in.
pub fn most_common(counter: &Counter, n: usize) -> Vec<(&String, i64)> {
    let mut all: Vec<(&String, i64)> = counter.iter().map(|(k, v)| (k, *v)).collect();
    all.sort_by_key(|(_, v)| std::cmp::Reverse(*v));
    all.truncate(n);
    all
}

/// A change stamp of the sources: the map, the schema, the HEAD of every repository, and the number and
/// newest time of the markdown files.
pub fn fingerprint(p: &Product) -> Result<String> {
    use sha1::{Digest, Sha1};
    let mut h = Sha1::new();
    // The map decides what is read and the schema is stored in the graph, so a change of either is a
    // change of the sources too. The length goes first, so the end of one file is not the start of the next.
    for file in ["map.json", "ontology.yaml"] {
        let bytes = std::fs::read(format!("{}/.relate/{file}", p.root)).unwrap_or_default();
        h.update(format!("{file} {}\n", bytes.len()).as_bytes());
        h.update(bytes);
    }
    for repo in &p.map.repos {
        h.update(
            git(&p.repo_dir(repo), &["rev-parse", "HEAD"])?
                .unwrap_or_default()
                .as_bytes(),
        );
    }
    let (mut count, mut newest) = (0u64, 0f64);
    for root0 in p.doc_roots() {
        walk_md(&p.root, root0, &p.map.skip, &mut |_, entry| {
            count += 1;
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            if let Some(t) = modified {
                newest = newest.max(t.as_secs() as f64 + 1e-9 * f64::from(t.subsec_nanos()));
            }
        });
    }
    h.update(format!("{count} {newest:.6}").as_bytes());
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
