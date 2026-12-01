//! C# extraction: namespaces, types and the declarations inside them, plus
//! the reference sites (`calls`, `inherits`, `implements`) and using
//! directives a resolver needs. tree-sitter recovers from broken input, so a
//! parse error costs the broken declaration, not the file.

use tree_sitter::{Node, Parser};

use crate::facts::{Decl, DeclKind, FileFacts, ImportDecl, Lang, RefKind, RefSite, Warning};

/// Deeper trees are truncated: a declaration is never worth a stack overflow.
const MAX_DEPTH: usize = 128;

const TYPE_KINDS: &[&str] = &[
    "class_declaration",
    "struct_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "record_struct_declaration",
    "delegate_declaration",
];

const METHOD_KINDS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "destructor_declaration",
    "operator_declaration",
    "conversion_operator_declaration",
    "property_declaration",
    "indexer_declaration",
    "event_declaration",
];

const MEMBER_KINDS: &[&str] = &[
    "field_declaration",
    "event_field_declaration",
    "enum_member_declaration",
];

/// Children that start the body; a signature stops where the first of them does.
const BODY_KINDS: &[&str] = &[
    "block",
    "declaration_list",
    "arrow_expression_clause",
    "accessor_list",
    "enum_member_declaration_list",
    "constructor_initializer",
];

pub(crate) fn extract_csharp(path: &str, src: &str) -> FileFacts {
    let mut facts = FileFacts::new(Lang::CSharp, path);
    let mut parser = Parser::new();
    if parser.set_language(&tree_sitter_c_sharp::LANGUAGE.into()).is_err() {
        facts.warnings.push(Warning {
            message: "C# grammar unavailable".to_string(),
            line: 1,
        });
        return facts;
    }
    let Some(tree) = parser.parse(src, None) else {
        facts.warnings.push(Warning {
            message: "C# parser returned no tree".to_string(),
            line: 1,
        });
        return facts;
    };
    let root = tree.root_node();

    facts.decls.push(Decl {
        name: file_stem(path),
        qname: path.to_string(),
        kind: DeclKind::File,
        parent: None,
        signature: String::new(),
        doc: None,
        line_start: 1,
        line_end: src.lines().count().max(1) as u32,
        modifiers: Vec::new(),
        test: false,
    });
    walk_decls(root, src, &[], Some(0), 0, &mut facts.decls);

    let mut refs = Vec::new();
    let mut imports = Vec::new();
    let mut warnings = Vec::new();
    walk_sites(root, src, &facts.decls, &mut refs, &mut imports, &mut warnings, 0);
    facts.refs = refs;
    facts.imports = imports;
    crate::regions::add_regions(&mut facts.decls, src, crate::regions::Marker::Directive);
    warnings.sort_by_key(|warning| warning.line);
    warnings.dedup_by_key(|warning| warning.line);
    facts.warnings.extend(warnings);
    facts
}

// ---------------------------------------------------------------- declarations

