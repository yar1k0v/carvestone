//! `stone skills`: the stone skills (SKILL.md files) for agent harnesses, rendered from texts
//! compiled into the binary, written into the skill folders each harness reads.
//!
//! Two project folders cover every harness: Claude Code reads `.claude/skills`; Codex, Pi,
//! OpenCode, Gemini CLI, Cursor and Antigravity read `.agents/skills`. A file stone did not write is
//! never touched.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::repo::{EngineError, Repo};

/// The skills by folder name, sorted, with their text; `{stone}` stands for the invocation.
pub const SKILLS: [(&str, &str); 5] = [
    ("stone-code", include_str!("skills/stone-code.md")),
    ("stone-context", include_str!("skills/stone-context.md")),
    ("stone-architecture", include_str!("skills/stone-architecture.md")),
    ("stone-memory", include_str!("skills/stone-memory.md")),
    ("stone-task", include_str!("skills/stone-task.md")),
];

/// Each harness: name, project skill folder (relative to the root), user skill folder (relative to home).
pub const HARNESSES: &[(&str, &str, &str)] = &[
    ("claude", ".claude/skills", ".claude/skills"),
    ("codex", ".agents/skills", ".agents/skills"),
    ("pi", ".agents/skills", ".agents/skills"),
    ("opencode", ".agents/skills", ".agents/skills"),
    ("gemini", ".agents/skills", ".agents/skills"),
    ("cursor", ".agents/skills", ".agents/skills"),
    ("antigravity", ".agents/skills", ".gemini/config/skills"),
];

/// What `--harness` accepts: `all` and every harness name.
pub const HARNESS_NAMES: &[&str] = &[
    "all",
    "claude",
    "codex",
    "pi",
    "opencode",
    "gemini",
    "cursor",
    "antigravity",
];

/// The words that mark a file as stone's; a file without them is never written.
const MARKER_WORDS: &str = "Written by stone";

fn marker() -> String {
    format!(
        "<!-- {MARKER_WORDS} {}: run stone skills install to refresh; edits here are replaced. -->",
        env!("CARGO_PKG_VERSION")
    )
}

/// A skill text with `{stone}` replaced by `invocation` and the marker line after its front matter.
pub fn render(text: &str, invocation: &str) -> String {
    let text = text.replace("\r\n", "\n").replace("{stone}", invocation);
    // The end of the front matter: the `---` line after the opening one.
    let body_at = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n"))
        .map(|at| 4 + at + 5);
    let mut out = match body_at {
        Some(at) => format!("{}{}\n{}", &text[..at], marker(), &text[at..]),
        None => format!("{}\n{text}", marker()),
    };
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// One skill folder: how people read it, and where it is (relative to the root for a project
/// folder, absolute for a user folder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDir {
    pub shown: String,
    pub path: PathBuf,
}

/// The skill folders of the named harnesses (`all` is every one), each once, in table order.
pub fn dirs(harnesses: &[String], user: bool, home: Option<&Path>) -> Result<Vec<SkillDir>, EngineError> {
    if let Some(bad) = harnesses.iter().find(|h| !HARNESS_NAMES.contains(&h.as_str())) {
        return Err(EngineError::Invalid(format!(
            "unknown harness {bad}; use one of {}",
            HARNESS_NAMES.join(", ")
        )));
    }
    let home = match (user, home) {
        (true, None) => {
            return Err(EngineError::Invalid(
                "no home folder for --user: neither HOME nor USERPROFILE is set".to_string(),
            ));
        }
        (_, home) => home,
    };
    let all = harnesses.iter().any(|h| h == "all");
    let mut out: Vec<SkillDir> = Vec::new();
    for (name, project, user_dir) in HARNESSES {
        if !all && !harnesses.iter().any(|h| h == name) {
            continue;
        }
        let dir = match (user, home) {
            (true, Some(home)) => SkillDir {
                shown: format!("~/{user_dir}"),
                path: home.join(user_dir),
            },
            _ => SkillDir {
                shown: project.to_string(),
                path: PathBuf::from(project),
            },
        };
        if !out.contains(&dir) {
            out.push(dir);
        }
    }
    Ok(out)
}

