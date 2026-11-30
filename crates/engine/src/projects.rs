//! The user's project list: `~/.stone/projects.yml` (`STONE_PROJECTS` names another file), beside
//! the user memory bank. Projects are added by hand, never discovered; `stone serve` opens any of
//! them and the web UI switches between them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::repo::{EngineError, Repo};
use carvestone_store::StoreError;

/// One listed project: the name the URL uses and the folder that holds its `stone/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ListedProject {
    pub name: String,
    pub path: String,
    /// Its `stone/config.yml` is there now; never stored.
    pub present: bool,
}

/// A project as the file stores it.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    name: String,
    path: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ListFile {
    #[serde(default)]
    projects: Vec<Stored>,
}

/// The list file: `STONE_PROJECTS` when set and not empty, else `.stone/projects.yml` under HOME,
/// else under USERPROFILE. `var` reads the environment.
pub fn list_file(var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, EngineError> {
    let set = |key: &str| var(key).filter(|v| !v.is_empty());
    if let Some(file) = set("STONE_PROJECTS") {
        return Ok(PathBuf::from(file));
    }
    set("HOME")
        .or_else(|| set("USERPROFILE"))
        .map(|home| PathBuf::from(home).join(".stone").join("projects.yml"))
        .ok_or_else(|| EngineError::Invalid("set STONE_PROJECTS or HOME to place the project list".into()))
}

/// The list file of this process.
pub fn default_file() -> Result<PathBuf, EngineError> {
    list_file(|key| std::env::var_os(key))
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> EngineError + '_ {
    move |source| {
        StoreError::Io {
            path: path.display().to_string(),
            source,
        }
        .into()
    }
}

/// A path as the list writes it: absolute, forward slashes.
fn shown(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn same_path(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(windows) {
        norm(a).eq_ignore_ascii_case(&norm(b))
    } else {
        norm(a) == norm(b)
    }
}

/// Every listed project in the order added, each marked present or not; no file is an empty list.
pub fn load(file: &Path) -> Result<Vec<ListedProject>, EngineError> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io(file)(e)),
    };
    let parsed: ListFile = serde_norway::from_str(&text)
        .map_err(|e| EngineError::Invalid(format!("{} is not a project list: {e}", file.display())))?;
    Ok(parsed
        .projects
        .into_iter()
        .map(|p| ListedProject {
            present: Path::new(&p.path).join("stone").join("config.yml").is_file(),
            name: p.name,
            path: p.path,
        })
        .collect())
}

fn save(file: &Path, projects: &[ListedProject]) -> Result<(), EngineError> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(io(dir))?;
    }
    let list = ListFile {
        projects: projects
            .iter()
            .map(|p| Stored {
                name: p.name.clone(),
                path: p.path.clone(),
            })
            .collect(),
    };
    let text = serde_norway::to_string(&list).map_err(|e| EngineError::Invalid(e.to_string()))?;
    let tmp = file.with_extension("yml.tmp");
    std::fs::write(&tmp, text).map_err(io(&tmp))?;
    std::fs::rename(&tmp, file).map_err(io(file))
}

/// The name a URL can carry: the project's config name with every character outside
/// `[A-Za-z0-9._-]` turned into `-`, else the folder name.
pub fn url_name(repo: &Repo, root: &Path) -> String {
    let raw = Some(repo.store.config.project.trim())
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "project".into());
    let name: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    name.trim_matches('-').to_string()
}

/// What `add` did.
#[derive(Debug, Clone, Serialize)]
pub struct Added {
    pub project: ListedProject,
    /// False when the folder was listed already.
    pub added: bool,
}

/// Lists the store at `root`, which must exist. A listed folder changes nothing; a name another
/// folder holds gets `-2`, `-3` and so on.
pub fn add(file: &Path, root: &Path) -> Result<Added, EngineError> {
    let root = std::path::absolute(root).map_err(io(root))?;
    let repo = Repo::open(&root)?;
    let root = repo.store.layout.root.clone();
    let path = shown(&root);
    let mut list = load(file)?;
    if let Some(found) = list.iter().find(|p| same_path(&p.path, &path)) {
        return Ok(Added {
            project: found.clone(),
            added: false,
        });
    }
    let base = url_name(&repo, &root);
    let mut name = base.clone();
    let mut n = 2;
    while list.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
        name = format!("{base}-{n}");
        n += 1;
    }
    let project = ListedProject {
        name,
        path,
        present: true,
    };
    list.push(project.clone());
    save(file, &list)?;
    Ok(Added { project, added: true })
}

/// Drops the project named `key` (its name or its path) from the list; its files stay.
pub fn remove(file: &Path, key: &str) -> Result<ListedProject, EngineError> {
    let mut list = load(file)?;
    let at = list
        .iter()
        .position(|p| p.name.eq_ignore_ascii_case(key.trim()) || same_path(&p.path, key.trim()))
        .ok_or_else(|| EngineError::Invalid(format!("no listed project is named {key}; see `stone project list`")))?;
    let gone = list.remove(at);
    save(file, &list)?;
    Ok(gone)
}

/// The listed project whose folder is `root`, if any.
pub fn find_by_path(list: &[ListedProject], root: &Path) -> Option<ListedProject> {
    let path = shown(root);
    list.iter().find(|p| same_path(&p.path, &path)).cloned()
}
