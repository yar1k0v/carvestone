//! `#region` groups, found by a line scan so one reader serves C#, TypeScript and Dart. They come
//! last in a file's declarations, after every reference site has its scope, so no site ever lands
//! in a region; the outline reads them back to group the members that sit between the markers.

use crate::facts::{Decl, DeclKind};

/// How a language writes its region markers.
#[derive(Clone, Copy)]
pub(crate) enum Marker {
    /// `#region Title` and `#endregion`.
    Directive,
    /// `// #region Title` and `// #endregion`.
    Comment,
}

/// Which marker a line is: the title of a region start, or the end of one.
enum Line {
    Start(String),
    End,
}

fn read(line: &str, marker: Marker) -> Option<Line> {
    let mut rest = line.trim_start();
    if let Marker::Comment = marker {
        rest = rest.strip_prefix("//")?.trim_start();
    }
    let rest = rest.strip_prefix('#')?.trim_start();
    if let Some(title) = rest.strip_prefix("endregion") {
        return title
            .is_empty()
            .then_some(Line::End)
            .or_else(|| title.starts_with(char::is_whitespace).then_some(Line::End));
    }
    let title = rest.strip_prefix("region")?;
    if !title.is_empty() && !title.starts_with(char::is_whitespace) {
        return None;
    }
    Some(Line::Start(title.trim().to_string()))
}

/// Appends one [`DeclKind::Region`] per balanced marker pair, each under the innermost declaration
/// that holds the whole pair. A start with no end, and an end with no start, are ignored.
pub(crate) fn add_regions(decls: &mut Vec<Decl>, src: &str, marker: Marker) {
    let mut open: Vec<(String, u32)> = Vec::new();
    let mut found: Vec<(String, u32, u32)> = Vec::new();
    for (row, line) in src.lines().enumerate() {
        let number = row as u32 + 1;
        match read(line, marker) {
            Some(Line::Start(title)) => open.push((title, number)),
            Some(Line::End) => {
                if let Some((title, start)) = open.pop() {
                    found.push((title, start, number));
                }
            }
            None => {}
        }
    }
    found.sort_by_key(|(_, start, end)| (*start, std::cmp::Reverse(*end)));
    let held = decls.len();
    for (title, start, end) in found {
        let parent = decls[..held]
            .iter()
            .rposition(|d| d.line_start <= start && end <= d.line_end);
        let qname = match parent {
            Some(p) => format!("{}#region {title}", decls[p].qname),
            None => format!("#region {title}"),
        };
        decls.push(Decl {
            name: title.clone(),
            qname,
            kind: DeclKind::Region,
            parent,
            signature: title,
            doc: None,
            line_start: start,
            line_end: end,
            modifiers: Vec::new(),
            test: false,
        });
    }
}
