//! Advice for a Claude Code PreToolUse hook on Read and Grep: one note naming the stone command
//! that answers the same question from the index. It never blocks, and stone never edits the
//! harness settings for it (ADR-22).
//!
//! A Read of an indexed file gets `code outline <file>`; a Grep for a plain name the index knows
//! gets `code find`. Anything else, and any error, gets nothing: the hook fails open.

use crate::code::{self, CodeQuery};
use crate::repo::Repo;

/// The note for one PreToolUse call, or `None` when stone has nothing better to offer.
/// `input` is the hook JSON (`tool_name`, `tool_input`); `program` is how the agent calls stone.
pub fn advise(repo: &Repo, input: &serde_json::Value, program: &str) -> Option<String> {
    let tool = input.get("tool_name")?.as_str()?;
    let args = input.get("tool_input")?;
    match tool {
        "Read" => read_note(repo, args.get("file_path")?.as_str()?, program),
        "Grep" => grep_note(repo, args.get("pattern")?.as_str()?, program),
        _ => None,
    }
}

fn read_note(repo: &Repo, file_path: &str, program: &str) -> Option<String> {
    let rel = relative_to_root(repo, file_path)?;
    let query = CodeQuery {
        target: rel.clone(),
        ..CodeQuery::default()
    };
    let outline = code::outline(repo, &query).ok()?;
    // A path the index does not know can still resolve to a symbol by name; only the file counts.
    if outline.entries.is_empty() || outline.path != rel {
        return None;
    }
    Some(format!(
        "stone indexes {rel}: `{program} code outline {rel}` lists its symbols with line ranges; then Read only the range you need."
    ))
}

fn grep_note(repo: &Repo, pattern: &str, program: &str) -> Option<String> {
    let name = pattern.trim();
    if !is_plain_name(name) {
        return None;
    }
    let query = CodeQuery {
        target: name.to_string(),
        limit: 1,
        ..CodeQuery::default()
    };
    let found = code::find(repo, &query).ok()?;
    if found.hits.is_empty() {
        return None;
    }
    Some(format!(
        "`{program} code find {name}` answers this from the index."
    ))
}

/// ASCII letters, digits and `_`, with `::` or `.` between non-empty parts.
fn is_plain_name(text: &str) -> bool {
    !text.is_empty()
        && text.split("::").all(|part| {
            part.split('.')
                .all(|piece| !piece.is_empty() && piece.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        })
}

/// `file_path` with `/` separators, relative to the store root; an absolute path outside the
/// root gives `None`.
fn relative_to_root(repo: &Repo, file_path: &str) -> Option<String> {
    let path = file_path.trim().replace('\\', "/");
    if path.is_empty() {
        return None;
    }
    if !is_absolute(&path) {
        let rel = path.trim_start_matches("./").to_string();
        return (!rel.is_empty() && !rel.starts_with("../")).then_some(rel);
    }
    let root = repo.store.layout.root.to_string_lossy().replace('\\', "/");
    let root = root.strip_prefix("//?/").unwrap_or(&root).trim_end_matches('/');
    let path = path.strip_prefix("//?/").unwrap_or(&path);
    if path.len() <= root.len() + 1 || path.as_bytes()[root.len()] != b'/' {
        return None;
    }
    let (head, tail) = path.split_at(root.len());
    // Windows paths compare without case; elsewhere the case must match.
    let same = if cfg!(windows) {
        head.eq_ignore_ascii_case(root)
    } else {
        head == root
    };
    same.then(|| tail[1..].to_string())
}

/// `/x`, `C:/x` or `//server/x`, after `\\` became `/`.
fn is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with('/')
        || (bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/')
}
