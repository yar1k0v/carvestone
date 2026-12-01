//! Terraform extraction: the top-level blocks of a `.tf` file, read with `hcl-edit` (ADR-22).
//!
//! Conventions the resolver reads back:
//! - the file is declaration 0 (`qname` = repo path);
//! - `resource "T" "N"` is a [`DeclKind::Type`] named `T.N`, `data "T" "N"` one named
//!   `data.T.N`, `module "N"` a [`DeclKind::Module`] named `module.N`; all are children of the
//!   file and their `qname` is `<dir>#<name>` with `<dir>` the file's folder (`.` at the repo
//!   root), since a Terraform address is unique per module folder;
//! - a module's `source` attribute with a string value is an `Imports` site on the value as
//!   written, scoped to the module, at the attribute's line;
//! - other blocks (`variable`, `output`, `locals`, `provider`, `terraform`) and anything nested
//!   add nothing.
//!
//! A file the parser rejects keeps only its file declaration and one `Warning` at the error.

use hcl_edit::Span;
use hcl_edit::expr::Expression;
use hcl_edit::parser::parse_body;
use hcl_edit::structure::{Block, Structure};

use crate::facts::{Decl, DeclKind, FileFacts, Lang, RefKind, RefSite, Warning};

pub(crate) fn extract_terraform(path: &str, src: &str) -> FileFacts {
    let mut facts = FileFacts::new(Lang::Terraform, path);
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
    let body = match parse_body(src) {
        Ok(body) => body,
        Err(error) => {
            let offset = error.location().offset();
            let line = if offset <= src.len() { line_at(src, offset) } else { 1 };
            facts.warnings.push(Warning {
                message: format!("HCL syntax error: {}", error.message()),
                line,
            });
            return facts;
        }
    };
    let dir = folder_of(path);
    for structure in body.iter() {
        let Structure::Block(block) = structure else {
            continue;
        };
        let Some((name, kind)) = block_name(block) else {
            continue;
        };
        let Some(span) = block.span() else {
            continue;
        };
        let line_start = line_at(src, span.start);
        let line_end = line_at(src, span.end.saturating_sub(1).max(span.start)).max(line_start);
        let signature = lines
            .get(line_start as usize - 1)
            .map(|line| line.trim().to_string())
            .unwrap_or_default();
        facts.decls.push(Decl {
            name: name.clone(),
            qname: format!("{dir}#{name}"),
            kind,
            parent: Some(0),
            signature,
            doc: None,
            line_start,
            line_end,
            modifiers: Vec::new(),
            test: false,
        });
        if kind != DeclKind::Module {
            continue;
        }
        let scope = facts.decls.len() - 1;
        if let Some(source) = block.body.get_attribute("source")
            && let Expression::String(value) = &source.value
        {
            let line = source.span().map_or(line_start, |span| line_at(src, span.start));
            facts.refs.push(RefSite {
                name: value.as_str().to_string(),
                qualifier: None,
                kind: RefKind::Imports,
                line,
                scope: Some(scope),
            });
        }
    }
    facts
}

/// The declared name and kind of a top-level block, or `None` for a block that declares nothing
/// the graph keeps.
fn block_name(block: &Block) -> Option<(String, DeclKind)> {
    let labels: Vec<&str> = block.labels.iter().map(|label| label.as_str()).collect();
    match (block.ident.as_str(), labels.as_slice()) {
        ("resource", [kind, name]) => Some((format!("{kind}.{name}"), DeclKind::Type)),
        ("data", [kind, name]) => Some((format!("data.{kind}.{name}"), DeclKind::Type)),
        ("module", [name]) => Some((format!("module.{name}"), DeclKind::Module)),
        _ => None,
    }
}

/// The folder of a repo path, `.` at the root.
pub(crate) fn folder_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(at) if at > 0 => &path[..at],
        _ => ".",
    }
}

/// The 1-based line of byte offset `at`.
fn line_at(src: &str, at: usize) -> u32 {
    src.as_bytes()[..at.min(src.len())]
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count() as u32
        + 1
}

fn file_stem(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_string()
}

#[cfg(test)]
mod tests {
    use super::extract_terraform;

    #[test]
    fn blocks_become_names_with_lines_and_a_parse_error_keeps_only_the_file() {
        let good = "resource \"aws_vpc\" \"main\" {\n  cidr_block = \"10.0.0.0/16\"\n}\n\ndata \"aws_ami\" \"ubuntu\" {\n  most_recent = true\n}\n\nmodule \"net\" {\n  source = \"./net\"\n}\n";
        let unclosed = "resource \"aws_vpc\" \"main\" {\n  cidr_block = \"10.0.0.0/16\"\n";
        // (case, source, (name, first line, last line) after the file decl, warning count)
        type Row<'a> = (&'a str, &'a str, &'a [(&'a str, u32, u32)], usize);
        let rows: [Row; 2] = [
            (
                "resource, data and module",
                good,
                &[
                    ("aws_vpc.main", 1, 3),
                    ("data.aws_ami.ubuntu", 5, 7),
                    ("module.net", 9, 11),
                ],
                0,
            ),
            ("unclosed brace", unclosed, &[], 1),
        ];
        for (case, src, want, warnings) in rows {
            let facts = extract_terraform("infra/main.tf", src);
            let found: Vec<(&str, u32, u32)> = facts.decls[1..]
                .iter()
                .map(|decl| (decl.name.as_str(), decl.line_start, decl.line_end))
                .collect();
            assert_eq!(found, want, "{case}");
            assert_eq!(
                facts.warnings.len(),
                warnings,
                "{case}: {:?}",
                facts.warnings.iter().map(|w| w.line).collect::<Vec<_>>()
            );
        }
    }
}
