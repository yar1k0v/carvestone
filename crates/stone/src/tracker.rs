//! The built-in tracker: tasks and milestones kept as notes of the vault.
//!
//! It is the adapter stone uses when the map names no outside tracker ("tracker.kind" empty or "notes").
//! With an outside tracker (jira, clickup) the notes that tool copies into the vault are listed but never
//! written: a task of one of its projects is changed in the tracker itself. Everything here reads and
//! writes plain files, so no graph is needed and the next read command picks the change up.

use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::product::Product;
use crate::text;

/// The statuses a task moves through, in order. "archived" takes a task out of every list.
pub const STATUSES: [&str; 5] = ["todo", "in-progress", "review", "done", "archived"];

struct Note {
    key: String,
    /// Path from the product root.
    path: String,
    title: String,
    status: String,
    priority: String,
    milestones: Vec<String>,
    depends_on: Vec<String>,
    /// A copy of an issue of the outside tracker: read-only.
    copy: bool,
}

/// The vault folder that holds the notes of a label ("Task", "Milestone"), without the tracker's copies.
fn folder(p: &Product, label: &str) -> Result<String> {
    if p.map.vault.is_empty() {
        bail!("\"vault\" in .relate/map.json is empty, so there is no place for tasks; name the vault folder there");
    }
    p.map
        .labels
        .iter()
        .find(|(f, l)| l.as_str() == label && (p.map.jira_folder.is_empty() || **f != p.map.jira_folder))
        .map(|(f, _)| f.clone())
        .with_context(|| format!("\"labels\" in .relate/map.json names no folder for {label}"))
}

/// The outside tracker of the product, when the map names one.
fn outside(p: &Product) -> Option<String> {
    let kind = p.map.tracker.get("kind").and_then(|k| k.as_str()).unwrap_or("").trim();
    (!kind.is_empty() && kind != "notes").then(|| kind.to_string())
}

/// True when the outside tracker owns the keys of this prefix.
fn owned_outside(p: &Product, prefix: &str) -> bool {
    outside(p).is_some()
        && p.map
            .tracker
            .get("projects")
            .and_then(|v| v.as_array())
            .is_some_and(|projects| projects.iter().any(|x| x.as_str() == Some(prefix)))
}

fn last_segment(link: &str) -> String {
    let target = text::link_target(link).unwrap_or_else(|| link.trim().to_string());
    target.rsplit('/').next().unwrap_or(&target).to_string()
}

fn read_notes(p: &Product, dir: &str, copy: bool) -> Vec<Note> {
    let full = format!("{}/{}/{dir}", p.root, p.map.vault);
    let Ok(entries) = std::fs::read_dir(&full) else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(key) = name.strip_suffix(".md") else { continue };
        if key == "index" {
            continue;
        }
        let Ok(bytes) = std::fs::read(entry.path()) else {
            continue;
        };
        let content = text::normalise(&bytes);
        let (d, _) = text::front(&content);
        notes.push(Note {
            key: key.to_string(),
            path: format!("{}/{dir}/{name}", p.map.vault),
            title: text::fm_str(&d, "title"),
            status: text::fm_str(&d, "status"),
            priority: text::fm_str(&d, "priority"),
            milestones: text::fm_list(&d, "milestone").iter().map(|m| last_segment(m)).collect(),
            depends_on: text::fm_list(&d, "depends_on")
                .iter()
                .map(|m| last_segment(m))
                .collect(),
            copy,
        });
    }
    notes.sort_by_key(|n| (prefix_of(&n.key).to_string(), number_of(&n.key)));
    notes
}

fn prefix_of(key: &str) -> &str {
    key.rsplit_once('-').map_or(key, |(prefix, _)| prefix)
}

