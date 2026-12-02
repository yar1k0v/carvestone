//! Where a product keeps its things: the root folder, .relate/map.json, the graph and the sync report.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use indexmap::IndexMap;
use regex::Regex;
use serde::{Deserialize, Serialize};

/// Folders no walk enters.
pub const SKIP: [&str; 10] = [
    ".git",
    "node_modules",
    "archive",
    ".relate",
    ".obsidian",
    "bin",
    "obj",
    "build",
    "dist",
    ".dart_tool",
];

/// .relate/map.json: where each kind of knowledge lives in this product.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Map {
    #[serde(default)]
    pub product: String,
    /// The markdown vault, relative to the root. Empty: no vault.
    #[serde(default)]
    pub vault: String,
    /// Git repositories, relative to the root. "." is the root itself.
    #[serde(default)]
    pub repos: Vec<String>,
    /// Folders outside the vault whose markdown files are documents too.
    #[serde(default)]
    pub doc_roots: Vec<String>,
    #[serde(default)]
    pub task_key_prefixes: Vec<String>,
    #[serde(default)]
    pub tracker: serde_json::Value,
    /// Vault folder to node label; the longest folder that matches wins.
    #[serde(default)]
    pub labels: IndexMap<String, String>,
    /// Front matter key to relationship type.
    #[serde(default)]
    pub relations: IndexMap<String, String>,
    #[serde(default)]
    pub jira_folder: String,
    #[serde(default)]
    pub memory_folder: String,
}

pub struct Product {
    /// Absolute, with forward slashes, no trailing slash.
    pub root: String,
    pub map: Map,
    pub graph: PathBuf,
    /// last-sync.json, beside the graph folder.
    pub report: PathBuf,
}

impl Product {
    /// Opens the product at --root, or the first folder at or above the current one that holds .relate/map.json.
    pub fn find(root: Option<&Path>, graph: Option<&Path>) -> Result<Self> {
        let root = match root {
            Some(r) => std::path::absolute(r)?,
            None => {
                let cwd = std::env::current_dir()?;
                cwd.ancestors()
                    .find(|d| d.join(".relate/map.json").is_file())
                    .map(Path::to_path_buf)
                    .with_context(|| {
                        format!(
                            "no .relate/map.json in {} or above it; run stone init, or pass --root",
                            cwd.display()
                        )
                    })?
            }
        };
        let file = root.join(".relate/map.json");
        let text = std::fs::read_to_string(&file).with_context(|| format!("cannot read {}", file.display()))?;
        let map: Map = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .with_context(|| format!("{} is not a valid map", file.display()))?;
        for name in map.labels.values().chain(map.relations.values()) {
            if !is_name(name) {
                bail!(
                    "{}: {name:?} is not a plain name (letters, digits, underscore)",
                    file.display()
                );
            }
        }
        let graph = graph_dir(&root, graph)?;
        let report = graph.parent().unwrap_or(&root).join("last-sync.json");
        Ok(Self {
            root: slashes(&root),
            map,
            graph,
            report,
        })
    }

    /// The task-key pattern, e.g. \b(?:AC|TMNTRNG)-\d+\b. None when the map names no prefix.
    pub fn key_pattern(&self) -> Option<Regex> {
        let prefixes: Vec<String> = self
            .map
            .task_key_prefixes
            .iter()
            .filter(|p| !p.is_empty())
            .map(|p| regex::escape(p))
            .collect();
        if prefixes.is_empty() {
            return None;
        }
        Regex::new(&format!(r"\b(?:{})-\d+\b", prefixes.join("|"))).ok()
    }

    /// The vault and the document roots, in the order they are read.
    pub fn doc_roots(&self) -> Vec<&str> {
        std::iter::once(self.map.vault.as_str())
            .chain(self.map.doc_roots.iter().map(String::as_str))
            .filter(|r| !r.is_empty())
            .collect()
    }

    /// The folder of a repository, for git -C.
    pub fn repo_dir(&self, repo: &str) -> String {
        if repo == "." {
            self.root.clone()
        } else {
            format!("{}/{repo}", self.root)
        }
    }
}

pub fn graph_dir(root: &Path, graph: Option<&Path>) -> Result<PathBuf> {
    Ok(match graph {
        Some(g) => std::path::absolute(g)?,
        None => root.join(".relate").join("graph"),
    })
}

pub fn slashes(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_string()
}

/// A label or relationship type that can be written into a statement as it is.
pub fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
