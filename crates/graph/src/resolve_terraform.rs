//! Terraform resolution. A module's local `source` (`./net`, `../shared`) is joined to the folder
//! of the file that declares the module, with `.` and `..` segments folded; it is one exact
//! `Imports` edge to the file declaration of each Terraform file directly in that folder. A folder
//! with no Terraform file, or any other source (registry, git, URL), is an edge without a target.
//! Resource references (`aws_vpc.main.id`) are not resolved (ADR-22).

use crate::facts::{Lang, RefKind};
use crate::resolve::{Edge, Node, Resolver, SymRef, World, finish};
use crate::terraform::folder_of;

pub(crate) struct TerraformResolver;

impl Resolver for TerraformResolver {
    fn resolve_files(&self, world: &World, files: &[usize]) -> Vec<Edge> {
        let mut edges = Vec::new();
        for &file in files {
            let Some(facts) = world.files().get(file).filter(|facts| facts.lang == Lang::Terraform) else {
                continue;
            };
            for site in facts.refs.iter().filter(|site| site.kind == RefKind::Imports) {
                let src = Node::Decl(SymRef {
                    file,
                    decl: site.scope.unwrap_or(0),
                });
                let targets: Vec<usize> = local_folder(folder_of(&facts.path), &site.name)
                    .map(|folder| {
                        world
                            .files()
                            .iter()
                            .enumerate()
                            .filter(|(_, other)| other.lang == Lang::Terraform && folder_of(&other.path) == folder)
                            .map(|(index, _)| index)
                            .collect()
                    })
                    .unwrap_or_default();
                if targets.is_empty() {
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
                for target in targets {
                    edges.push(Edge {
                        src: src.clone(),
                        dst: Some(Node::Decl(SymRef { file: target, decl: 0 })),
                        dst_name: world.files()[target].path.clone(),
                        kind: site.kind,
                        exact: true,
                        line: site.line,
                    });
                }
            }
        }
        finish(edges)
    }
}

/// The repo folder a local module source points at from `base` (`.` for the root), or `None`
/// for a source that is not local or climbs above the repo root.
fn local_folder(base: &str, source: &str) -> Option<String> {
    if !(source.starts_with("./") || source.starts_with("../")) {
        return None;
    }
    let mut parts: Vec<&str> = base
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    for part in source.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    })
}
