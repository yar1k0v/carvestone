//! SQL extraction: the DDL of a `.sql` file, read with `sqlparser` and its generic dialect.
//! Stone never connects to a database (ADR-22).
//!
//! Conventions the resolver reads back:
//! - the file is declaration 0 (`qname` = repo path);
//! - `CREATE TABLE` and `CREATE VIEW` are [`DeclKind::Type`], `CREATE FUNCTION` and
//!   `CREATE PROCEDURE` are [`DeclKind::Function`], all children of the file. `name` is the last
//!   part of the object name, `qname` the object name as written with its parts joined by `.` and
//!   quotes removed (`public.orders`);
//! - a foreign key (column `REFERENCES` or table `FOREIGN KEY ... REFERENCES`) is a `References`
//!   site on the referenced object name, scoped to the table, at the table's first line; each
//!   relation a view's query reads is the same, scoped to the view; `ALTER TABLE ... ADD ...
//!   FOREIGN KEY` is the same, scoped to the file.
//!
//! A file the parser rejects as a whole is split on `;` outside quotes and comments and each piece
//! is parsed alone: one bad statement does not hide the rest, and each piece that still fails adds
//! one `Warning` at its first line.

use std::ops::ControlFlow;

use sqlparser::ast::{
    AlterTableOperation, ColumnOption, ObjectName, ObjectNamePart, Spanned, Statement, TableConstraint, visit_relations,
};
use sqlparser::dialect::GenericDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Span;

use crate::facts::{Decl, DeclKind, FileFacts, Lang, RefKind, RefSite, Warning};

/// A run of the source between two top-level semicolons, as byte offsets.
struct Piece {
    start: usize,
    end: usize,
}

/// What a statement needs to find its lines in the file.
struct Context<'a> {
    src: &'a str,
    lines: Vec<&'a str>,
    pieces: Vec<Piece>,
}

pub(crate) fn extract_sql(path: &str, src: &str) -> FileFacts {
    let mut facts = FileFacts::new(Lang::Sql, path);
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let cx = Context {
        src,
        lines: src.lines().collect(),
        pieces: split_statements(src),
    };
    let total = cx.lines.len().max(1) as u32;
    facts.decls.push(Decl {
        name: file_stem(path),
        qname: path.to_string(),
        kind: DeclKind::File,
        parent: None,
        signature: String::new(),
        doc: None,
        line_start: 1,
        line_end: total,
        modifiers: Vec::new(),
        test: false,
    });
    let dialect = GenericDialect {};
    match Parser::parse_sql(&dialect, src) {
        Ok(statements) => {
            for statement in &statements {
                add_statement(&mut facts, statement, 0, (1, total), &cx);
            }
        }
        Err(_) => {
            for piece in &cx.pieces {
                let text = &src[piece.start..piece.end];
                let offset = line_at(src, piece.start) - 1;
                let span = piece_lines(src, piece);
                match Parser::parse_sql(&dialect, text) {
                    Ok(statements) => {
                        for statement in &statements {
                            add_statement(&mut facts, statement, offset, span, &cx);
                        }
                    }
                    Err(error) => facts.warnings.push(Warning {
                        message: format!("SQL syntax error: {error}"),
                        line: span.0,
                    }),
                }
            }
        }
    }
    facts
}

/// Adds the declaration and sites of one statement. `offset` is the count of lines before the
/// parsed text; `fallback` the lines to use when the parser gives a statement no span.
fn add_statement(facts: &mut FileFacts, statement: &Statement, offset: u32, fallback: (u32, u32), cx: &Context) {
    let (name, kind) = match statement {
        Statement::CreateTable(table) => (&table.name, DeclKind::Type),
        Statement::CreateView(view) => (&view.name, DeclKind::Type),
        Statement::CreateFunction(function) => (&function.name, DeclKind::Function),
        Statement::CreateProcedure { name, .. } => (name, DeclKind::Function),
        Statement::AlterTable(alter) => {
            let line = lines_of(statement.span(), offset, fallback, &alter.name, cx).0;
            for operation in &alter.operations {
                if let AlterTableOperation::AddConstraint {
                    constraint: TableConstraint::ForeignKey(key),
                    ..
                } = operation
                {
                    push_ref(facts, &key.foreign_table, 0, line);
                }
            }
            return;
        }
        _ => return,
    };
    let (line_start, line_end) = lines_of(statement.span(), offset, fallback, name, cx);
    let signature = cx
        .lines
        .get(line_start as usize - 1)
        .map(|line| line.trim().to_string())
        .unwrap_or_default();
    let qname = join_name(name);
    facts.decls.push(Decl {
        name: qname.rsplit('.').next().unwrap_or(&qname).to_string(),
        qname: qname.clone(),
        kind,
        parent: Some(0),
        signature,
        doc: None,
        line_start,
        line_end,
        modifiers: Vec::new(),
        test: false,
    });
    let scope = facts.decls.len() - 1;
    match statement {
        Statement::CreateTable(table) => {
            for column in &table.columns {
                for option in &column.options {
                    if let ColumnOption::ForeignKey(key) = &option.option {
                        push_ref(facts, &key.foreign_table, scope, line_start);
                    }
                }
            }
            for constraint in &table.constraints {
                if let TableConstraint::ForeignKey(key) = constraint {
                    push_ref(facts, &key.foreign_table, scope, line_start);
                }
            }
        }
        Statement::CreateView(view) => {
            let mut read = Vec::new();
            let _ = visit_relations(&view.query, |relation| {
                read.push(relation.clone());
                ControlFlow::<()>::Continue(())
            });
            for relation in &read {
                push_ref(facts, relation, scope, line_start);
            }
        }
        _ => {}
    }
}

