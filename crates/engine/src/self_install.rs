//! `stone self`: one stone on PATH that every project shares, or a copy inside one repo, and the
//! switch between the two. Switching re-points the merge driver and stone's own commit-msg hook;
//! a hook changed by hand is left as it is.
//!
//! A running exe cannot be overwritten on Windows, but it can be renamed, so a copy that is in use
//! is set aside as `<exe>.old-<pid>-<n>` and removed by a later install. The new copy is written under a
//! temporary name first and renamed into place, so another agent that starts stone at that moment
//! never runs half a file.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::code_native::find_program;
use crate::commit_msg::{self, hook_text, is_stock_hook};
use crate::create::{append_lines, merge_driver_command};
use crate::repo::{EngineError, Repo};

/// The git config key that names the merge driver.
const DRIVER_KEY: &str = "merge.stone.driver";

/// How every command `merge_driver_command` builds ends.
const DRIVER_TAIL: &str = " merge-file %O %A %B %P";

/// The file name of the stone binary on this platform: `stone.exe` on Windows, `stone` elsewhere.
pub fn exe_name() -> String {
    format!("stone{}", std::env::consts::EXE_SUFFIX)
}

/// Where the copy inside a repo sits: `<root>/stone.exe` on Windows. Elsewhere the binary is named
/// `stone`, which is the store folder's name, so the copy sits in `<root>/.stone/`.
pub fn vendored_path(root: &Path) -> PathBuf {
    let name = exe_name();
    if root.join(&name).is_dir() || name == "stone" {
        root.join(".stone").join(name)
    } else {
        root.join(name)
    }
}

/// A path as people read it: absolute when it can be, with `/` separators.
pub fn slashes(path: &Path) -> String {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    path.display().to_string().replace('\\', "/")
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn io_error(path: &Path, err: &std::io::Error) -> EngineError {
    EngineError::Invalid(format!("cannot write {}: {err}", path.display()))
}

/// How an agent should call this stone: `stone` when PATH finds this very file, `./<path>` when it
/// sits under `root`, else its absolute path.
pub fn invocation_form(root: Option<&Path>, exe: &Path, path_var: Option<&OsString>) -> String {
    if let Some(found) = path_var.and_then(|p| find_program("stone", p))
        && same_file(&found, exe)
    {
        return "stone".to_string();
    }
    if let Some(root) = root {
        let canon = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if let Ok(rel) = canon(exe).strip_prefix(canon(root)) {
            return format!("./{}", rel.display().to_string().replace('\\', "/"));
        }
    }
    slashes(exe)
}

/// Whether `dir` is one of the folders of `path_var`.
pub fn dir_on_path(dir: &Path, path_var: &OsString) -> bool {
    std::env::split_paths(path_var).any(|p| same_file(&p, dir))
}

/// The bin folder a global install writes to: `--dir`, else `STONE_BIN_DIR`, else `<home>/.local/bin`.
pub fn bin_dir(dir: Option<&Path>, env_dir: Option<&OsString>, home: Option<&Path>) -> Result<PathBuf, EngineError> {
    let chosen = match (dir, env_dir.filter(|v| !v.is_empty()), home) {
        (Some(dir), _, _) => dir.to_path_buf(),
        (None, Some(env), _) => PathBuf::from(env),
        (None, None, Some(home)) => home.join(".local").join("bin"),
        (None, None, None) => {
            return Err(EngineError::Invalid(
                "no home folder: neither HOME nor USERPROFILE is set; name the folder with --dir".to_string(),
            ));
        }
    };
    std::path::absolute(&chosen).map_err(|err| EngineError::Invalid(format!("cannot use {}: {err}", chosen.display())))
}

/// What `place_copy` did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Placed {
    pub target: PathBuf,
    /// False when the running stone already is the target file.
    pub copied: bool,
    /// Old copies that are still running, so they could not be removed yet.
    pub set_aside: Vec<PathBuf>,
}

