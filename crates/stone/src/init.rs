//! init: everything a product needs before the first sync. It writes only what is missing:
//! the map, the schema, the ignore list for the derived files, the vault, and on request the hooks.

use std::path::Path;

use anyhow::{Context, Result, bail};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::json;

use crate::convert;
use crate::product::{Map, SKIP, slashes};
use crate::scan::{git, walk_md};
use crate::text;
use crate::vault::{self, LABELS, RELATIONS};

/// The schema document sync stores in the graph.
const ONTOLOGY: &str = include_str!("ontology.yaml");

/// The derived files, kept out of git without a change to the product's own ignore list.
/// The graph, the folders a sync builds in and moves the old graph to (graph.build-*, graph.old-*),
/// the lock of a running sync (graph.lock) and the report with its temporary copy.
const GITIGNORE: &str = "# Derived by stone sync. Safe to delete when no stone runs: sync writes them again.\n\
graph/\ngraph.*/\ngraph.lock*\nlast-sync.json*\n";

/// What stone 0.7.0 wrote before a sync had a lock and build folders of its own. Such a file is replaced.
const GITIGNORE_BEFORE: &str = "# Derived by stone sync. Safe to delete: sync writes them again.\n\
graph/\ngraph.new/\ngraph.old/\nlast-sync.json\ncsv/\n";

/// The folder a new vault gets when the product has none.
const VAULT: &str = "knowledge";

/// The folder of an old-format store.
const OLD_STORE: &str = "stone";

/// Passes when there is no stone on PATH, when it is the old stone (before 0.7 the check asked for a
/// "Refs:" trailer), and when it has no commit-msg command.
const HOOK: &str = "#!/bin/sh\n\
# Written by stone init --hooks. The commit message must name a task key of the product.\n\
version=$(stone --version 2>/dev/null) || exit 0\n\
case \"$version\" in \"stone 0.\"[0-6].*) exit 0 ;; esac\n\
stone commit-msg --help >/dev/null 2>&1 || exit 0\n\
exec stone commit-msg --check \"$1\"\n";

/// The one line a commit-msg hook needs to call the check.
const HOOK_LINE: &str = "exec stone commit-msg --check \"$1\"";

