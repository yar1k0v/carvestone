//! Config keys: the top-level keys of JSON and YAML files as members, so an agent finds and reads
//! one key instead of the whole file. The grammars are `tree-sitter-json` and `tree-sitter-yaml`.
//!
//! Conventions:
//! - the file is declaration 0 (`qname` = repo path);
//! - each pair of the root JSON object, and of the root block mapping of every YAML document
//!   (`---` separated), is a [`DeclKind::Member`] child of the file: `name` the key without
//!   quotes, `qname` `<path>#<key>`, `signature` the key's first line trimmed and cut at 120
//!   characters, lines from the pair;
//! - nested keys, arrays and scalars at the root add nothing; config files have no sites and no
//!   imports (ADR-22).
//!
//! A tree with syntax errors keeps the keys parsed outside error nodes and adds one `Warning` at
//! the first error's line.

use tree_sitter::{Language, Node, Parser};

use crate::facts::{Decl, DeclKind, FileFacts, Lang, Warning};

/// A signature longer than this many characters is cut.
const MAX_SIGNATURE: usize = 120;
/// How deep the search for the root mapping goes through wrapper and error nodes.
const MAX_DEPTH: usize = 16;

pub(crate) fn extract_json(path: &str, src: &str) -> FileFacts {
    extract(Lang::Json, path, src, &tree_sitter_json::LANGUAGE.into())
}

pub(crate) fn extract_yaml(path: &str, src: &str) -> FileFacts {
    extract(Lang::Yaml, path, src, &tree_sitter_yaml::LANGUAGE.into())
}

fn extract(lang: Lang, path: &str, src: &str, language: &Language) -> FileFacts {
    let mut facts = FileFacts::new(lang, path);
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let lines: Vec<&str> = src.lines().collect();
    facts.decls.push(Decl {
        name: file_stem(path),
        qname: path.to_string(),
        kind: DeclKind::File,
        parent: None,
        signature: String::new(),
        doc: None,
        line_start: 1,
        line_end: lines.len().max(1) as u32,
        modifiers: Vec::new(),
        test: false,
    });
    let mut parser = Parser::new();
    if parser.set_language(language).is_err() {
        facts.warnings.push(Warning {
            message: format!("{} grammar unavailable", lang.as_str()),
            line: 1,
        });
        return facts;
    }
    let Some(tree) = parser.parse(src, None) else {
        facts.warnings.push(Warning {
            message: format!("{} parser returned no tree", lang.as_str()),
            line: 1,
        });
        return facts;
    };
    let root = tree.root_node();
    let mut pairs = Vec::new();
    root_pairs(root, lang, 0, &mut pairs);
    for pair in pairs {
        let Some(key) = pair.child_by_field_name("key") else {
            continue;
        };
        let Ok(raw) = key.utf8_text(src.as_bytes()) else {
            continue;
        };
        let name = unquote(raw.lines().next().unwrap_or("").trim());
        if name.is_empty() {
            continue;
        }
        let line_start = pair.start_position().row as u32 + 1;
        let end = pair.end_position();
        let line_end = if end.column == 0 && end.row > pair.start_position().row {
            end.row as u32
        } else {
            end.row as u32 + 1
        };
        let signature: String = lines
            .get(line_start as usize - 1)
            .map(|line| line.trim().chars().take(MAX_SIGNATURE).collect())
            .unwrap_or_default();
        facts.decls.push(Decl {
            qname: format!("{path}#{name}"),
            name,
            kind: DeclKind::Member,
            parent: Some(0),
            signature,
            doc: None,
            line_start,
            line_end: line_end.max(line_start),
            modifiers: Vec::new(),
            test: false,
        });
    }
    if root.has_error()
        && let Some(line) = first_error(root, 0)
    {
        facts.warnings.push(Warning {
            message: "syntax error".to_string(),
            line,
        });
    }
    facts
}

