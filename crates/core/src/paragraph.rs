//! Paragraphs of an item body and the anchor comments that give one a stable address.
//!
//! A paragraph is a run of non-blank lines outside fenced blocks that holds no heading; each
//! top-level list item starts a paragraph of its own. An anchor is `<!-- ^id target... -->` on a
//! line of the paragraph: the id, then the targets the paragraph links to. The comment travels
//! with the text, so edits around the paragraph keep its address. Line numbers are file lines.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::section::{code_span_ranges, fence_lines, plain_text, sections};

/// Words of a paragraph's first line used as its title.
const TITLE_WORDS: usize = 8;

/// One `<!-- ^id ... -->` comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParaAnchor {
    /// With the caret: `^k3f9`.
    pub anchor: String,
    pub line: usize,
    /// The link targets as written: item labels (with `#anchor`) or `code:...`.
    pub targets: Vec<String>,
    /// Byte range of the comment inside its line.
    pub span: (usize, usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    pub start_line: usize,
    pub end_line: usize,
    /// The anchor of the heading the paragraph sits under; empty before the first heading.
    pub unit: String,
    /// The first words of the paragraph as reading text.
    pub title: String,
    /// The paragraph's first anchor comment, if it has one.
    pub anchor: Option<ParaAnchor>,
}

/// Every anchor comment of `body` in file order; fenced blocks and code spans are skipped.
pub fn para_anchors(body: &str, first_line: usize) -> Vec<ParaAnchor> {
    let fences = fence_lines(body);
    let mut out = Vec::new();
    for (i, line) in body.lines().enumerate() {
        if fences.get(i).copied().unwrap_or(false) {
            continue;
        }
        let spans = code_span_ranges(line);
        let mut at = 0;
        while let Some(found) = line[at..].find("<!--") {
            let start = at + found;
            let Some(len) = line[start + 4..].find("-->") else {
                break;
            };
            let end = start + 4 + len + 3;
            at = end;
            if spans.iter().any(|(a, b)| *a <= start && start < *b) {
                continue;
            }
            if let Some((anchor, targets)) = parse_comment(&line[start + 4..end - 3]) {
                out.push(ParaAnchor {
                    anchor,
                    line: first_line + i,
                    targets,
                    span: (start, end),
                });
            }
        }
    }
    out
}

/// The line without its anchor comments (`<!-- ^id ... -->`); a changed line loses the trailing
/// space the comment left. Any other comment, and a comment in a code span, stays.
pub fn strip_anchors(line: &str) -> String {
    let anchors = para_anchors(line, 1);
    if anchors.is_empty() {
        return line.to_string();
    }
    let mut text = line.to_string();
    for a in anchors.iter().rev() {
        text.replace_range(a.span.0..a.span.1, "");
    }
    text.trim_end().to_string()
}

/// `^id target...` inside a comment; `None` for any other comment.
fn parse_comment(inner: &str) -> Option<(String, Vec<String>)> {
    let mut words = inner.split_whitespace();
    let head = words.next()?;
    let id = head.strip_prefix('^')?;
    let valid = (1..=12).contains(&id.len()) && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    valid.then(|| (head.to_string(), words.map(str::to_string).collect()))
}

/// True for a top-level list item: `- `, `* `, `+ `, `1. ` or `1) ` indented less than two spaces.
fn starts_item(line: &str) -> bool {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent >= 2 {
        return false;
    }
    let rest = &line[indent..];
    if ["- ", "* ", "+ "].iter().any(|m| rest.starts_with(m)) || matches!(rest, "-" | "*" | "+") {
        return true;
    }
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && (rest[digits..].starts_with(". ") || rest[digits..].starts_with(") "))
}