fn number_of(key: &str) -> i64 {
    key.rsplit_once('-').and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

fn tasks(p: &Product) -> Result<Vec<Note>> {
    Ok(with_copies(p, read_notes(p, &folder(p, "Task")?, false)))
}

/// The notes of the Task folder followed by the tracker's copies.
fn with_copies(p: &Product, mut all: Vec<Note>) -> Vec<Note> {
    if !p.map.jira_folder.is_empty() {
        all.extend(read_notes(p, &p.map.jira_folder, true));
    }
    all
}

/// An outside tracker spells statuses as it likes ("Done", "Closed"), so the comparison ignores case.
fn open(status: &str) -> bool {
    !matches!(
        status.to_ascii_lowercase().as_str(),
        "done" | "archived" | "cancelled" | "closed"
    )
}

fn line(n: &Note) -> String {
    let mut parts = vec![
        n.key.clone(),
        if n.status.is_empty() {
            "-".into()
        } else {
            n.status.clone()
        },
    ];
    if !n.priority.is_empty() {
        parts.push(n.priority.clone());
    }
    parts.push(n.title.clone());
    if !n.milestones.is_empty() {
        parts.push(format!("[{}]", n.milestones.join(", ")));
    }
    if n.copy {
        parts.push("(tracker copy)".into());
    }
    parts.join("  ")
}

/// task list: open tasks, or the tasks of the given statuses or milestone.
pub fn list(p: &Product, statuses: &[String], milestone: Option<&str>, all: bool, copies: bool) -> Result<u8> {
    let found: Vec<Note> = tasks(p)?
        .into_iter()
        .filter(|n| copies || !n.copy)
        .filter(|n| {
            if !statuses.is_empty() {
                statuses.contains(&n.status)
            } else {
                all || open(&n.status)
            }
        })
        .filter(|n| milestone.is_none_or(|m| n.milestones.iter().any(|x| x == m)))
        .collect();
    if found.is_empty() {
        say!("no tasks match");
        return Ok(1);
    }
    for n in &found {
        say!("{}", line(n));
    }
    Ok(0)
}

/// task next: tasks in todo whose every depends_on task is done. A copy of an outside issue can be a
/// dependency but is not offered: it is started in the tracker.
pub fn next(p: &Product) -> Result<u8> {
    let all = tasks(p)?;
    let done = |key: &str| all.iter().find(|n| n.key == key).is_none_or(|n| !open(&n.status));
    let ready: Vec<&Note> = all
        .iter()
        .filter(|n| !n.copy && n.status == "todo" && n.depends_on.iter().all(|d| done(d)))
        .collect();
    if ready.is_empty() {
        say!("no task is ready: none is in todo with every dependency done");
        return Ok(1);
    }
    for n in ready {
        say!("{}", line(n));
    }
    Ok(0)
}

fn quote(title: &str) -> String {
    format!("'{}'", title.trim().replace('\'', "''").replace('\n', " "))
}

fn bare(value: &str) -> &str {
    value
        .trim()
        .trim_start_matches("[[")
        .trim_end_matches("]]")
        .trim_end_matches(".md")
}

/// A bare key whose note is in the tracker's copies folder becomes a path there, so the link reaches the
/// copy; every other value is kept.
fn in_copies(p: &Product, values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|value| {
            let v = bare(value);
            let copied = !p.map.jira_folder.is_empty()
                && !v.is_empty()
                && !v.contains('/')
                && Path::new(&format!("{}/{}/{}/{v}.md", p.root, p.map.vault, p.map.jira_folder)).is_file();
            if copied {
                format!("{}/{v}", p.map.jira_folder)
            } else {
                value.clone()
            }
        })
        .collect()
}

/// A link to a note: a bare key (M-3, AC-12) gets the folder of its kind, a path is taken as written.
fn link(value: &str, folder: &str) -> String {
    let v = bare(value);
    if v.contains('/') {
        format!("  - \"[[{v}]]\"\n")
    } else {
        format!("  - \"[[{folder}/{v}]]\"\n")
    }
}

fn links(key: &str, values: &[String], folder: &str) -> String {
    if values.is_empty() {
        return String::new();
    }
    format!("{key}:\n{}", values.iter().map(|v| link(v, folder)).collect::<String>())
}

/// Creates the note under the next free number of the prefix. The file is created only when it does not
/// exist, in one step, so two calls at the same moment get two numbers.
fn create(p: &Product, dir: &str, prefix: &str, taken: i64, note: &str) -> Result<(String, String)> {
    let full = format!("{}/{}/{dir}", p.root, p.map.vault);
    std::fs::create_dir_all(&full).with_context(|| format!("cannot create {full}"))?;
    let mut n = taken + 1;
    loop {
        let key = format!("{prefix}-{n}");
        let path = format!("{}/{dir}/{key}.md", p.map.vault);
        match std::fs::File::create_new(format!("{}/{path}", p.root)) {
            Ok(mut file) => {
                std::io::Write::write_all(&mut file, note.as_bytes())
                    .with_context(|| format!("cannot write {path}"))?;
                list_page(Path::new(&full), &key);
                return Ok((key, path));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e).with_context(|| format!("cannot write {path}")),
        }
    }
}