/// The pairs of the root mapping: the JSON root object's `pair`s, or the `block_mapping_pair`s of
/// each YAML document's root block mapping. Wrappers (`document`, `stream`, `block_node`) and
/// error nodes are looked through; a pair is never entered, so nested keys stay out.
fn root_pairs<'t>(node: Node<'t>, lang: Lang, depth: usize, out: &mut Vec<Node<'t>>) {
    if depth > MAX_DEPTH {
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match (lang, child.kind()) {
            (Lang::Json, "pair") | (Lang::Yaml, "block_mapping_pair") => {
                if !child.is_error() && !child.is_missing() {
                    out.push(child);
                }
            }
            (Lang::Json, "document" | "object" | "ERROR")
            | (Lang::Yaml, "stream" | "document" | "block_node" | "block_mapping" | "ERROR") => {
                root_pairs(child, lang, depth + 1, out)
            }
            _ => {}
        }
    }
}

/// The 1-based line of the first error or missing node, in source order. An error node that
/// starts with well-formed pairs (kept as keys) points past them, at its first other child, so
/// the warning names the broken line and not the start of the mapping it swallowed.
fn first_error(node: Node, depth: usize) -> Option<u32> {
    if node.is_missing() {
        return Some(node.start_position().row as u32 + 1);
    }
    if node.is_error() {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        let past_pairs = children
            .into_iter()
            .find(|child| !matches!(child.kind(), "pair" | "block_mapping_pair") || child.has_error());
        let at = match past_pairs {
            Some(child) if child.has_error() && depth <= MAX_DEPTH * 8 => {
                first_error(child, depth + 1).unwrap_or(child.start_position().row as u32 + 1)
            }
            Some(child) => child.start_position().row as u32 + 1,
            None => node.start_position().row as u32 + 1,
        };
        return Some(at);
    }
    if depth > MAX_DEPTH * 8 || !node.has_error() {
        return None;
    }
    let mut cursor = node.walk();
    let children: Vec<Node> = node.children(&mut cursor).collect();
    children.into_iter().find_map(|child| first_error(child, depth + 1))
}

/// A key without its surrounding quotes.
fn unquote(key: &str) -> String {
    for quote in ['"', '\''] {
        if key.len() >= 2 && key.starts_with(quote) && key.ends_with(quote) {
            return key[1..key.len() - 1].to_string();
        }
    }
    key.to_string()
}

fn file_stem(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_string()
}

#[cfg(test)]
mod tests {
    use super::{extract_json, extract_yaml};
    use crate::facts::FileFacts;

    #[test]
    fn root_keys_of_json_and_every_yaml_document_with_their_lines() {
        // (case, facts, (key, first line, last line) after the file decl, warning lines)
        type Row<'a> = (&'a str, FileFacts, &'a [(&'a str, u32, u32)], &'a [u32]);
        let rows: [Row; 3] = [
            (
                "json with a nested object",
                extract_json(
                    "app.json",
                    "{\n  \"name\": \"x\",\n  \"database\": {\n    \"host\": \"y\"\n  }\n}\n",
                ),
                &[("name", 2, 2), ("database", 3, 5)],
                &[],
            ),
            (
                "yaml with two documents",
                extract_yaml("app.yaml", "a: 1\nb: 2\n---\nc: 3\n"),
                &[("a", 1, 1), ("b", 2, 2), ("c", 4, 4)],
                &[],
            ),
            (
                "yaml with a broken line",
                extract_yaml("app.yaml", "a: 1\nb: 2\nc: \"open\n"),
                &[("a", 1, 1), ("b", 2, 2)],
                &[3],
            ),
        ];
        for (case, facts, want, warnings) in rows {
            let found: Vec<(&str, u32, u32)> = facts.decls[1..]
                .iter()
                .map(|decl| (decl.name.as_str(), decl.line_start, decl.line_end))
                .collect();
            assert_eq!(found, want, "{case}");
            let lines: Vec<u32> = facts.warnings.iter().map(|warning| warning.line).collect();
            assert_eq!(lines, warnings, "{case}");
        }
    }
}
