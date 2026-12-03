//! The agent skill that ships with stone. The source is `skills/stone/` at the root of the repository,
//! which is also a Claude Code plugin. `stone init` writes it into the product for every harness.

use std::path::Path;

use anyhow::{Context, Result};

/// The folders the skill is written to: Claude Code reads the first; Codex, Pi, OpenCode, Gemini CLI and
/// Cursor read the second.
pub const DIRS: [&str; 2] = [".claude/skills/stone", ".agents/skills/stone"];

/// Each file of the skill: its path inside the skill folder and its text.
pub const FILES: &[(&str, &str)] = &[
    ("SKILL.md", include_str!("../../../skills/stone/SKILL.md")),
    (
        "references/tasks.md",
        include_str!("../../../skills/stone/references/tasks.md"),
    ),
    (
        "references/vault.md",
        include_str!("../../../skills/stone/references/vault.md"),
    ),
    (
        "references/memory.md",
        include_str!("../../../skills/stone/references/memory.md"),
    ),
    (
        "references/graph.md",
        include_str!("../../../skills/stone/references/graph.md"),
    ),
    (
        "references/docs-site.md",
        include_str!("../../../skills/stone/references/docs-site.md"),
    ),
    (
        "references/language-servers.md",
        include_str!("../../../skills/stone/references/language-servers.md"),
    ),
];

/// The start of the line that marks a file as written by stone. While it is there, init may replace the file.
const MARK: &str = "<!-- written by stone";

fn marker() -> String {
    format!(
        "{MARK} {}; stone init replaces this file while this line is here -->",
        env!("CARGO_PKG_VERSION")
    )
}

/// The text as written: the marker goes after the front matter, or first when there is none.
pub fn stamped(text: &str) -> String {
    let marker = marker();
    if let Some(rest) = text.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---\n")
    {
        let cut = 4 + end + 5;
        return format!("{}{marker}\n{}", &text[..cut], &text[cut..]);
    }
    format!("{marker}\n{text}")
}

/// Writes the skill into each folder of DIRS under root. A missing file is written; a file with the marker
/// is replaced when its text differs; a file without it was changed by hand and is left. One line per folder.
pub fn write(root: &str) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    for dir in DIRS {
        let (mut wrote, mut kept) = (0, Vec::new());
        for (name, text) in FILES {
            let path = format!("{root}/{dir}/{name}");
            let want = stamped(text);
            match std::fs::read_to_string(&path) {
                Ok(have) if have.replace("\r\n", "\n") == want => {}
                Ok(have) if !have.lines().any(|l| l.starts_with(MARK)) => kept.push(*name),
                _ => {
                    if let Some(parent) = Path::new(&path).parent() {
                        std::fs::create_dir_all(parent)
                            .with_context(|| format!("cannot create {}", parent.display()))?;
                    }
                    std::fs::write(&path, &want).with_context(|| format!("cannot write {path}"))?;
                    wrote += 1;
                }
            }
        }
        let mut line = if wrote == 0 {
            format!("{dir}/: agent skill: nothing to write")
        } else {
            format!("{dir}/: wrote {wrote} of {} files of the agent skill", FILES.len())
        };
        if !kept.is_empty() {
            line.push_str(&format!("; changed by hand, left as it is: {}", kept.join(", ")));
        }
        lines.push(line);
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn skills_match_the_binary() {
        let skill = FILES[0].1;
        let front = skill
            .strip_prefix("---\n")
            .and_then(|r| r.split("\n---\n").next())
            .expect("front matter");
        assert!(front.lines().any(|l| l == "name: stone"), "SKILL.md has no name: stone");
        assert!(
            front.lines().any(|l| l.starts_with("description: ") && l.len() > 60),
            "SKILL.md has no description"
        );
        let cli = crate::Cli::command();
        let pattern = regex::Regex::new(r"`stone ([a-z][a-z-]*)(?: ([a-z][a-z-]*))?").unwrap();
        for (name, text) in FILES {
            for cap in pattern.captures_iter(text) {
                let top = cli
                    .find_subcommand(&cap[1])
                    .unwrap_or_else(|| panic!("{name}: stone {} is no command", &cap[1]));
                if let Some(sub) = cap.get(2).filter(|_| top.has_subcommands()) {
                    assert!(
                        top.find_subcommand(sub.as_str()).is_some(),
                        "{name}: stone {} {} is no command",
                        &cap[1],
                        sub.as_str()
                    );
                }
            }
        }
    }

    #[test]
    fn write_keeps_hand_edits_and_replaces_old_versions() {
        let dir = std::env::temp_dir().join(format!("stone-skills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let root = crate::product::slashes(&dir);
        let first = write(&root).unwrap();
        assert!(
            first.iter().all(|l| l.contains(&format!("wrote {}", FILES.len()))),
            "{first:?}"
        );
        assert!(write(&root).unwrap().iter().all(|l| l.ends_with("nothing to write")));
        let hand = format!("{root}/{}/references/tasks.md", DIRS[0]);
        std::fs::write(&hand, "my own text\n").unwrap();
        let old = format!("{root}/{}/SKILL.md", DIRS[1]);
        std::fs::write(
            &old,
            format!("{MARK} 0.1.0; stone init replaces this file while this line is here -->\nold\n"),
        )
        .unwrap();
        let third = write(&root).unwrap();
        assert!(third[0].contains("left as it is: references/tasks.md"), "{third:?}");
        assert!(third[1].contains("wrote 1 of"), "{third:?}");
        assert_eq!(std::fs::read_to_string(&hand).unwrap(), "my own text\n");
        assert_eq!(std::fs::read_to_string(&old).unwrap(), stamped(FILES[0].1));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
