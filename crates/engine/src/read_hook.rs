//! Advice for a Claude Code PreToolUse hook on Read, Grep and Bash: one note naming the stone
//! command that answers the same question from the index. It never blocks, and stone never edits
//! the harness settings for it (ADR-22).
//!
//! A Read of an indexed file gets `code outline <file>`; a Grep for a plain name the index knows
//! gets `code find`, and so does a shell `grep`, `egrep`, `fgrep`, `rg` or `git grep` of one in a
//! Bash command (or a REPL call that carries shell commands). Anything else, and any error, gets nothing: the hook fails open.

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
        "Bash" => shell_note(repo, args.get("command")?.as_str()?, program),
        "REPL" => ["command", "code", "script"]
            .iter()
            .filter_map(|key| args.get(*key)?.as_str())
            .find_map(|text| {
                shell_note(repo, text, program).or_else(|| {
                    script_commands(text)
                        .iter()
                        .find_map(|cmd| shell_note(repo, cmd, program))
                })
            }),
        _ => None,
    }
}

/// The `grep_note` for the first shell search in `command`, if its pattern is a plain name.
fn shell_note(repo: &Repo, command: &str, program: &str) -> Option<String> {
    let pattern = shell_search_pattern(command)?;
    grep_note(repo, &pattern, program)
}

/// Options of `grep` and `rg` that take a separate value, so the value is not the pattern.
const VALUE_OPTIONS: &[&str] = &[
    "-A",
    "-B",
    "-C",
    "-m",
    "-g",
    "-t",
    "-T",
    "-d",
    "-D",
    "-j",
    "-M",
    "--glob",
    "--iglob",
    "--type",
    "--type-not",
    "--max-count",
    "--context",
    "--after-context",
    "--before-context",
    "--include",
    "--exclude",
    "--exclude-dir",
    "--max-depth",
    "--threads",
    "--max-columns",
    "--colors",
    "--color",
    "--sort",
    "--sortr",
    "--binary-file",
    "--binary-files",
    "--directories",
    "--devices",
    "--label",
    "--ignore-file",
    "--path-separator",
];

/// The pattern argument of the first `grep`, `egrep`, `fgrep`, `rg` or `git grep` in a shell command
/// line. `None` when there is no such search, or its pattern comes from a file (`-f`).
fn shell_search_pattern(command: &str) -> Option<String> {
    split_commands(command)
        .into_iter()
        .find_map(|words| search_pattern(&words))
}

fn search_pattern(words: &[String]) -> Option<String> {
    let mut at = 0;
    // Leading `VAR=value` assignments and `sudo`/`time`/`command` prefixes.
    while let Some(word) = words.get(at) {
        let assignment = word
            .split_once('=')
            .is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        if assignment || matches!(word.as_str(), "sudo" | "time" | "command" | "exec" | "nohup") {
            at += 1;
        } else {
            break;
        }
    }
    let program = words.get(at)?.rsplit('/').next()?;
    let program = program.strip_suffix(".exe").unwrap_or(program);
    at += 1;
    match program {
        "grep" | "egrep" | "fgrep" | "rg" => {}
        "git" => {
            // `git -C dir grep`: skip git's own options up to the subcommand.
            while let Some(word) = words.get(at) {
                if matches!(word.as_str(), "-C" | "-c" | "--git-dir" | "--work-tree") {
                    at += 2;
                } else if word.starts_with('-') {
                    at += 1;
                } else {
                    break;
                }
            }
            if words.get(at)? != "grep" {
                return None;
            }
            at += 1;
        }
        _ => return None,
    }
    let mut rest = words.get(at..)?.iter();
    while let Some(word) = rest.next() {
        if word == "--" || word == "-e" || word == "--regexp" {
            return rest.next().cloned();
        }
        if let Some(value) = word.strip_prefix("--regexp=") {
            return Some(value.to_string());
        }
        if word == "-f" || word == "--file" || word.starts_with("--file=") {
            return None;
        }
        if VALUE_OPTIONS.contains(&word.as_str()) {
            rest.next();
        } else if !word.starts_with('-') || word == "-" {
            return Some(word.clone());
        }
    }
    None
}

/// A shell command line as one word list per simple command: split at `|`, `&`, `;`, brackets and
/// newlines outside quotes, with the quotes and backslashes removed from the words.
fn split_commands(command: &str) -> Vec<Vec<String>> {
    let mut commands = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                for q in chars.by_ref() {
                    if q == '\'' {
                        break;
                    }
                    word.push(q);
                }
            }
            '"' => {
                in_word = true;
                while let Some(q) = chars.next() {
                    match q {
                        '"' => break,
                        '\\' => match chars.peek() {
                            Some(&next) if matches!(next, '"' | '\\' | '$' | '`') => {
                                word.push(next);
                                chars.next();
                            }
                            _ => word.push('\\'),
                        },
                        _ => word.push(q),
                    }
                }
            }
            '\\' => {
                in_word = true;
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            }
            c if c.is_whitespace() || matches!(c, '|' | '&' | ';' | '(' | ')') => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
                if (c == '\n' || !c.is_whitespace()) && !words.is_empty() {
                    commands.push(std::mem::take(&mut words));
                }
            }
            _ => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        words.push(word);
    }
    if !words.is_empty() {
        commands.push(words);
    }
    commands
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
    Some(format!("`{program} code find {name}` answers this from the index."))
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

/// The shell commands inside a REPL script: the text of each `$\`...\`` template literal, with
/// every `${...}` value replaced by a word that no index knows, so only literal patterns match.
fn script_commands(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = code;
    while let Some(start) = rest.find("$`") {
        let body = &rest[start + 2..];
        let mut text = String::new();
        let mut chars = body.char_indices().peekable();
        let mut end = body.len();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => {
                    if let Some((_, next)) = chars.next() {
                        text.push(next);
                    }
                }
                '`' => {
                    end = i + 1;
                    break;
                }
                '$' if matches!(chars.peek(), Some((_, '{'))) => {
                    let mut depth = 0;
                    for (_, inner) in chars.by_ref() {
                        match inner {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    text.push_str("\u{1}value");
                }
                _ => text.push(c),
            }
        }
        out.push(text);
        rest = &body[end.min(body.len())..];
    }
    out
}