/// One skill file and what happened to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillFile {
    /// Root-relative, or `~/...` in a user folder, with `/`.
    pub path: String,
    /// `written`, `unchanged` or `skipped` after an install; `current` or `stale` in a list.
    pub state: &'static str,
}

impl Repo {
    /// Writes every skill into the folders of `harnesses` (the user folders with `user`), each with
    /// `invocation` as the way to call stone. A file there without stone's marker is skipped; with
    /// `dry_run` nothing is written and `written` means it would be.
    pub fn install_skills(
        &self,
        harnesses: &[String],
        user: bool,
        home: Option<&Path>,
        invocation: &str,
        dry_run: bool,
    ) -> Result<Vec<SkillFile>, EngineError> {
        let root = &self.store.layout.root;
        let mut done = Vec::new();
        for dir in dirs(harnesses, user, home)? {
            for (name, text) in SKILLS {
                // An absolute user folder replaces the root in the join.
                let path = root.join(&dir.path).join(name).join("SKILL.md");
                let shown = format!("{}/{name}/SKILL.md", dir.shown);
                let wanted = render(text, invocation);
                let mut foreign = false;
                let changed = if dry_run {
                    match std::fs::read_to_string(&path) {
                        Ok(text) if !text.contains(MARKER_WORDS) => {
                            foreign = true;
                            false
                        }
                        Ok(text) => text != wanted,
                        Err(_) => true,
                    }
                } else {
                    // Checked under the lock, so a file written by hand meanwhile is still kept.
                    self.rewrite_root_file(&path, &shown, |text| {
                        if !text.is_empty() && !text.contains(MARKER_WORDS) {
                            foreign = true;
                            return Ok(text.to_string());
                        }
                        Ok(wanted.clone())
                    })?
                };
                let state = if foreign {
                    "skipped"
                } else if changed {
                    "written"
                } else {
                    "unchanged"
                };
                done.push(SkillFile { path: shown, state });
            }
        }
        Ok(done)
    }
}

/// Every stone skill file that exists under the project folders of `root` and, with a home, the
/// user folders: `current` when it is what `invocation` renders now, else `stale`.
pub fn list_skills(root: &Path, home: Option<&Path>, invocation: &str) -> Vec<SkillFile> {
    let all = vec!["all".to_string()];
    let mut places = dirs(&all, false, None).unwrap_or_default();
    if home.is_some() {
        places.extend(dirs(&all, true, home).unwrap_or_default());
    }
    let mut found = Vec::new();
    for dir in places {
        for (name, text) in SKILLS {
            let path = root.join(&dir.path).join(name).join("SKILL.md");
            let Ok(on_disk) = std::fs::read_to_string(&path) else {
                continue;
            };
            let state = if on_disk == render(text, invocation) {
                "current"
            } else {
                "stale"
            };
            found.push(SkillFile {
                path: format!("{}/{name}/SKILL.md", dir.shown),
                state,
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::names_unknown_command;

    #[test]
    fn every_skill_is_a_valid_skill_that_names_only_real_commands() {
        for (name, text) in SKILLS {
            let out = render(text, "stone");
            let front = out
                .strip_prefix("---\n")
                .and_then(|rest| rest.split("\n---\n").next())
                .unwrap_or_else(|| panic!("{name} has no front matter"));
            let field = |key: &str| {
                front
                    .lines()
                    .find_map(|l| l.strip_prefix(key))
                    .map(str::trim)
                    .unwrap_or_default()
                    .to_string()
            };
            assert_eq!(field("name:"), name);
            assert!(
                !name.is_empty()
                    && name.len() <= 64
                    && name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{name}"
            );
            let description = field("description:");
            assert!(!description.is_empty() && description.len() <= 1024, "{name}");
            assert!(out.contains(MARKER_WORDS), "{name}");
            for line in out.lines() {
                for span in line.split('`').skip(1).step_by(2) {
                    assert!(
                        !names_unknown_command(span),
                        "{name} names a command stone lacks: {span}"
                    );
                }
            }
        }
    }
}
