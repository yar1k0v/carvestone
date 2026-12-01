//! Cypher over the stone graph, through Relate when it is installed (ADR-26).
//!
//! Stone builds the graph; Relate (relatedb.ai), an embedded Cypher database, only answers
//! questions about it. The `nodes` and `rels` views of the index are written to a Relate file
//! under `.stone/graph`, again whenever the graph changed, and each statement runs read-only
//! against that file. Without Relate on the machine nothing else in stone changes.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::Connection;

use crate::code::open;
use crate::code_index::meta_value;
use crate::code_native::find_program;
use crate::repo::{EngineError, Repo};

/// Changes when the exported shape does, so an older file is written again.
const SHAPE: &str = "1";
const INSTALL: &str = "stone query needs Relate (relatedb.ai), which is not installed; install it with \
`curl -sSfL https://relatedb.ai/install.sh | bash`, or on Windows \
`powershell -ExecutionPolicy ByPass -c \"irm https://relatedb.ai/install.ps1 | iex\"`. The rest of stone works without it";

/// What the graph holds: each node label and relationship type with its count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraphShape {
    pub labels: Vec<(String, usize)>,
    pub types: Vec<(String, usize)>,
}

/// `symbol` as the label `Symbol`.
fn label_of(kind: &str) -> String {
    let mut chars = kind.chars().filter(|c| c.is_ascii_alphanumeric());
    match chars.next() {
        Some(first) => std::iter::once(first.to_ascii_uppercase()).chain(chars).collect(),
        None => "Node".to_string(),
    }
}

/// `co_changed` as the relationship type `CO_CHANGED`.
fn type_of(kind: &str) -> String {
    kind.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// The labels and relationship types a statement can use, from the index alone.
pub fn shape(repo: &Repo) -> Result<GraphShape, EngineError> {
    let index = open(repo)?;
    shape_of(index.conn())
}

fn shape_of(conn: &Connection) -> Result<GraphShape, EngineError> {
    let count = |sql: &str, name: fn(&str) -> String| -> Result<Vec<(String, usize)>, EngineError> {
        let mut found: BTreeMap<String, usize> = BTreeMap::new();
        let mut stmt = conn.prepare(sql)?;
        for row in stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, usize>(1)?)))? {
            let (kind, n) = row?;
            *found.entry(name(&kind)).or_default() += n;
        }
        Ok(found.into_iter().collect())
    };
    Ok(GraphShape {
        labels: count("SELECT kind, count(*) FROM nodes GROUP BY kind", label_of)?,
        types: count(
            "SELECT kind, count(*) FROM rels WHERE to_id IS NOT NULL GROUP BY kind",
            type_of,
        )?,
    })
}

/// Relate on the search path, or where its installer puts it (a shell opened before the install
/// does not have that folder on its path yet).
fn relate() -> Option<PathBuf> {
    let search = std::env::var_os("PATH").unwrap_or_default();
    if let Some(found) = find_program("relate", &search) {
        return Some(found);
    }
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        places.push(PathBuf::from(local).join("Programs").join("relate"));
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        places.push(PathBuf::from(home).join(".local").join("bin"));
    }
    let places: OsString = std::env::join_paths(places).ok()?;
    find_program("relate", &places)
}

fn cell(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> EngineError + '_ {
    move |err| EngineError::Invalid(format!("cannot write {}: {err}", path.display()))
}