/// The paragraphs of `body` in file order.
pub fn paragraphs(body: &str, first_line: usize) -> Vec<Paragraph> {
    let fences = fence_lines(body);
    let heads: Vec<(usize, String)> = sections(body, 0)
        .into_iter()
        .map(|s| (s.start_line, s.anchor))
        .collect();
    let anchors = para_anchors(body, first_line);
    let lines: Vec<&str> = body.lines().collect();
    let mut out = Vec::new();
    let mut unit = String::new();
    let mut open: Option<usize> = None;
    let close = |open: &mut Option<usize>, end: usize, unit: &str, out: &mut Vec<Paragraph>| {
        if let Some(start) = open.take() {
            let anchor = anchors
                .iter()
                .find(|a| (first_line + start..=first_line + end).contains(&a.line))
                .cloned();
            out.push(Paragraph {
                start_line: first_line + start,
                end_line: first_line + end,
                unit: unit.to_string(),
                title: title_of(lines[start]),
                anchor,
            });
        }
    };
    for (i, line) in lines.iter().enumerate() {
        if let Some((_, anchor)) = heads.iter().find(|(at, _)| *at == i) {
            close(&mut open, i.saturating_sub(1), &unit, &mut out);
            unit = anchor.clone();
            continue;
        }
        if fences.get(i).copied().unwrap_or(false) || line.trim().is_empty() {
            close(&mut open, i.saturating_sub(1), &unit, &mut out);
            continue;
        }
        if open.is_some() && starts_item(line) {
            close(&mut open, i - 1, &unit, &mut out);
        }
        open.get_or_insert(i);
    }
    close(&mut open, lines.len().saturating_sub(1), &unit, &mut out);
    out
}

fn title_of(line: &str) -> String {
    let mut text = line.to_string();
    for a in para_anchors(line, 1).iter().rev() {
        text.replace_range(a.span.0..a.span.1, "");
    }
    let text = plain_text(text.trim_start().trim_start_matches(['-', '*', '+', '>', '#']).trim());
    text.split_whitespace().take(TITLE_WORDS).collect::<Vec<_>>().join(" ")
}

/// A new anchor (`^` and four base-36 characters) for a paragraph, from `seed` and unlike every
/// id in `taken`.
pub fn new_anchor(seed: &str, taken: &[String]) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    for attempt in 0u32.. {
        let mut hasher = DefaultHasher::new();
        (seed, attempt).hash(&mut hasher);
        let mut n = hasher.finish();
        let mut id = String::from("^");
        for _ in 0..4 {
            id.push(DIGITS[(n % 36) as usize] as char);
            n /= 36;
        }
        if !taken.contains(&id) {
            return id;
        }
    }
    unreachable!("an endless range runs until a free id is found")
}

/// `<!-- ^id target... -->`.
pub fn anchor_comment(anchor: &str, targets: &[String]) -> String {
    let mut words = vec![anchor.to_string()];
    words.extend(targets.iter().cloned());
    format!("<!-- {} -->", words.join(" "))
}

/// `body` with `comment` in place of the paragraph's anchor comment, or added at the end of
/// its last line when it has none. Every other byte stays as it is.
pub fn set_anchor(body: &str, first_line: usize, para: &Paragraph, comment: &str) -> String {
    let (line, span) = match &para.anchor {
        Some(a) => (a.line, Some(a.span)),
        None => (para.end_line, None),
    };
    let target = line - first_line;
    let mut out = String::with_capacity(body.len() + comment.len() + 1);
    for (i, raw) in body.split_inclusive('\n').enumerate() {
        if i != target {
            out.push_str(raw);
            continue;
        }
        let text = raw.strip_suffix('\n').unwrap_or(raw);
        let text = text.strip_suffix('\r').unwrap_or(text);
        let ending = &raw[text.len()..];
        match span {
            Some((a, b)) => {
                out.push_str(&text[..a]);
                out.push_str(comment);
                out.push_str(&text[b..]);
            }
            None => {
                out.push_str(text.trim_end());
                out.push(' ');
                out.push_str(comment);
            }
        }
        out.push_str(ending);
    }
    out
}