fn walk_decls(parent: Node, src: &str, ns: &[String], parent_decl: Option<usize>, depth: usize, decls: &mut Vec<Decl>) {
    if depth > MAX_DEPTH {
        return;
    }
    let mut current_ns = ns.to_vec();
    let mut current_parent = parent_decl;
    let mut cursor = parent.walk();
    for child in parent.named_children(&mut cursor) {
        let kind = child.kind();
        if kind == "comment" {
            continue;
        }
        if kind == "namespace_declaration" {
            let name = decl_name(child, src);
            let qname = qualify(&current_ns, &name);
            let index = push(decls, child, src, &name, qname, DeclKind::Module, current_parent);
            let mut inner = current_ns.clone();
            inner.extend(name.split('.').map(str::to_string));
            walk_decls(child, src, &inner, Some(index), depth + 1, decls);
        } else if kind == "file_scoped_namespace_declaration" {
            let name = decl_name(child, src);
            let qname = qualify(&current_ns, &name);
            let index = push(decls, child, src, &name, qname, DeclKind::Module, current_parent);
            current_ns.extend(name.split('.').map(str::to_string));
            current_parent = Some(index);
        } else if TYPE_KINDS.contains(&kind) {
            let name = decl_name(child, src);
            let qname = qualify_in(decls, current_parent, &name);
            let index = push(decls, child, src, &name, qname, DeclKind::Type, current_parent);
            walk_decls(child, src, &current_ns, Some(index), depth + 1, decls);
        } else if METHOD_KINDS.contains(&kind) {
            let name = method_name(child, src);
            let qname = qualify_in(decls, current_parent, &name);
            push(decls, child, src, &name, qname, DeclKind::Method, current_parent);
        } else if MEMBER_KINDS.contains(&kind) {
            push_members(child, src, current_parent, decls);
        } else {
            walk_decls(child, src, &current_ns, current_parent, depth + 1, decls);
        }
    }
}

fn push(
    decls: &mut Vec<Decl>,
    node: Node,
    src: &str,
    name: &str,
    qname: String,
    kind: DeclKind,
    parent: Option<usize>,
) -> usize {
    let modifiers = if kind == DeclKind::Module {
        Vec::new()
    } else {
        modifiers_of(node, src)
    };
    decls.push(Decl {
        name: name.to_string(),
        qname,
        kind,
        parent,
        signature: header_text(node, src),
        doc: doc_above(node, src),
        line_start: line_of(node.start_position().row),
        line_end: line_of(node.end_position().row),
        modifiers,
        test: kind == DeclKind::Method && is_test(node, src),
    });
    decls.len() - 1
}

/// A field or event declares one member per variable; an enum member one.
fn push_members(node: Node, src: &str, parent: Option<usize>, decls: &mut Vec<Decl>) {
    if node.kind() == "enum_member_declaration" {
        let name = decl_name(node, src);
        let qname = qualify_in(decls, parent, &name);
        decls.push(Decl {
            name,
            qname,
            kind: DeclKind::Member,
            parent,
            signature: header_text(node, src),
            doc: doc_above(node, src),
            line_start: line_of(node.start_position().row),
            line_end: line_of(node.end_position().row),
            modifiers: Vec::new(),
            test: false,
        });
        return;
    }
    let mut outer = node.walk();
    let Some(declaration) = node
        .named_children(&mut outer)
        .find(|child| child.kind() == "variable_declaration")
    else {
        return;
    };
    let modifiers = modifiers_of(node, src);
    let type_text = declaration
        .child_by_field_name("type")
        .map(|node| collapse(text(node, src)))
        .unwrap_or_default();
    let mut cursor = declaration.walk();
    for variable in declaration.named_children(&mut cursor) {
        if variable.kind() != "variable_declarator" {
            continue;
        }
        let name = variable
            .child_by_field_name("name")
            .map(|node| text(node, src).trim().to_string());
        let Some(name) = name.filter(|name| !name.is_empty()) else {
            continue;
        };
        let qname = qualify_in(decls, parent, &name);
        let signature = if type_text.is_empty() {
            name.clone()
        } else {
            format!("{type_text} {name}")
        };
        decls.push(Decl {
            name,
            qname,
            kind: DeclKind::Member,
            parent,
            signature,
            doc: doc_above(node, src),
            line_start: line_of(node.start_position().row),
            line_end: line_of(node.end_position().row),
            modifiers: modifiers.clone(),
            test: false,
        });
    }
}

