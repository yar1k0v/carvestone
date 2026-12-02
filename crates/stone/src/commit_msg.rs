//! commit-msg --check: a commit message must name a task of this product.
//!
//! Called by the git commit-msg hook on every commit, so it reads files only and never opens the graph.

use std::path::Path;

use anyhow::{Context, Result};

use crate::product::{Map, slashes};
use crate::scan::walk_md;
use crate::text;

/// Messages git or its tools write; they need no task key.
const EXEMPT: [&str; 4] = ["Merge ", "Revert ", "fixup! ", "squash! "];

/// 0 when the message passes, 1 with two lines on stderr when it names no task key.
/// A product without a map, or whose map names no key prefix, has not adopted the rule: 0.
pub fn check(root: Option<&Path>, file: &Path) -> Result<u8> {
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    let message = message(&text::normalise(&bytes));
    if EXEMPT.iter().any(|start| message.starts_with(start)) {
        return Ok(0);
    }
    let root = match root {
        Some(r) => std::path::absolute(r)?,
        None => {
            let cwd = std::env::current_dir()?;
            let found = cwd.ancestors().find(|d| d.join(".relate/map.json").is_file());
            let Some(found) = found else { return Ok(0) };
            found.to_path_buf()
        }
    };
    let map_file = root.join(".relate/map.json");
    let Ok(json) = std::fs::read_to_string(&map_file) else {
        return Ok(0);
    };
    let map: Map = serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .with_context(|| format!("{} is not a valid map", map_file.display()))?;
    let Some(pattern) = map.key_pattern() else {
        return Ok(0);
    };
    let mut keys: Vec<&str> = pattern.find_iter(&message).map(|m| m.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    if keys.is_empty() {
        let prefixes: Vec<&str> = map.task_key_prefixes.iter().map(String::as_str).collect();
        let first = prefixes.iter().find(|p| !p.is_empty()).unwrap_or(&"");
        eprintln!("commit message names no task key ({})", prefixes.join("-n, ") + "-n");
        eprintln!("example: fix: sync skips an empty note ({first}-12)");
        return Ok(1);
    }
    // A key with no note is allowed: a new tracker issue may not be mirrored into the vault yet.
    if let Some(notes) = task_notes(&slashes(&root), &map) {
        keys.retain(|k| !notes.iter().any(|n| n == k));
        if !keys.is_empty() {
            eprintln!("warning: no task note for {} in the vault yet", keys.join(", "));
        }
    }
    Ok(0)
}

/// The message without comment lines, and without what follows the scissors line of commit --verbose.
fn message(text: &str) -> String {
    let lines = text
        .lines()
        .take_while(|l| !(l.starts_with("# ---") && l.contains(">8")));
    let kept: Vec<&str> = lines.filter(|l| !l.starts_with('#')).collect();
    kept.join("\n").trim().to_string()
}

/// The names of the notes in the folders the map labels Task. None: the map names no such folder.
fn task_notes(root: &str, map: &Map) -> Option<Vec<String>> {
    let folders: Vec<&String> = map
        .labels
        .iter()
        .filter(|(_, label)| label.as_str() == "Task")
        .map(|(folder, _)| folder)
        .collect();
    if map.vault.is_empty() || folders.is_empty() {
        return None;
    }
    let mut notes = Vec::new();
    for folder in folders {
        walk_md(root, &format!("{}/{folder}", map.vault), &mut |path, _| {
            let name = path.rsplit('/').next().unwrap_or("");
            notes.push(name.trim_end_matches(".md").to_string());
        });
    }
    Some(notes)
}