pub fn init(dir: &Path, name: Option<&str>, hooks: bool, skills: bool) -> Result<u8> {
    let root = slashes(&std::path::absolute(dir).with_context(|| format!("{} is not a path", dir.display()))?);
    if !Path::new(&root).is_dir() {
        bail!("{root} is not a folder; run stone init in the product folder, or pass --root");
    }
    let exists = |rel: &str| Path::new(&format!("{root}/{rel}")).exists();
    let map_file = ".relate/map.json";
    let existing = if exists(map_file) {
        Some(Map::read(Path::new(&format!("{root}/{map_file}")))?)
    } else {
        None
    };
    let old = OldStore::find(&root);
    let folder_name = root.rsplit('/').next().unwrap_or("");
    let product = name
        .map(str::to_string)
        .or_else(|| existing.as_ref().map(|m| m.product.clone()).filter(|p| !p.is_empty()))
        .or_else(|| old.as_ref().and_then(|o| o.project.clone()))
        .unwrap_or_else(|| folder_name.to_string());

    let mut done: Vec<String> = Vec::new();

    // The vault first: the map is then written from what the folder holds.
    let found = Folders::find(&root, old.is_some());
    let vault = match &existing {
        Some(map) => map.vault.clone(),
        None => found.vault.clone().unwrap_or_else(|| VAULT.to_string()),
    };
    if vault.is_empty() {
        done.push("no vault: \"vault\" in .relate/map.json is empty".into());
    } else if exists(&vault) {
        done.push(format!("{vault}/ exists; left as it is"));
    } else if old.is_some() {
        let conversion = convert::convert(&root, OLD_STORE, &product)?;
        write_vault(&root, &vault, &conversion.files)?;
        let report_file = ".relate/conversion.json";
        write_new(
            &root,
            report_file,
            &format!("{}\n", text::json_text(&conversion.report)?),
        )?;
        done.push(format!(
            "wrote {vault}/ from {OLD_STORE}/, which is unchanged: {}",
            conversion_line(&conversion.report)
        ));
        for line in conversion.report.not_converted.iter() {
            done.push(format!("  not converted: {line}"));
        }
        done.push(format!(
            "  the full report, with every old id and its new path: {report_file}"
        ));
    } else {
        let files = vault::pages(&product, &[], false)?;
        write_vault(&root, &vault, &files)?;
        done.push(format!("wrote {vault}/: the empty folders of the standard layout"));
    }

    let map = match existing {
        Some(map) => {
            done.push(format!("{map_file} exists; left as it is"));
            map
        }
        None => {
            let map = new_map(&root, &product, &vault, found, old.as_ref())?;
            write_new(&root, map_file, &format!("{}\n", text::json_text(&map)?))?;
            done.push(format!(
                "wrote {map_file}: vault {}, repositories {}, task keys {}",
                or_none(std::slice::from_ref(&map.vault)),
                or_none(&map.repos),
                or_none(&map.task_key_prefixes)
            ));
            map
        }
    };
    for (file, content) in [(".relate/ontology.yaml", ONTOLOGY), (".relate/.gitignore", GITIGNORE)] {
        let path = format!("{root}/{file}");
        let before = std::fs::read(&path).is_ok_and(|bytes| text::normalise(&bytes) == GITIGNORE_BEFORE);
        if content == GITIGNORE && before {
            std::fs::write(&path, content).with_context(|| format!("cannot write {path}"))?;
            done.push(format!(
                "updated {file}: it was the list an earlier stone wrote, without the lock and the build folders"
            ));
        } else if exists(file) {
            done.push(format!("{file} exists; left as it is"));
        } else {
            write_new(&root, file, content)?;
            done.push(format!("wrote {file}"));
        }
    }
    if hooks {
        done.extend(write_hooks(&root, &map)?);
    }
    if skills {
        done.extend(crate::skills::write(&root)?);
    }

    say!("{product}, in {root}");
    for line in &done {
        say!("- {line}");
    }
    if map.task_key_prefixes.iter().all(String::is_empty) {
        say!(
            "- no task key prefix known: name it under \"task_key_prefixes\" in {map_file} (SHOP for keys like SHOP-12); until then commits and documents are not linked to tasks"
        );
    }
    if !hooks {
        say!("- no commit hooks written; stone init --hooks adds a commit-msg hook to every repository of the map");
    }
    say!("\nNext: stone sync");
    say!("\nFor the product's AGENTS.md:\n\n{}", agents_block(&map));
    Ok(0)
}

/// An old-format store: root/stone with its config.yml and at least one of its note folders.
struct OldStore {
    project: Option<String>,
    task_prefix: Option<String>,
}

impl OldStore {
    fn find(root: &str) -> Option<Self> {
        let dir = format!("{root}/{OLD_STORE}");
        let config = std::fs::read(format!("{dir}/config.yml")).ok()?;
        let has_notes = ["tasks", "docs", "arch", "decisions", "mem"]
            .iter()
            .any(|f| Path::new(&format!("{dir}/{f}")).is_dir());
        if !has_notes {
            return None;
        }
        let config = text::normalise(&config);
        let value = |key: &str| {
            let line = config.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
            Some(line.trim().trim_matches(['\'', '"']).to_string()).filter(|v| !v.is_empty())
        };
        Some(Self {
            project: value("project"),
            task_prefix: value("task_prefix"),
        })
    }
}

/// What the product folder holds, by a look at its direct subfolders.
struct Folders {
    repos: Vec<String>,
    /// A folder that is a vault already: it has .obsidian, or it is named knowledge or vault and holds notes.
    vault: Option<String>,
}

impl Folders {
    fn find(root: &str, old_store: bool) -> Self {
        let folders: Vec<String> = subfolders(root)
            .into_iter()
            // The old store can be a repository of its own; its history is not the product's.
            .filter(|f| !(old_store && f == OLD_STORE))
            .collect();
        let is_repo = |f: &str| Path::new(&format!("{root}/{f}/.git")).exists();
        let mut repos: Vec<String> = folders.iter().filter(|f| is_repo(f)).cloned().collect();
        if repos.is_empty() && Path::new(&format!("{root}/.git")).exists() {
            repos.push(".".into());
        }
        let has_notes = |f: &str| {
            let mut n = 0;
            walk_md(root, f, &[], &mut |_, _| n += 1);
            n > 0
        };
        let mut plain = folders.iter().filter(|f| !repos.contains(f));
        let vault = plain
            .clone()
            .find(|f| Path::new(&format!("{root}/{f}/.obsidian")).is_dir())
            .or_else(|| plain.find(|f| [VAULT, "vault"].contains(&f.as_str()) && has_notes(f)))
            .cloned();
        Self { repos, vault }
    }
}