/// Copies `exe` to `dir/<exe_name>`. An old copy there is renamed aside first (it may be running),
/// and old copies set aside before are removed when nothing runs them any more.
pub fn place_copy(exe: &Path, dir: &Path) -> Result<Placed, EngineError> {
    fs::create_dir_all(dir).map_err(|err| io_error(dir, &err))?;
    let name = exe_name();
    let target = dir.join(&name);
    if target.is_dir() {
        return Err(EngineError::Invalid(format!(
            "{} is a folder; stone cannot be copied over it",
            target.display()
        )));
    }
    if same_file(&target, exe) {
        return Ok(Placed {
            target,
            copied: false,
            set_aside: Vec::new(),
        });
    }
    let fresh = dir.join(format!("{name}.new-{}", std::process::id()));
    fs::copy(exe, &fresh).map_err(|err| io_error(&fresh, &err))?;
    let mut aside = None;
    if target.exists() {
        let pid = std::process::id();
        let mut n = 1;
        let mut old = dir.join(format!("{name}.old-{pid}-{n}"));
        while old.exists() {
            n += 1;
            old = dir.join(format!("{name}.old-{pid}-{n}"));
        }
        if let Err(err) = fs::rename(&target, &old) {
            let _ = fs::remove_file(&fresh);
            return Err(io_error(&target, &err));
        }
        aside = Some(old);
    }
    if let Err(err) = fs::rename(&fresh, &target) {
        let _ = fs::remove_file(&fresh);
        if let Some(old) = &aside {
            let _ = fs::rename(old, &target);
        }
        return Err(io_error(&target, &err));
    }
    let set_aside = clear_old(dir, &name);
    Ok(Placed {
        target,
        copied: true,
        set_aside,
    })
}

/// Removes every `<name>.old-*` in `dir`; returns the ones still in use. Leftover
/// `<name>.new-*` copies of an install that failed are removed too and never reported.
fn clear_old(dir: &Path, name: &str) -> Vec<PathBuf> {
    let prefix = format!("{name}.old-");
    let fresh = format!("{name}.new-");
    let mut left = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if file_name.starts_with(&prefix) {
            if fs::remove_file(&path).is_err() {
                left.push(path);
            }
        } else if file_name.starts_with(&fresh) {
            let _ = fs::remove_file(&path);
        }
    }
    left.sort();
    left
}

/// One place `repoint` looked at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Repointed {
    /// `merge driver` or `commit-msg hook`.
    pub what: &'static str,
    /// The git config key or the hook file.
    pub place: String,
    /// `changed`, `unchanged` or `skipped`.
    pub state: &'static str,
    /// The new command, or why it was skipped.
    pub detail: String,
}

impl Repo {
    /// Points the merge driver and stone's commit-msg hooks at `exe`: the hook runs `exe` by path
    /// when `vendored`, else `stone` from PATH. Only what stone set up before is changed: no driver
    /// is added, a hook changed by hand is skipped.
    pub fn repoint(&self, exe: &Path, vendored: bool) -> Result<Vec<Repointed>, EngineError> {
        let root = &self.store.layout.root;
        let mut rows = Vec::new();
        if crate::repos::inside_repo(root) {
            let git = carvestone_git::Git::new(root);
            if let Some(current) = git.get_config(DRIVER_KEY)? {
                let wanted = merge_driver_command(exe);
                let (state, detail) = if current == wanted {
                    ("unchanged", wanted)
                } else if current.ends_with(DRIVER_TAIL) {
                    git.set_config(DRIVER_KEY, &wanted)?;
                    ("changed", wanted)
                } else {
                    ("skipped", "not stone's merge driver".to_string())
                };
                rows.push(Repointed {
                    what: "merge driver",
                    place: DRIVER_KEY.to_string(),
                    state,
                    detail,
                });
            }
        }
        let hooks = match commit_msg::hook_files(self) {
            Ok(hooks) => hooks,
            Err(EngineError::Git(carvestone_git::GitError::Unavailable)) => Vec::new(),
            Err(err) => return Err(err),
        };
        let exe_shown = slashes(exe);
        let wanted = if vendored {
            hook_text(Some(&exe_shown))
        } else {
            hook_text(None)
        };
        for hook in hooks {
            let text = match fs::read(&hook.path) {
                Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                Err(err) => {
                    return Err(EngineError::Invalid(format!(
                        "cannot read {}: {err}",
                        hook.path.display()
                    )));
                }
            };
            let (state, detail) = if text == wanted {
                ("unchanged", String::new())
            } else if is_stock_hook(&text) {
                fs::write(&hook.path, &wanted).map_err(|err| io_error(&hook.path, &err))?;
                let runs = if vendored {
                    exe_shown.clone()
                } else {
                    "stone from PATH".to_string()
                };
                ("changed", format!("runs {runs}"))
            } else {
                ("skipped", "changed by hand; left as is".to_string())
            };
            rows.push(Repointed {
                what: "commit-msg hook",
                place: slashes(&hook.path),
                state,
                detail,
            });
        }
        Ok(rows)
    }