/// The modifiers the outline shows, in a fixed order: the access level (as written, or the C#
/// default when none is written: private inside a class, struct or record, internal for a type
/// of a namespace), then `static`, `const`, `abstract`, `override`. Public is never listed.
fn modifiers_of(node: Node, src: &str) -> Vec<String> {
    let mut written: Vec<&str> = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "modifier" {
            written.push(text(child, src).trim());
        }
    }
    let has = |word: &str| written.contains(&word);
    let mut out: Vec<String> = Vec::new();
    let mut access = ["private", "protected", "internal"]
        .into_iter()
        .filter(|w| has(w))
        .peekable();
    if access.peek().is_none()
        && !has("public")
        && let Some(default) = default_access(node)
    {
        out.push(default.to_string());
    }
    out.extend(access.map(str::to_string));
    out.extend(
        ["static", "const", "abstract", "override"]
            .into_iter()
            .filter(|w| has(w))
            .map(str::to_string),
    );
    out
}

/// The access C# gives a declaration that writes none, when it is not public.
fn default_access(node: Node) -> Option<&'static str> {
    // `void IFoo.Bar()` is reached through the interface.
    let mut cursor = node.walk();
    if node
        .named_children(&mut cursor)
        .any(|child| child.kind() == "explicit_interface_specifier")
    {
        return None;
    }
    let mut holder = node.parent()?;
    if holder.kind() == "declaration_list" {
        holder = holder.parent()?;
    }
    match holder.kind() {
        "class_declaration" | "struct_declaration" | "record_declaration" | "record_struct_declaration" => {
            Some("private")
        }
        "compilation_unit" | "namespace_declaration" | "file_scoped_namespace_declaration"
            if TYPE_KINDS.contains(&node.kind()) =>
        {
            Some("internal")
        }
        _ => None,
    }
}

/// A method carrying `[Fact]`, `[Theory]`, `[Test]` or `[TestMethod]`.
fn is_test(node: Node, src: &str) -> bool {
    let mut cursor = node.walk();
    for list in node
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "attribute_list")
    {
        let mut inner = list.walk();
        for attribute in list.named_children(&mut inner).filter(|c| c.kind() == "attribute") {
            let Some(name) = attribute.child_by_field_name("name") else {
                continue;
            };
            let name = text(name, src).trim();
            let name = name.rsplit('.').next().unwrap_or(name);
            let name = name.strip_suffix("Attribute").unwrap_or(name);
            if matches!(name, "Fact" | "Theory" | "Test" | "TestMethod") {
                return true;
            }
        }
    }
    false
}

fn decl_name(node: Node, src: &str) -> String {
    if let Some(field) = node.child_by_field_name("name") {
        let name = collapse(text(field, src));
        if !name.is_empty() {
            return name;
        }
    }
    let head = header_text(node, src);
    let before = head.split('(').next().unwrap_or(&head).trim();
    before.split_whitespace().next_back().unwrap_or("").to_string()
}

fn method_name(node: Node, src: &str) -> String {
    if node.kind() == "indexer_declaration" {
        return "this".to_string();
    }
    decl_name(node, src)
}

fn qualify(ns: &[String], name: &str) -> String {
    if ns.is_empty() {
        name.to_string()
    } else {
        format!("{}.{name}", ns.join("."))
    }
}

fn qualify_in(decls: &[Decl], parent: Option<usize>, name: &str) -> String {
    match parent {
        Some(index) if decls[index].kind != DeclKind::File => format!("{}.{name}", decls[index].qname),
        _ => name.to_string(),
    }
}

/// The declaration header: attributes, comments and body removed, whitespace collapsed.
fn header_text(node: Node, src: &str) -> String {
    let mut start = node.start_byte();
    let mut end = node.end_byte();
    let mut comments = Vec::new();
    for index in 0..node.named_child_count() {
        let Some(child) = u32::try_from(index).ok().and_then(|i| node.named_child(i)) else {
            continue;
        };
        if child.kind() == "attribute_list" {
            start = start.max(child.end_byte());
        }
        if child.kind() == "comment" {
            comments.push(child.start_byte()..child.end_byte());
        }
        if BODY_KINDS.contains(&child.kind()) {
            end = end.min(child.start_byte());
        }
    }
    if end <= start {
        return String::new();
    }
    // A comment between the attributes and the name (often a commented-out attribute) is no part of it.
    let mut text = String::new();
    let mut at = start;
    for comment in comments.into_iter().filter(|c| c.start >= start && c.end <= end) {
        text.push_str(text_range(src, at..comment.start));
        text.push(' ');
        at = comment.end;
    }
    text.push_str(text_range(src, at..end));
    collapse(&text).trim_end_matches(';').trim().to_string()
}