/// The reading site lists a folder by the "pages" of its meta.json. A list without "..." shows only the
/// pages it names, so the new note is put in front. A missing meta.json is left alone; one that cannot be
/// read, parsed or written is reported on stderr, and the command still succeeds. The file is replaced in
/// one step, so a reader never sees half of it.
fn list_page(dir: &Path, key: &str) {
    let file = dir.join("meta.json");
    let content = match std::fs::read_to_string(&file) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => return page_list_failed(&file, &format!("cannot read it: {e}")),
    };
    let mut meta = match serde_json::from_str::<serde_json::Value>(&content) {
        Ok(meta) => meta,
        Err(e) => return page_list_failed(&file, &format!("cannot parse it: {e}")),
    };
    let Some(pages) = meta.get_mut("pages").and_then(|v| v.as_array_mut()) else {
        return;
    };
    if pages
        .iter()
        .any(|x| x.as_str() == Some("...") || x.as_str() == Some(key))
    {
        return;
    }
    pages.insert(0, serde_json::Value::String(key.to_string()));
    let out = match text::json_text(&meta) {
        Ok(out) => out,
        Err(e) => return page_list_failed(&file, &format!("cannot write it: {e}")),
    };
    let temp = dir.join(format!("meta.json.{}.tmp", std::process::id()));
    let written = std::fs::write(&temp, format!("{out}\n")).and_then(|()| std::fs::rename(&temp, &file));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&temp);
        page_list_failed(&file, &format!("cannot write it: {e}"));
    }
}

fn page_list_failed(file: &Path, why: &str) {
    eprintln!(
        "stone: the page list was not updated: {}: {why}; add the new note to its \"pages\" by hand",
        file.display()
    );
}

pub struct NewTask<'a> {
    pub title: &'a str,
    pub prefix: Option<&'a str>,
    pub priority: Option<&'a str>,
    pub milestone: Option<&'a str>,
    pub components: &'a [String],
    pub links: &'a [String],
    pub depends_on: &'a [String],
    pub text: Option<&'a str>,
}

/// task new: writes the task note and prints its key and path.
pub fn new_task(p: &Product, t: &NewTask) -> Result<u8> {
    if t.title.trim().is_empty() {
        bail!("the title is empty");
    }
    let dir = folder(p, "Task")?;
    let prefix = match t.prefix {
        Some(given) => p
            .map
            .task_key_prefixes
            .iter()
            .find(|x| !x.is_empty() && x.eq_ignore_ascii_case(given.trim()))
            .cloned()
            .with_context(|| {
                format!(
                    "{given:?} is not a task key prefix of the map; use one of: {}",
                    p.map.task_key_prefixes.join(", ")
                )
            })?,
        None => {
            p.map
                .task_key_prefixes
                .iter()
                .find(|x| !x.is_empty() && !owned_outside(p, x))
                .cloned()
                .with_context(|| match outside(p) {
                    Some(kind) => format!("every task key prefix of the map belongs to {kind}: create the task there"),
                    None => "\"task_key_prefixes\" in .relate/map.json is empty; name a prefix there, e.g. [\"AC\"]"
                        .to_string(),
                })?
        }
    };
    if owned_outside(p, &prefix) {
        bail!(
            "{prefix} tasks live in {}: create the task there; its copy reaches the vault with the next tracker sync",
            outside(p).unwrap_or_default()
        );
    }
    let milestones = folder(p, "Milestone").unwrap_or_else(|_| "delivery/milestones".into());
    let taken = tasks(p)?
        .iter()
        .filter(|n| prefix_of(&n.key) == prefix)
        .map(|n| number_of(&n.key))
        .max()
        .unwrap_or(0);
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut note = format!(
        "---\ntype: task\ntitle: {}\nstatus: todo\ncreated: {today}\n",
        quote(t.title)
    );
    if let Some(priority) = t.priority {
        note.push_str(&format!("priority: {}\n", priority.trim()));
    }
    if let Some(m) = t.milestone {
        note.push_str(&links("milestone", &[m.to_string()], &milestones));
    }
    note.push_str(&links("components", t.components, "architecture/components"));
    note.push_str(&links("depends_on", &in_copies(p, t.depends_on), &dir));
    note.push_str(&links("links", &in_copies(p, t.links), &dir));
    note.push_str("origin: vault\n---\n\n## Description\n\n");
    if let Some(body) = t.text {
        note.push_str(&format!("{}\n\n", body.trim()));
    }
    note.push_str("## Acceptance criteria\n");
    let (key, path) = create(p, &dir, &prefix, taken, &note)?;
    say!("{key}  {path}");
    Ok(0)
}