    /// Copies `exe` to `vendored_path` and keeps the copy out of git. Returns the copy and the
    /// `.gitignore` lines added; the caller re-points with `repoint(target, true)`.
    pub fn vendor(&self, exe: &Path) -> Result<(Placed, Vec<String>), EngineError> {
        let root = &self.store.layout.root;
        let name = exe_name();
        let target = vendored_path(root);
        let dir = target.parent().unwrap_or(root);
        let lines = if dir == root.as_path() {
            vec![format!("/{name}"), format!("/{name}.old-*"), format!("/{name}.new-*")]
        } else {
            vec!["/.stone/".to_string()]
        };
        let wanted: Vec<&str> = lines.iter().map(String::as_str).collect();
        // Ignored before the copy lands, so the copy never shows as a new file.
        let added = append_lines(&root.join(".gitignore"), &wanted)?;
        let placed = place_copy(exe, dir)?;
        Ok((placed, added))
    }
}

/// One stone binary `where_report` found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoneCopy {
    pub path: String,
    /// `None` when the copy did not answer `--version`.
    pub version: Option<String>,
}

/// Which stone binaries there are and which one runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Where {
    pub on_path: Option<StoneCopy>,
    pub vendored: Option<StoneCopy>,
    pub current: StoneCopy,
    /// `on PATH`, `vendored` or `other`.
    pub current_is: &'static str,
    pub invocation: String,
}

/// The stone on PATH, the copy in `root` and the running one (`exe`, at `version`). Writes nothing.
pub fn where_report(root: Option<&Path>, exe: &Path, version: &str, path_var: Option<&OsString>) -> Where {
    let on_path = path_var.and_then(|p| find_program("stone", p));
    let vendored = root.map(vendored_path).filter(|p| p.is_file());
    let current_is = if on_path.as_deref().is_some_and(|p| same_file(p, exe)) {
        "on PATH"
    } else if vendored.as_deref().is_some_and(|p| same_file(p, exe)) {
        "vendored"
    } else {
        "other"
    };
    Where {
        on_path: on_path.as_deref().map(|p| describe(p, exe, version)),
        vendored: vendored.as_deref().map(|p| describe(p, exe, version)),
        current: describe(exe, exe, version),
        current_is,
        invocation: invocation_form(root, exe, path_var),
    }
}

fn describe(path: &Path, exe: &Path, version: &str) -> StoneCopy {
    let version = if same_file(path, exe) {
        Some(version.to_string())
    } else {
        version_of(path)
    };
    StoneCopy {
        path: slashes(path),
        version,
    }
}

/// What `<path> --version` prints, without the leading `stone `.
fn version_of(path: &Path) -> Option<String> {
    let out = Command::new(path).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let text = text.trim();
    (out.status.success() && !text.is_empty()).then(|| text.trim_start_matches("stone ").to_string())
}