/// The leading comment block immediately above `node`, markers removed. Only
/// a block that holds a doc comment (`///` or `/**`) counts as documentation.
fn doc_above(node: Node, src: &str) -> Option<String> {
    let mut blocks = Vec::new();
    let mut expected = node.start_position().row;
    let mut current = node;
    while let Some(prev) = current.prev_named_sibling() {
        if prev.kind() != "comment" || prev.end_position().row + 1 != expected {
            break;
        }
        blocks.push(text(prev, src).to_string());
        expected = prev.start_position().row;
        current = prev;
    }
    if blocks.is_empty() {
        return None;
    }
    blocks.reverse();
    strip_doc(&blocks)
}

fn strip_doc(blocks: &[String]) -> Option<String> {
    let mut lines = Vec::new();
    let mut is_doc = false;
    for raw in blocks {
        let raw = raw.trim();
        if let Some(body) = raw.strip_prefix("///") {
            is_doc = true;
            lines.push(body.trim().to_string());
        } else if let Some(body) = raw.strip_prefix("/**") {
            is_doc = true;
            lines.extend(block_lines(body));
        } else if let Some(body) = raw.strip_prefix("/*") {
            lines.extend(block_lines(body));
        } else if let Some(body) = raw.strip_prefix("//") {
            lines.push(body.trim().to_string());
        }
    }
    if !is_doc {
        return None;
    }
    while lines.first().is_some_and(|line| line.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return None;
    }
    Some(lines.join("\n"))
}

fn block_lines(body: &str) -> Vec<String> {
    let body = body.strip_suffix("*/").unwrap_or(body);
    body.lines()
        .map(|line| line.trim().trim_start_matches('*').trim().to_string())
        .collect()
}

// ---------------------------------------------------------------- sites

#[allow(clippy::too_many_arguments)]
fn walk_sites(
    node: Node,
    src: &str,
    decls: &[Decl],
    refs: &mut Vec<RefSite>,
    imports: &mut Vec<ImportDecl>,
    warnings: &mut Vec<Warning>,
    depth: usize,
) {
    if depth > MAX_DEPTH {
        return;
    }
    let kind = node.kind();
    if kind == "using_directive" {
        if let Some(import) = parse_using(node, src) {
            imports.push(import);
        }
        return;
    }
    if node.is_error() || node.is_missing() {
        warnings.push(Warning {
            message: "syntax error".to_string(),
            line: line_of(node.start_position().row),
        });
    }
    match kind {
        "invocation_expression" => {
            if let Some(site) = call_site(node, src, decls) {
                refs.push(site);
            }
            registration_sites(node, src, decls, refs);
            send_site(node, src, decls, refs);
        }
        "member_access_expression" => member_read(node, src, decls, refs),
        "identifier" => bare_read(node, src, decls, refs),
        "object_creation_expression" => {
            if let Some(site) = creation_site(node, src, decls) {
                refs.push(site);
            }
        }
        "base_list" => collect_bases(node, src, decls, refs),
        "parameter" | "variable_declaration" | "property_declaration" | "foreach_statement" => {
            crate::csharp_types::collect(node, src, decls, refs);
        }
        _ => {}
    }
    // All children, not just named ones: a missing `)` is an anonymous token.
    for index in 0..node.child_count() {
        if let Some(child) = u32::try_from(index).ok().and_then(|i| node.child(i)) {
            walk_sites(child, src, decls, refs, imports, warnings, depth + 1);
        }
    }
}