/// task move: sets the status of a task note, one of STATUSES (the command line checks it). Moving to done
/// stamps "closed:" unless the note has one; archived keeps it; an open status removes it. Only those two
/// lines change, and the line endings of the note stay. A copy of a tracker issue is never written.
pub fn move_task(p: &Product, key: &str, status: &str) -> Result<u8> {
    let all = tasks(p)?;
    let Some(note) = all.iter().find(|n| n.key.eq_ignore_ascii_case(key)) else {
        bail!("no task {key} in the vault; stone task list --all shows every task");
    };
    if note.copy || owned_outside(p, prefix_of(&note.key)) {
        bail!(
            "{} is a copy of an issue in {}: change its status there",
            note.key,
            outside(p).unwrap_or_else(|| "the tracker".into())
        );
    }
    let file = format!("{}/{}", p.root, note.path);
    let bytes = std::fs::read(&file).with_context(|| format!("cannot read {file}"))?;
    let crlf = bytes.windows(2).any(|w| w == b"\r\n");
    let content = text::normalise(&bytes);
    let Some(rest) = content.strip_prefix("---\n") else {
        bail!("{} has no front matter, so it has no status to set", note.path);
    };
    let Some(end) = rest.find("\n---") else {
        bail!("{} has no front matter, so it has no status to set", note.path);
    };
    let mut lines: Vec<String> = rest[..end].split('\n').map(str::to_string).collect();
    match lines.iter().position(|l| l.starts_with("status:")) {
        Some(i) => lines[i] = format!("status: {status}"),
        None => lines.push(format!("status: {status}")),
    }
    match status {
        "done" if !lines.iter().any(|l| l.starts_with("closed:")) => {
            lines.push(format!("closed: {}", chrono::Local::now().format("%Y-%m-%d")));
        }
        "todo" | "in-progress" | "review" => lines.retain(|l| !l.starts_with("closed:")),
        _ => {}
    }
    let out = format!("---\n{}{}", lines.join("\n"), &rest[end..]);
    let out = if crlf { out.replace('\n', "\r\n") } else { out };
    std::fs::write(&file, out).with_context(|| format!("cannot write {file}"))?;
    say!(
        "{}  {} -> {status}",
        note.key,
        if note.status.is_empty() { "-" } else { &note.status }
    );
    Ok(0)
}

/// milestone list: each milestone with its status and how many of its tasks are done.
pub fn milestones(p: &Product, all: bool) -> Result<u8> {
    let list = read_notes(p, &folder(p, "Milestone")?, false);
    // Without a Task folder no note of the vault is a task: the counts are 0/0 (copies still count).
    let own = folder(p, "Task").map(|d| read_notes(p, &d, false)).unwrap_or_default();
    let tasks = with_copies(p, own);
    let mut shown = 0;
    for m in list.iter().filter(|m| all || open(&m.status)) {
        let of: Vec<&Note> = tasks.iter().filter(|t| t.milestones.contains(&m.key)).collect();
        let done = of.iter().filter(|t| !open(&t.status)).count();
        say!(
            "{}  {}  {done}/{} done  {}",
            m.key,
            if m.status.is_empty() { "-" } else { &m.status },
            of.len(),
            m.title
        );
        shown += 1;
    }
    if shown == 0 {
        say!("no milestones match");
        return Ok(1);
    }
    Ok(0)
}

/// milestone new: writes the milestone note and prints its key and path.
pub fn new_milestone(p: &Product, title: &str, target: Option<&str>, body: Option<&str>) -> Result<u8> {
    if title.trim().is_empty() {
        bail!("the title is empty");
    }
    let dir = folder(p, "Milestone")?;
    let taken = read_notes(p, &dir, false)
        .iter()
        .filter(|n| prefix_of(&n.key) == "M")
        .map(|n| number_of(&n.key))
        .max()
        .unwrap_or(0);
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut note = format!(
        "---\ntype: milestone\ntitle: {}\nstatus: planned\ncreated: {today}\n",
        quote(title)
    );
    if let Some(target) = target {
        note.push_str(&format!("target: {}\n", target.trim()));
    }
    note.push_str("origin: vault\n---\n\n## Description\n");
    if let Some(body) = body {
        note.push_str(&format!("\n{}\n", body.trim()));
    }
    let (key, path) = create(p, &dir, "M", taken, &note)?;
    say!("{key}  {path}");
    Ok(0)
}