/// The map of a product that has none, from what its folder holds.
fn new_map(root: &str, product: &str, vault: &str, found: Folders, old: Option<&OldStore>) -> Result<Map> {
    let repos = found.repos;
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
        .filter(|d| d != vault && Path::new(&format!("{root}/{d}")).is_dir())
        .collect();

    let in_vault = |folder: &str| Path::new(&format!("{root}/{vault}/{folder}")).is_dir();
    // One standard folder is enough to take the vault for the standard layout: the map then names all of
    // them, so a folder added later (the first memory, the first plan) gets its label without a map change.
    let standard = LABELS.iter().any(|(f, _)| in_vault(f));
    let mut labels: IndexMap<String, String> = LABELS
        .iter()
        .filter(|_| standard)
        .map(|(f, l)| (f.to_string(), l.to_string()))
        .collect();
    if labels.is_empty() {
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

    // Task key prefixes: the one the old store used, and those in the names of the task notes (SHOP-110.md gives AC).
    let key = Regex::new(r"^([A-Z][A-Z0-9]*)-\d+\.md$")?;
    let mut prefixes: Vec<String> = old.and_then(|o| o.task_prefix.clone()).into_iter().collect();
    for (folder, _) in labels.iter().filter(|(_, l)| l.as_str() == "Task") {
        walk_md(root, &format!("{vault}/{folder}"), &[], &mut |path, _| {
            let name = path.rsplit('/').next().unwrap_or("");
            if let Some(c) = key.captures(name).filter(|c| !prefixes.contains(&c[1].to_string())) {
                prefixes.push(c[1].to_string());
            }
        });
    }

    Ok(Map {
        product: product.to_string(),
        vault: vault.to_string(),
        repos,
        doc_roots,
        skip: Vec::new(),
        task_key_prefixes: prefixes,
        tracker: json!({"kind": "", "site": "", "projects": []}),
        labels,
        relations: RELATIONS.iter().map(|(k, t)| (k.to_string(), t.to_string())).collect(),
        jira_folder,
        memory_folder,
    })
}

/// Writes a file that must not exist yet, with the folders above it.
fn write_new(root: &str, rel: &str, content: &str) -> Result<()> {
    let path = format!("{root}/{rel}");
    if let Some((dir, _)) = path.rsplit_once('/') {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {dir}"))?;
    }
    let mut file = std::fs::File::create_new(&path).with_context(|| format!("cannot write {path}"))?;
    std::io::Write::write_all(&mut file, content.as_bytes()).with_context(|| format!("cannot write {path}"))
}

/// Writes a whole new vault. The files go to a folder beside it first, so a vault that exists is complete.
fn write_vault(root: &str, vault: &str, files: &[(String, String)]) -> Result<()> {
    // The folder has a name of its own, so two inits at the same moment do not write into each other's.
    let part = format!("{vault}.stone-init-{}", crate::lock::unique());
    let part_dir = format!("{root}/{part}");
    for (path, content) in files {
        write_new(root, &format!("{part}/{path}"), content)?;
    }
    let renamed = std::fs::rename(&part_dir, format!("{root}/{vault}"));
    if renamed.is_err() && Path::new(&format!("{root}/{vault}")).exists() {
        // Another init wrote the vault in the meantime: that one stays.
        let _ = std::fs::remove_dir_all(&part_dir);
        bail!("{vault}/ was written by another stone init at the same moment; run stone init again");
    }
    renamed.with_context(|| format!("the vault is complete in {part_dir}, but it cannot be renamed to {vault}"))
}

fn conversion_line(report: &convert::Report) -> String {
    let count = |key: &str| report.counts.get(key).copied().unwrap_or(0);
    let sum = |prefix: &str| -> i64 {
        let matching = report.counts.iter().filter(|(k, _)| k.starts_with(prefix));
        matching.map(|(_, n)| n).sum()
    };
    let unresolved: i64 = report.unresolved.values().sum();
    let mut line = format!(
        "{} notes, {} links between them, {} links to code dropped, {} links that name no note",
        report.notes,
        sum("rel:") + count("body wikilinks rewritten"),
        sum("code links dropped:"),
        unresolved
    );
    let top: Vec<&str> = report.unresolved.keys().take(3).map(String::as_str).collect();
    if !top.is_empty() {
        line.push_str(&format!(" (e.g. {})", top.join("; ")));
    }
    line
}

/// One commit-msg hook per repository of the map. A repository that has one keeps it.
fn write_hooks(root: &str, map: &Map) -> Result<Vec<String>> {
    let mut done = Vec::new();
    for repo in &map.repos {
        let dir = if repo == "." {
            root.to_string()
        } else {
            format!("{root}/{repo}")
        };
        // Two lines: the git folder all work trees of the repository share, and where git looks for the hook.
        let asked = git(
            &dir,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--git-common-dir",
                "--git-path",
                "hooks/commit-msg",
            ],
        )?
        .unwrap_or_default();
        let mut lines = asked.lines().map(str::trim).filter(|l| !l.is_empty());
        let (Some(git_dir), Some(hook)) = (lines.next(), lines.next()) else {
            done.push(format!("{repo}: not a git repository; no hook written"));
            continue;
        };
        let path = Path::new(hook);
        // core.hooksPath can name any folder: one that every repository of the machine shares, or one
        // that is tracked in the repository. A hook written there is not this repository's alone.
        if !within(path, Path::new(git_dir)) {
            let folder = path.parent().map(slashes).unwrap_or_default();
            done.push(format!(
                "{repo}: no hook written. git is set (core.hooksPath) to take hooks from {folder}, which is outside {git_dir}; a hook there can run for other repositories too. To check commit messages there, add this line to the commit-msg hook in that folder yourself: {HOOK_LINE}"
            ));
            continue;
        }
        if path.exists() || path.is_symlink() {
            done.push(format!("{repo}: has a commit-msg hook; left as it is ({hook})"));
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| format!("cannot create {}", parent.display()))?;
        }
        // Created only when it does not exist, in one step: a hook that appears in this moment is kept.
        match std::fs::File::create_new(path) {
            Ok(mut file) => std::io::Write::write_all(&mut file, HOOK.as_bytes()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                done.push(format!("{repo}: has a commit-msg hook; left as it is ({hook})"));
                continue;
            }
            Err(e) => Err(e),
        }
        .with_context(|| format!("cannot write {hook}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
                .with_context(|| format!("cannot make {hook} executable"))?;
        }
        done.push(format!("{repo}: wrote the commit-msg hook ({hook})"));
    }
    if map.repos.is_empty() {
        done.push("no hooks: the map names no repository".into());
    }
    Ok(done)
}