fn call_site(node: Node, src: &str, decls: &[Decl]) -> Option<RefSite> {
    let function = node.child_by_field_name("function").or_else(|| node.named_child(0))?;
    // A call in a chain sits on the line of its name, where a compiler reports it, not where the chain starts.
    let mut at = function;
    let (name, qualifier) = match function.kind() {
        "identifier" => (text(function, src).trim().to_string(), None),
        "generic_name" => (first_identifier(function, src)?, None),
        "qualified_name" => {
            let (name, qualifier) = split_qualified(&collapse(text(function, src)));
            (name, qualifier)
        }
        "member_access_expression" => {
            let name_node = function.child_by_field_name("name")?;
            let receiver = function.child_by_field_name("expression")?;
            at = name_node;
            let name = if name_node.kind() == "generic_name" {
                first_identifier(name_node, src)?
            } else {
                text(name_node, src).trim().to_string()
            };
            (name, Some(collapse(text(receiver, src))))
        }
        _ => return None,
    };
    if name.is_empty() {
        return None;
    }
    let line = line_of(at.start_position().row);
    Some(RefSite {
        name,
        qualifier,
        kind: RefKind::Calls,
        line,
        scope: scope_at(decls, line),
    })
}

fn creation_site(node: Node, src: &str, decls: &[Decl]) -> Option<RefSite> {
    let type_node = node.child_by_field_name("type").or_else(|| node.named_child(0))?;
    let (name, qualifier) = split_qualified(&collapse(text(type_node, src)));
    if name.is_empty() {
        return None;
    }
    let line = line_of(type_node.start_position().row);
    Some(RefSite {
        name,
        qualifier,
        kind: RefKind::Calls,
        line,
        scope: scope_at(decls, line),
    })
}

fn collect_bases(node: Node, src: &str, decls: &[Decl], refs: &mut Vec<RefSite>) {
    let enclosing = node.parent().map(|parent| parent.kind()).unwrap_or("");
    let first_inherits = matches!(
        enclosing,
        "class_declaration" | "record_declaration" | "record_struct_declaration"
    );
    let is_interface = enclosing == "interface_declaration";
    let mut index = 0;
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let type_node = if child.kind() == "primary_constructor_base_type" {
            match child.named_child(0) {
                Some(inner) => inner,
                None => continue,
            }
        } else {
            child
        };
        let (name, qualifier) = split_qualified(&collapse(text(type_node, src)));
        if name.is_empty() {
            continue;
        }
        handler_site(type_node, src, decls, refs);
        let kind = if is_interface || (first_inherits && index == 0) {
            RefKind::Inherits
        } else {
            RefKind::Implements
        };
        let line = line_of(child.start_position().row);
        refs.push(RefSite {
            name,
            qualifier,
            kind,
            line,
            scope: scope_at(decls, line),
        });
        index += 1;
    }
}

// ---------------------------------------------------------------- uses that are no call

/// `Foo`, `A.B.Foo` or `A.Foo<int>` as the name and qualifier of a type site, `None` for what no
/// repository type can be called: a keyword type, an array, a tuple, an alias-qualified name.
fn type_parts(written: &str) -> Option<(String, Option<String>)> {
    let collapsed = collapse(written);
    let mut written = collapsed.trim();
    written = written.strip_prefix("global::").unwrap_or(written);
    while let Some(rest) = written.strip_suffix('?') {
        written = rest.trim_end();
    }
    if written.is_empty() || written.ends_with(']') || written.contains(['(', ':']) {
        return None;
    }
    let (name, qualifier) = split_qualified(written);
    let plain = |part: &str| part.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    if name.is_empty() || !plain(&name) || qualifier.as_deref().is_some_and(|q| !plain(q)) {
        return None;
    }
    if !name.starts_with(|c: char| c.is_alphabetic() || c == '_') || is_keyword_type(&name) {
        return None;
    }
    Some((name, qualifier))
}

