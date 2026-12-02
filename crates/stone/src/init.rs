//! init: write .relate/map.json for a folder that has none, from what the folder holds.

use std::path::Path;

use anyhow::{Context, Result};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::json;

use crate::product::{Map, SKIP, slashes};
use crate::scan::walk_md;
use crate::text;

/// The vault folders of the documentation standard and the label each one gets.
const LABELS: [(&str, &str); 14] = [
    ("delivery/tasks", "Task"),
    ("delivery/jira", "Task"),
    ("delivery/plans", "Plan"),
    ("delivery/milestones", "Milestone"),
    ("delivery/releases", "Doc"),
    ("architecture/components", "Arch"),
    ("architecture/decisions", "Decision"),
    ("architecture", "Doc"),
    ("business", "Doc"),
    ("functional", "Doc"),
    ("operations", "Doc"),
    ("library/memory", "Memory"),
    ("library/references", "Ref"),
    ("library", "Doc"),
];

/// Front matter keys that hold [[links]] and the relationship each one becomes.
const RELATIONS: [(&str, &str); 12] = [
    ("links", "LINKS_TO"),
    ("depends_on", "DEPENDS_ON"),
    ("components", "ABOUT_COMPONENT"),
    ("plan", "HAS_PLAN"),
    ("milestone", "IN_MILESTONE"),
    ("parent", "PART_OF"),
    ("uses", "USES"),
    ("about", "ABOUT"),
    ("supersedes", "SUPERSEDES"),
    ("jira", "TRACKED_AS"),
    ("realises", "REALISES"),
    ("tasks", "LINKS_TO"),
];

pub fn init(dir: &Path) -> Result<u8> {
    let root = slashes(&std::path::absolute(dir)?);
    let file = format!("{root}/.relate/map.json");
    if Path::new(&file).exists() {
        println!("{file} exists; left as it is");
        return Ok(0);
    }
    let folders = subfolders(&root);
    let mut repos: Vec<String> = folders
        .iter()
        .filter(|f| Path::new(&format!("{root}/{f}/.git")).exists())
        .cloned()
        .collect();
    if repos.is_empty() && Path::new(&format!("{root}/.git")).exists() {
        repos.push(".".into());
    }
    let plain: Vec<&String> = folders.iter().filter(|f| !repos.contains(f)).collect();
    let has_notes = |f: &str| {
        let mut n = 0;
        walk_md(&root, f, &mut |_, _| n += 1);
        n > 0
    };
    let vault = plain
        .iter()
        .find(|f| Path::new(&format!("{root}/{f}/.obsidian")).is_dir())
        .or_else(|| {
            plain
                .iter()
                .find(|f| ["knowledge", "vault"].contains(&f.as_str()) && has_notes(f))
        })
        .map(|f| f.to_string())
        .unwrap_or_default();
    let docs = |repo: &String| {
        if repo == "." {
            "docs".to_string()
        } else {
            format!("{repo}/docs")
        }
    };
    let doc_roots: Vec<String> = repos
        .iter()
        .map(docs)
        .filter(|d| *d != vault && Path::new(&format!("{root}/{d}")).is_dir())
        .collect();

    let in_vault = |folder: &str| !vault.is_empty() && Path::new(&format!("{root}/{vault}/{folder}")).is_dir();
    // One standard folder is enough to take the vault for the standard layout: the map then names all of
    // them, so a folder added later (the first memory, the first plan) gets its label without a map change.
    let standard = LABELS.iter().any(|(f, _)| in_vault(f));
    let mut labels: IndexMap<String, String> = LABELS
        .iter()
        .filter(|_| standard)
        .map(|(f, l)| (f.to_string(), l.to_string()))
        .collect();
    if labels.is_empty() && !vault.is_empty() {
        // Not the standard layout: every top folder holds documents, a few names say more.
        for f in subfolders(&format!("{root}/{vault}")) {
            let label = match f.as_str() {
                "tasks" => "Task",
                "plans" => "Plan",
                "milestones" => "Milestone",
                "decisions" => "Decision",
                "memory" | "memories" => "Memory",
                "references" => "Ref",
                _ => "Doc",
            };
            labels.insert(f, label.into());
        }
    }
    let folder_of = |label: &str, standard: &str| {
        let found = labels
            .iter()
            .find(|(f, l)| l.as_str() == label && (label != "Task" || f.ends_with("jira")));
        found.map_or_else(|| standard.to_string(), |(f, _)| f.clone())
    };
    let (jira_folder, memory_folder) = (
        folder_of("Task", "delivery/jira"),
        folder_of("Memory", "library/memory"),
    );

    // Task key prefixes, from the names of the task notes: AC-110.md gives AC.
    let key = Regex::new(r"^([A-Z][A-Z0-9]*)-\d+\.md$")?;
    let mut prefixes: Vec<String> = Vec::new();
    for (folder, _) in labels.iter().filter(|(_, l)| l.as_str() == "Task") {
        walk_md(&root, &format!("{vault}/{folder}"), &mut |path, _| {
            let name = path.rsplit('/').next().unwrap_or("");
            if let Some(c) = key.captures(name).filter(|c| !prefixes.contains(&c[1].to_string())) {
                prefixes.push(c[1].to_string());
            }
        });
    }

    let map = Map {
        product: root.rsplit('/').next().unwrap_or("").to_string(),
        vault,
        repos,
        doc_roots,
        task_key_prefixes: prefixes,
        tracker: json!({"kind": "", "site": "", "projects": []}),
        labels,
        relations: RELATIONS.iter().map(|(k, t)| (k.to_string(), t.to_string())).collect(),
        jira_folder,
        memory_folder,
    };
    std::fs::create_dir_all(format!("{root}/.relate"))?;
    let json = text::json_text(&map)?;
    std::fs::write(&file, format!("{json}\n")).with_context(|| format!("cannot write {file}"))?;
    println!("wrote {file}\n{json}");
    Ok(0)
}

/// The direct subfolders worth looking at, by name.
fn subfolders(dir: &str) -> Vec<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let dirs = entries
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = dirs
        .filter(|n| !n.starts_with('.') && !SKIP.contains(&n.as_str()))
        .collect();
    names.sort();
    names
}