/// Whether path is inside dir. Both come from git in one form; Windows does not tell upper case from lower.
fn within(path: &Path, dir: &Path) -> bool {
    let form = |p: &Path| {
        let p = slashes(p);
        if cfg!(windows) { p.to_lowercase() } else { p }
    };
    Path::new(&form(path)).starts_with(form(dir))
}

fn or_none(names: &[String]) -> String {
    let names: Vec<&str> = names.iter().map(String::as_str).filter(|n| !n.is_empty()).collect();
    if names.is_empty() {
        "(none)".into()
    } else {
        names.join(", ")
    }
}

/// What an agent in the product needs to know about stone, to paste into AGENTS.md.
fn agents_block(map: &Map) -> String {
    let key = map.task_key_prefixes.iter().find(|p| !p.is_empty());
    let key = format!("{}-12", key.map_or("KEY", String::as_str));
    let vault = if map.vault.is_empty() { VAULT } else { &map.vault };
    format!(
        "## stone\n\n\
- `stone context {key}`: everything one task needs: its documents, components, folders, commits, changed files and text.\n\
- `stone find <words>`: searches documents, tasks, decisions, memories and commit messages.\n\
- `stone check`: broken and missing links. `stone sync`: rebuilds the graph; the commands above do it themselves after a change.\n\
- `stone remember \"<lesson>\" --about delivery/tasks/{key}`: saves a memory note in the vault.\n\
- Knowledge is in `{vault}/`: markdown notes with front matter and `[[links]]`. `.relate/map.json` says where everything is.\n\
- A document never points at code. Reach code through a task and its commits, or through a component and its folders.\n\
- Every commit message names a task key, for example `fix: sync skips an empty note ({key})`.\n\
- The agent skill `stone` (`.claude/skills/stone`, `.agents/skills/stone`) says how to work with tasks, the vault, memories and the graph."
    )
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