fn is_keyword_type(name: &str) -> bool {
    matches!(
        name,
        "var"
            | "dynamic"
            | "object"
            | "string"
            | "bool"
            | "byte"
            | "sbyte"
            | "char"
            | "decimal"
            | "double"
            | "float"
            | "int"
            | "uint"
            | "long"
            | "ulong"
            | "short"
            | "ushort"
            | "nint"
            | "nuint"
            | "void"
    )
}

/// A `References` site on a type written at `type_node`, tagged with what the type is there for.
fn type_site(type_node: Node, src: &str, decls: &[Decl], refs: &mut Vec<RefSite>, tag: &str) {
    let Some((name, qualifier)) = type_parts(text(type_node, src)) else {
        return;
    };
    let line = line_of(type_node.start_position().row);
    refs.push(RefSite {
        name,
        qualifier: Some(crate::csharp_types::tagged(tag, qualifier.as_deref())),
        kind: RefKind::References,
        line,
        scope: scope_at(decls, line),
    });
}

/// `x.Prop` that is not called: a read or a write of a property, field or enum member. The site's
/// qualifier is the receiver when it is a plain dotted path of names, which is all a resolver can
/// type; any other receiver gives no site.
fn member_read(node: Node, src: &str, decls: &[Decl], refs: &mut Vec<RefSite>) {
    let called = node.parent().is_some_and(|parent| {
        parent.kind() == "invocation_expression"
            && parent
                .child_by_field_name("function")
                .is_some_and(|function| function.id() == node.id())
    });
    if called {
        return;
    }
    let (Some(name_node), Some(receiver)) = (node.child_by_field_name("name"), node.child_by_field_name("expression"))
    else {
        return;
    };
    if name_node.kind() != "identifier" {
        return;
    }
    let receiver = text(receiver, src).trim();
    if receiver.is_empty() || !receiver.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') {
        return;
    }
    let line = line_of(name_node.start_position().row);
    refs.push(RefSite {
        name: text(name_node, src).trim().to_string(),
        qualifier: Some(receiver.to_string()),
        kind: RefKind::References,
        line,
        scope: scope_at(decls, line),
    });
}

/// Parents in which a capitalised bare name is read or written as a value: a property or field of
/// the enclosing type (or of a base), unless a local of that name hides it.
const VALUE_PARENTS: &[&str] = &[
    "assignment_expression",
    "binary_expression",
    "argument",
    "return_statement",
    "equals_value_clause",
    "arrow_expression_clause",
    "interpolation",
    "parenthesized_expression",
    "conditional_expression",
    "prefix_unary_expression",
    "postfix_unary_expression",
    "await_expression",
    "element_access_expression",
    "conditional_access_expression",
    "member_access_expression",
    "if_statement",
    "while_statement",
    "is_pattern_expression",
    "switch_expression",
    "throw_expression",
];

fn bare_read(node: Node, src: &str, decls: &[Decl], refs: &mut Vec<RefSite>) {
    let name = text(node, src).trim();
    if !name.starts_with(|c: char| c.is_uppercase()) {
        return;
    }
    let Some(parent) = node.parent() else {
        return;
    };
    if !VALUE_PARENTS.contains(&parent.kind()) {
        return;
    }
    match parent.kind() {
        // `a.Name` names a member of `a`: only the receiver is a bare name.
        "member_access_expression" | "conditional_access_expression" | "element_access_expression" => {
            let receiver = parent.named_child(0);
            if receiver.is_none_or(|receiver| receiver.id() != node.id()) {
                return;
            }
        }
        // `new T { Name = Name }`: the left side is a member of `T`.
        "assignment_expression" => {
            let left = parent
                .child_by_field_name("left")
                .is_some_and(|left| left.id() == node.id());
            if left && parent.parent().is_some_and(|up| up.kind() == "initializer_expression") {
                return;
            }
        }
        _ => {}
    }
    let line = line_of(node.start_position().row);
    refs.push(RefSite {
        name: name.to_string(),
        qualifier: None,
        kind: RefKind::References,
        line,
        scope: scope_at(decls, line),
    });
}