/// What the file was built from: when this text changes, the graph did.
fn stamp_of(conn: &Connection) -> Result<String, EngineError> {
    let version = meta_value(conn, "graph_version")?.unwrap_or_default();
    let (files, moved, native, links): (i64, f64, i64, i64) = conn.query_row(
        "SELECT (SELECT count(*) FROM files), (SELECT total(mtime_ns) FROM files), \
                (SELECT count(*) FROM native_edges), (SELECT count(*) FROM links)",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    Ok(format!("{SHAPE} {version} {files} {moved} {native} {links}"))
}

/// Writes the graph to `dir/graph.rl` unless the file there is of this graph already.
fn build(conn: &Connection, program: &Path, dir: &Path) -> Result<PathBuf, EngineError> {
    let file = dir.join("graph.rl");
    let stamp_file = dir.join("graph.stamp");
    let stamp = stamp_of(conn)?;
    if file.exists() && std::fs::read_to_string(&stamp_file).is_ok_and(|old| old == stamp) {
        return Ok(file);
    }
    std::fs::create_dir_all(dir).map_err(io(dir))?;
    let work = dir.join(format!("build-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(io(&work))?;

    let mut ids: BTreeSet<String> = BTreeSet::new();
    let mut nodes: BTreeMap<String, String> = BTreeMap::new();
    {
        let mut stmt = conn.prepare("SELECT id, kind, name, path, line_start, line_end FROM nodes")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<i64>>(4)?,
                row.get::<_, Option<i64>>(5)?,
            ))
        })?;
        for row in rows {
            let (id, kind, name, path, start, end) = row?;
            if !ids.insert(id.clone()) {
                continue;
            }
            let number = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
            let text = nodes
                .entry(label_of(&kind))
                .or_insert_with(|| "id:ID,name,path,line_start:int,line_end:int\n".to_string());
            text.push_str(&format!(
                "{},{},{},{},{}\n",
                cell(&id),
                cell(name.as_deref().unwrap_or_default()),
                cell(path.as_deref().unwrap_or_default()),
                number(start),
                number(end)
            ));
        }
    }
    let mut rels: BTreeMap<String, String> = BTreeMap::new();
    {
        let mut stmt = conn.prepare("SELECT from_id, to_id, kind, source FROM rels WHERE to_id IS NOT NULL")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (from, to, kind, source) = row?;
            // Relate refuses a link whose end it has no node for.
            if !ids.contains(&from) || !ids.contains(&to) {
                continue;
            }
            rels.entry(type_of(&kind))
                .or_insert_with(|| ":START_ID,:END_ID,source\n".to_string())
                .push_str(&format!("{},{},{}\n", cell(&from), cell(&to), cell(&source)));
        }
    }

    let fresh = work.join("graph.rl");
    let mut command = Command::new(program);
    command.arg("import").arg("--database").arg(&fresh).arg("--json");
    for (flag, groups, prefix) in [("--nodes", &nodes, "n"), ("--relationships", &rels, "r")] {
        for (name, text) in groups {
            let csv = work.join(format!("{prefix}-{name}.csv"));
            std::fs::write(&csv, text).map_err(io(&csv))?;
            let mut value = OsString::from(format!("{name}="));
            value.push(&csv);
            command.arg(flag).arg(value);
        }
    }
    let out = command
        .output()
        .map_err(|err| EngineError::Invalid(format!("could not run Relate: {err}")))?;
    if !out.status.success() {
        let _ = std::fs::remove_dir_all(&work);
        return Err(EngineError::Invalid(format!(
            "Relate could not load the graph: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let _ = std::fs::remove_file(&file);
    std::fs::rename(&fresh, &file).map_err(io(&file))?;
    std::fs::write(&stamp_file, stamp).map_err(io(&stamp_file))?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(file)
}

/// Runs one Cypher statement read-only against the graph and returns what Relate printed: CSV,
/// or JSON with `json`. Fails with the install command when Relate is not on the machine.
pub fn query(repo: &Repo, cypher: &str, json: bool) -> Result<String, EngineError> {
    let Some(program) = relate() else {
        return Err(EngineError::Invalid(INSTALL.to_string()));
    };
    let index = open(repo)?;
    let dir = repo.store.layout.root.join(".stone").join("graph");
    let file = build(index.conn(), &program, &dir)?;
    let out = Command::new(&program)
        .arg("--database")
        .arg(&file)
        .arg("--read-only")
        .args(["--mode", if json { "json" } else { "csv" }])
        .arg(cypher)
        .output()
        .map_err(|err| EngineError::Invalid(format!("could not run Relate: {err}")))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        let said = if said.trim().is_empty() {
            String::from_utf8_lossy(&out.stdout).into_owned()
        } else {
            said.into_owned()
        };
        // Relate adds a line about its own feedback channel; it says nothing about the statement.
        let said: Vec<&str> = said
            .lines()
            .filter(|line| !line.starts_with("hint: agent feedback"))
            .collect();
        return Err(EngineError::Invalid(said.join("\n").trim().to_string()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
