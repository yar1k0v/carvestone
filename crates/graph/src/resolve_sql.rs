//! SQL resolution. A `References` site (a foreign key, a relation a view reads) names a table or
//! view: it resolves to every SQL type whose `qname` equals the name (ASCII case-insensitive),
//! else to every one whose `name` equals the name's last part. One match is an exact edge,
//! several are one inferred edge each, none is an edge without a target.

use std::collections::BTreeMap;

use crate::facts::{DeclKind, Lang};
use crate::resolve::{Edge, Node, Resolver, SymRef, World, finish};

pub(crate) struct SqlResolver;

impl Resolver for SqlResolver {
    fn resolve_files(&self, world: &World, files: &[usize]) -> Vec<Edge> {
        let mut by_qname: BTreeMap<String, Vec<SymRef>> = BTreeMap::new();
        let mut by_name: BTreeMap<String, Vec<SymRef>> = BTreeMap::new();
        for (file, facts) in world.files().iter().enumerate() {
            if facts.lang != Lang::Sql {
                continue;
            }
            for (decl, found) in facts.decls.iter().enumerate() {
                if found.kind != DeclKind::Type {
                    continue;
                }
                let sym = SymRef { file, decl };
                by_qname.entry(found.qname.to_ascii_lowercase()).or_default().push(sym);
                by_name.entry(found.name.to_ascii_lowercase()).or_default().push(sym);
            }
        }
        let mut edges = Vec::new();
        for &file in files {
            let Some(facts) = world.files().get(file).filter(|facts| facts.lang == Lang::Sql) else {
                continue;
            };
            for site in &facts.refs {
                let src = Node::Decl(SymRef {
                    file,
                    decl: site.scope.unwrap_or(0),
                });
                let last = site.name.rsplit('.').next().unwrap_or(&site.name);
                let found = by_qname
                    .get(&site.name.to_ascii_lowercase())
                    .or_else(|| by_name.get(&last.to_ascii_lowercase()))
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                if found.is_empty() {
                    edges.push(Edge {
                        src,
                        dst: None,
                        dst_name: site.name.clone(),
                        kind: site.kind,
                        exact: false,
                        line: site.line,
                    });
                    continue;
                }
                let exact = found.len() == 1;
                for &target in found {
                    edges.push(Edge {
                        src: src.clone(),
                        dst: Some(Node::Decl(target)),
                        dst_name: world.decl(target).qname.clone(),
                        kind: site.kind,
                        exact,
                        line: site.line,
                    });
                }
            }
        }
        finish(edges)
    }
}