/// The name an invocation calls, however it is written (`F`, `x.F`, `F<T>`, `x.F<T>`), and the
/// type argument list of the name when it has one.
fn invoked<'t>(node: Node<'t>, src: &str) -> Option<(String, Option<Node<'t>>)> {
    let function = node.child_by_field_name("function").or_else(|| node.named_child(0))?;
    let named = match function.kind() {
        "member_access_expression" => function.child_by_field_name("name")?,
        _ => function,
    };
    match named.kind() {
        "identifier" => Some((text(named, src).trim().to_string(), None)),
        "generic_name" => {
            let mut cursor = named.walk();
            let args = named
                .named_children(&mut cursor)
                .find(|child| child.kind() == "type_argument_list");
            Some((first_identifier(named, src)?, args))
        }
        _ => None,
    }
}

fn argument_list(node: Node) -> Option<Node> {
    node.child_by_field_name("arguments").or_else(|| {
        let mut cursor = node.walk();
        node.named_children(&mut cursor)
            .find(|child| child.kind() == "argument_list")
    })
}

/// `services.AddScoped<IX, X>()` and its kin (`AddSingleton`, `AddTransient`, `TryAdd*`, keyed
/// ones, `AddScoped(typeof(IX), typeof(X))`): each type named is a reference of the registering
/// method, so the interface lists the line that wires it.
fn registration_sites(node: Node, src: &str, decls: &[Decl], refs: &mut Vec<RefSite>) {
    let Some((name, type_args)) = invoked(node, src) else {
        return;
    };
    let rest = name.strip_prefix("TryAdd").or_else(|| name.strip_prefix("Add"));
    let registers = rest.is_some_and(|rest| {
        let rest = rest.strip_prefix("Keyed").unwrap_or(rest);
        let rest = rest.strip_prefix("Enumerable").unwrap_or(rest);
        matches!(rest, "Scoped" | "Singleton" | "Transient")
    });
    if !registers {
        return;
    }
    if let Some(list) = type_args {
        let mut cursor = list.walk();
        for argument in list.named_children(&mut cursor) {
            type_site(argument, src, decls, refs, "type");
        }
    }
    let Some(arguments) = argument_list(node) else {
        return;
    };
    let mut cursor = arguments.walk();
    for argument in arguments.named_children(&mut cursor) {
        let mut inner = argument.walk();
        let Some(of) = argument
            .named_children(&mut inner)
            .find(|child| child.kind() == "typeof_expression")
        else {
            continue;
        };
        if let Some(type_node) = of.child_by_field_name("type").or_else(|| of.named_child(0)) {
            type_site(type_node, src, decls, refs, "type");
        }
    }
}

/// A base-list entry that says a class handles a request: `IRequestHandler<Cmd, R>`,
/// `INotificationHandler<Evt>`, any generic interface whose name ends in `Handler`. Its first
/// type argument is the request.
fn handler_site(entry: Node, src: &str, decls: &[Decl], refs: &mut Vec<RefSite>) {
    if entry.kind() != "generic_name" {
        return;
    }
    let Some(name) = first_identifier(entry, src) else {
        return;
    };
    if !name.ends_with("Handler") {
        return;
    }
    let mut cursor = entry.walk();
    let list = entry
        .named_children(&mut cursor)
        .find(|child| child.kind() == "type_argument_list");
    if let Some(request) = list.and_then(|list| list.named_child(0)) {
        type_site(request, src, decls, refs, "handler");
    }
}