fn push_ref(facts: &mut FileFacts, name: &ObjectName, scope: usize, line: u32) {
    facts.refs.push(RefSite {
        name: join_name(name),
        qualifier: None,
        kind: RefKind::References,
        line,
        scope: Some(scope),
    });
}

/// The statement's lines in the file. A statement the parser gives no span (functions,
/// procedures) takes the lines of the piece its name sits in, else `fallback`. A spanned
/// statement ends no earlier than its piece: the span of `CREATE TABLE` stops at its last
/// column, before the closing `)`.
fn lines_of(span: Span, offset: u32, fallback: (u32, u32), name: &ObjectName, cx: &Context) -> (u32, u32) {
    if span.start.line > 0 {
        let start = span.start.line as u32 + offset;
        let piece_end = cx
            .pieces
            .iter()
            .map(|piece| piece_lines(cx.src, piece))
            .find(|(first, last)| (*first..=*last).contains(&start))
            .map_or(0, |(_, last)| last);
        let end = (span.end.line as u32 + offset).max(piece_end).max(start);
        return (start, end);
    }
    let at = name.span().start.line as u32;
    if at > 0 {
        let at = at + offset;
        for piece in &cx.pieces {
            let (start, end) = piece_lines(cx.src, piece);
            if (start..=end).contains(&at) {
                return (start, end);
            }
        }
    }
    fallback
}

/// The object name as written, parts joined with `.`, quotes removed.
fn join_name(name: &ObjectName) -> String {
    name.0
        .iter()
        .map(|part| match part {
            ObjectNamePart::Identifier(ident) => ident.value.clone(),
            ObjectNamePart::Function(function) => function.to_string(),
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// The 1-based line of byte offset `at`.
fn line_at(src: &str, at: usize) -> u32 {
    src.as_bytes()[..at].iter().filter(|&&byte| byte == b'\n').count() as u32 + 1
}

/// The first and last line of a piece that hold anything but white space.
fn piece_lines(src: &str, piece: &Piece) -> (u32, u32) {
    let text = &src[piece.start..piece.end];
    let lead = text.len() - text.trim_start().len();
    let trail = text.trim_end().len();
    let start = line_at(src, piece.start + lead);
    let end = line_at(src, piece.start + trail.max(lead));
    (start, end.max(start))
}

/// The source split on `;` outside quotes (`'`, `"`, backtick; a doubled quote escapes) and
/// comments (`--`, `/* */`). Pieces holding only white space are dropped; the `;` is left out.
fn split_statements(src: &str) -> Vec<Piece> {
    let bytes = src.as_bytes();
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            quote @ (b'\'' | b'"' | b'`') => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == quote {
                        if bytes.get(i + 1) == Some(&quote) {
                            i += 2;
                            continue;
                        }
                        break;
                    }
                    i += 1;
                }
            }
            b'-' if bytes.get(i + 1) == Some(&b'-') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i < bytes.len() && !(bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/')) {
                    i += 1;
                }
                i += 1;
            }
            b';' => {
                pieces.push(Piece { start, end: i });
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    pieces.push(Piece {
        start,
        end: bytes.len(),
    });
    pieces.retain(|piece| !src[piece.start..piece.end].trim().is_empty());
    pieces
}

fn file_stem(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_string()
}

#[cfg(test)]
mod tests {
    use super::extract_sql;

    #[test]
    fn a_bad_statement_hides_neither_table_and_gives_one_warning() {
        let good = "CREATE TABLE customers (\n  id INT\n);\nCREATE TABLE orders (\n  id INT\n);\n";
        let bad = "CREATE TABLE customers (\n  id INT\n);\nCREATE TABLE ((;\nCREATE TABLE orders (\n  id INT\n);\n";
        // (case, source, qnames after the file decl, warning lines)
        let rows: [(&str, &str, &[&str], &[u32]); 2] = [
            ("clean", good, &["customers", "orders"], &[]),
            ("bad statement between", bad, &["customers", "orders"], &[4]),
        ];
        for (case, src, qnames, warnings) in rows {
            let facts = extract_sql("db/schema.sql", src);
            let found: Vec<&str> = facts.decls[1..].iter().map(|decl| decl.qname.as_str()).collect();
            assert_eq!(found, qnames, "{case}");
            let lines: Vec<u32> = facts.warnings.iter().map(|warning| warning.line).collect();
            assert_eq!(lines, warnings, "{case}");
        }
    }
}
