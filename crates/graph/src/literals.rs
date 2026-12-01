//! Where the strings and comments of a source file are, as byte spans, so a text search can say
//! whether a match is code, a string or a comment. The tree-sitter grammar decides; no facts are
//! stored, a search parses only the files it matched in.

use tree_sitter::{Language, Node, Parser};

use crate::facts::Lang;

/// What a span holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiteralKind {
    Comment,
    String,
}

/// A string or comment: byte offsets `start..end` of the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiteralSpan {
    pub kind: LiteralKind,
    pub start: usize,
    pub end: usize,
}

/// Named node kinds that are string text. A matching node is taken whole and not entered; a kind
/// that holds code (a template string with `${}`, an interpolated string) is entered, and only the
/// text pieces inside it count.
const STRING_KINDS: &[&str] = &[
    "string_literal",
    "verbatim_string_literal",
    "raw_string_literal",
    "character_literal",
    "char_literal",
    "string",
    "string_content",
    "string_fragment",
    "string_literal_content",
    "string_literal_fragment",
    "interpolated_string_text",
    "interpolated_verbatim_string_text",
    "template_chars",
    "escape_sequence",
];

/// Kinds a grammar names `string` that are not text: a type keyword, never a literal.
const NOT_STRINGS: &[&str] = &["string_type", "predefined_type"];

/// The strings and comments of `src`, in source order and never overlapping. A language with no
/// grammar here (SQL, Terraform, config files) gives none.
pub fn literal_spans(lang: Lang, path: &str, src: &str) -> Vec<LiteralSpan> {
    let language: Language = match lang {
        Lang::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
        Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
        Lang::TypeScript if path.to_ascii_lowercase().ends_with(".tsx") => tree_sitter_typescript::LANGUAGE_TSX.into(),
        Lang::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Lang::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        Lang::Python => tree_sitter_python::LANGUAGE.into(),
        Lang::Dart => tree_sitter_dart::LANGUAGE.into(),
        Lang::Sql | Lang::Terraform | Lang::Json | Lang::Yaml => return Vec::new(),
    };
    let mut parser = Parser::new();
    if parser.set_language(&language).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(src, None) else {
        return Vec::new();
    };
    let mut spans = Vec::new();
    collect(tree.root_node(), &mut spans);
    spans
}

fn collect(node: Node, out: &mut Vec<LiteralSpan>) {
    let kind = node.kind();
    if node.is_named() {
        if kind.contains("comment") {
            out.push(LiteralSpan {
                kind: LiteralKind::Comment,
                start: node.start_byte(),
                end: node.end_byte(),
            });
            return;
        }
        // A parent string with text pieces inside it (`string` in TypeScript and Python) is entered
        // for its pieces; a string with none is the text itself.
        if STRING_KINDS.contains(&kind) && !NOT_STRINGS.contains(&kind) && !has_text_piece(node) {
            out.push(LiteralSpan {
                kind: LiteralKind::String,
                start: node.start_byte(),
                end: node.end_byte(),
            });
            return;
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, out);
    }
}

/// True when a string node has a child that is itself a text piece: the node is then a wrapper
/// (its quotes and `${}` stay code-like) and the pieces carry the text.
fn has_text_piece(node: Node) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| {
        child.is_named() && matches!(child.kind(), "string_content" | "string_fragment" | "template_chars")
    })
}