/// `mediator.Send(new Cmd(..))`, `Publish(evt)`: the message the call sends, so the resolver can
/// link the sender to the handler of its type.
fn send_site(node: Node, src: &str, decls: &[Decl], refs: &mut Vec<RefSite>) {
    let Some((name, _)) = invoked(node, src) else {
        return;
    };
    if !matches!(name.as_str(), "Send" | "Publish" | "SendAsync" | "PublishAsync") {
        return;
    }
    let Some(first) = argument_list(node).and_then(|list| list.named_child(0)) else {
        return;
    };
    let value = if first.kind() == "argument" {
        u32::try_from(first.named_child_count().saturating_sub(1))
            .ok()
            .and_then(|last| first.named_child(last))
    } else {
        Some(first)
    };
    let Some(value) = value else {
        return;
    };
    match value.kind() {
        "object_creation_expression" => {
            if let Some(type_node) = value.child_by_field_name("type") {
                type_site(type_node, src, decls, refs, "send");
            }
        }
        "identifier" => {
            let line = line_of(value.start_position().row);
            refs.push(RefSite {
                name: text(value, src).trim().to_string(),
                qualifier: Some(crate::csharp_types::tagged("sendvar", None)),
                kind: RefKind::References,
                line,
                scope: scope_at(decls, line),
            });
        }
        _ => {}
    }
}

fn parse_using(node: Node, src: &str) -> Option<ImportDecl> {
    let text = collapse(text(node, src));
    let text = text.strip_suffix(';').unwrap_or(&text).trim();
    let global = text.starts_with("global ");
    let text = text.strip_prefix("global ").unwrap_or(text).trim();
    let text = text.strip_prefix("using ").unwrap_or(text).trim();
    let (is_static, text) = match text.strip_prefix("static ") {
        Some(rest) => (true, rest.trim()),
        None => (false, text),
    };
    if text.is_empty() {
        return None;
    }
    let (alias, path) = match text.split_once('=') {
        Some((alias, path)) => (Some(squeeze(alias)), squeeze(path)),
        None => (None, squeeze(text)),
    };
    let glob = path.ends_with(".*");
    let path = path.strip_suffix(".*").unwrap_or(&path).to_string();
    if path.is_empty() {
        return None;
    }
    Some(ImportDecl {
        path,
        alias,
        glob,
        is_static,
        global,
        line: line_of(node.start_position().row),
    })
}

// ---------------------------------------------------------------- helpers

pub(crate) fn scope_at(decls: &[Decl], line: u32) -> Option<usize> {
    decls
        .iter()
        .rposition(|decl| decl.line_start <= line && line <= decl.line_end)
}

pub(crate) fn split_qualified(text: &str) -> (String, Option<String>) {
    let mut depth = 0i32;
    let mut last_dot = None;
    for (index, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            '.' if depth == 0 => last_dot = Some(index),
            _ => {}
        }
    }
    let (qualifier, name) = match last_dot {
        Some(index) => (text[..index].trim(), text[index + 1..].trim()),
        None => ("", text.trim()),
    };
    let name = match name.find('<') {
        Some(index) => name[..index].trim(),
        None => name,
    };
    let qualifier = qualifier.trim();
    (
        name.to_string(),
        if qualifier.is_empty() {
            None
        } else {
            Some(qualifier.to_string())
        },
    )
}

fn first_identifier(node: Node, src: &str) -> Option<String> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "identifier");
    found.map(|child| text(child, src).trim().to_string())
}

pub(crate) fn text<'a>(node: Node, src: &'a str) -> &'a str {
    text_range(src, node.byte_range())
}

fn text_range(src: &str, range: std::ops::Range<usize>) -> &str {
    src.get(range).unwrap_or("")
}

pub(crate) fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn squeeze(text: &str) -> String {
    text.split_whitespace().collect()
}

pub(crate) fn line_of(row: usize) -> u32 {
    row as u32 + 1
}

fn file_stem(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_string()
}
