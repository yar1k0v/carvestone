//! The code around words that name no definition: a question by topic ("trip building profile")
//! or a name written from memory. The closest names come with what an agent would ask next, so
//! the answer needs no second call: where each is declared, its signature, what its doc comment
//! says, what it extends, what extends or implements it, and what uses it.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::code_find::short_qname;
use crate::code_near;
use crate::code_rank::is_test_path;
use crate::repo::{EngineError, Repo};

/// How many names are described.
const HEADS: usize = 8;
/// One link to a name already chosen counts as this many places in the ranking: the names that
/// work together are one answer.
const LINK_PLACES: usize = 4;
/// How many names are ranked to choose them from: a method gives way to its type.
const RANKED: usize = 18;
/// Users listed for one name; the rest are counted.
const USES_SHOWN: usize = 8;
/// A doc comment is cut to this, at a sentence end when one is near.
const SUMMARY_CHARS: usize = 260;
/// Callees listed for one name when their names hold query words, and when none does.
const CALLS_SHOWN: usize = 6;
const CALLS_UNNAMED: usize = 3;
/// A name this long or shorter comes with its source.
const BODY_LINES: u32 = 50;
/// The source lines one answer carries over all its names.
const BODY_LINES_TOTAL: u32 = 260;
/// Members listed for a type too long to show.
const MEMBERS_SHOWN: usize = 40;

/// Another symbol, by where it is declared.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TopicRef {
    pub symbol: String,
    pub path: String,
    pub line: u32,
}

/// A function or method one call away, by where it is declared.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TopicPlace {
    pub symbol: String,
    pub path: String,
    pub lines: [u32; 2],
    /// How many words of the query its name holds.
    #[serde(default)]
    pub matched: u32,
}

/// What the symbols `from` call, the callees whose names hold query words first: the next place
/// a reader would ask for.
pub(crate) fn callees(
    conn: &Connection,
    from: &[i64],
    skip: &HashSet<i64>,
    words: &[String],
) -> Result<Vec<TopicPlace>, EngineError> {
    if from.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare(&format!(
        "SELECT DISTINCT d.id, d.qname, d.name, f.path, d.line_start, d.line_end \
         FROM edge_ends e JOIN symbols d ON d.id = e.dst_id JOIN files f ON f.id = d.file_id \
         WHERE e.src_id IN ({}) AND e.kind = 'calls' AND d.kind IN ('function', 'method')",
        id_list(from.iter().copied())
    ))?;
    type Row = (i64, String, String, String, u32, u32);
    let rows: Vec<Row> = stmt
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut found: Vec<TopicPlace> = Vec::new();
    for (id, qname, name, path, first, last) in rows {
        if skip.contains(&id) || is_test_path(&path) {
            continue;
        }
        let parts = code_near::parts_of(&name);
        let matched = words
            .iter()
            .filter(|word| parts.iter().any(|part| code_near::part_match(word, part) > 0.0))
            .count() as u32;
        found.push(TopicPlace {
            symbol: short_qname(&qname),
            path,
            lines: [first, last],
            matched,
        });
    }
    found.sort_by(|a, b| {
        b.matched
            .cmp(&a.matched)
            .then_with(|| (&a.path, a.lines[0]).cmp(&(&b.path, b.lines[0])))
    });
    found.dedup_by(|a, b| a.path == b.path && a.lines == b.lines);
    let named = found.iter().filter(|place| place.matched > 0).count();
    found.truncate(named.min(CALLS_SHOWN).max(CALLS_UNNAMED.min(found.len())));
    Ok(found)
}

/// A symbol that uses a name, with the lines where it does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TopicUse {
    pub symbol: String,
    pub path: String,
    pub lines: Vec<u32>,
    /// The members it uses, when it uses members of a type and not only the type.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub members: Vec<String>,
}

/// One name close to the words, with the code around it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TopicGroup {
    pub symbol: String,
    pub kind: String,
    pub path: String,
    pub lines: [u32; 2],
    pub signature: String,
    /// The start of its doc comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub summary: Option<String>,
    /// The source of a short function or type, each line led by its number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub body: Option<String>,
    /// What a longer type declares, in line order: `name  L<first>-<last>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub members: Vec<String>,
    /// Other declarations with the same name and kind, which are not described again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<TopicRef>>", optional))]
    pub also: Vec<TopicRef>,
    /// What it extends or implements.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<TopicRef>>", optional))]
    pub extends: Vec<TopicRef>,
    /// What extends or implements it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<TopicRef>>", optional))]
    pub extended_by: Vec<TopicRef>,
    /// What it calls, the callees named like the query first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<TopicPlace>>", optional))]
    pub calls: Vec<TopicPlace>,
    /// What calls or names it or its members, outside itself and outside tests.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<TopicUse>>", optional))]
    pub used_by: Vec<TopicUse>,
    /// Users past the ones listed.
    #[serde(default, skip_serializing_if = "crate::code::is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub used_more: usize,
    /// Users in tests, which are not listed.
    #[serde(default, skip_serializing_if = "crate::code::is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub used_in_tests: usize,
}

struct Sym {
    name: String,
    kind: String,
    parent: Option<i64>,
    signature: String,
    doc: Option<String>,
    lines: [u32; 2],
    path: String,
}

fn id_list(ids: impl IntoIterator<Item = i64>) -> String {
    ids.into_iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",")
}

fn symbols(conn: &Connection, ids: &[i64]) -> Result<HashMap<i64, Sym>, EngineError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT s.id, s.kind, s.parent_id, s.signature, s.doc, s.line_start, s.line_end, f.path, s.name \
         FROM symbols s JOIN files f ON f.id = s.file_id WHERE s.id IN ({})",
        id_list(ids.iter().copied())
    ))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                Sym {
                    name: row.get(8)?,
                    kind: row.get(1)?,
                    parent: row.get(2)?,
                    signature: row.get(3)?,
                    doc: row.get(4)?,
                    lines: [row.get(5)?, row.get(6)?],
                    path: row.get(7)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// The members of a type, by id.
pub(crate) fn members(conn: &Connection, id: i64) -> Result<HashMap<i64, String>, EngineError> {
    let mut stmt = conn.prepare("SELECT id, name FROM symbols WHERE parent_id = ?1")?;
    let rows = stmt
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// What a type declares, in line order.
fn member_lines(conn: &Connection, id: i64) -> Result<Vec<String>, EngineError> {
    let mut stmt = conn
        .prepare("SELECT name, line_start, line_end FROM symbols WHERE parent_id = ?1 ORDER BY line_start LIMIT ?2")?;
    let rows = stmt
        .query_map(rusqlite::params![id, MEMBERS_SHOWN as i64], |row| {
            let (name, first, last): (String, u32, u32) = (row.get(0)?, row.get(1)?, row.get(2)?);
            Ok(if first == last {
                format!("{name}  L{first}")
            } else {
                format!("{name}  L{first}-{last}")
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// A doc comment as one line of plain text: comment marks and XML tags go, a `cref` keeps its
/// name; cut at a sentence end near `SUMMARY_CHARS`.
pub(crate) fn summary(doc: &str) -> Option<String> {
    let mut plain = String::new();
    let mut rest = doc;
    while let Some(open) = rest.find('<') {
        plain.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else {
            rest = &rest[open + 1..];
            plain.push('<');
            continue;
        };
        let tag = &rest[open + 1..open + close];
        let tag_like = tag.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '/');
        if !tag_like {
            plain.push('<');
            rest = &rest[open + 1..];
            continue;
        }
        for key in ["cref=\"", "name=\"", "langword=\""] {
            if let Some(at) = tag.find(key) {
                let value = &tag[at + key.len()..];
                let value = value.split('"').next().unwrap_or("");
                let value = value.split_once(':').map_or(value, |(_, name)| name);
                plain.push_str(value.rsplit('.').next().unwrap_or(value));
                break;
            }
        }
        rest = &rest[open + close + 1..];
    }
    plain.push_str(rest);
    let words: Vec<&str> = plain
        .lines()
        .map(|line| line.trim().trim_start_matches(['/', '*', '!', '#']).trim())
        .flat_map(str::split_whitespace)
        .collect();
    let flat = words.join(" ");
    let flat = flat.trim_end_matches("*/").trim();
    if flat.is_empty() {
        return None;
    }
    if flat.chars().count() <= SUMMARY_CHARS {
        return Some(flat.to_string());
    }
    let cut: String = flat.chars().take(SUMMARY_CHARS).collect();
    let end = cut.rfind(". ").filter(|at| *at >= SUMMARY_CHARS / 3);
    Some(match end {
        Some(at) => cut[..=at].to_string(),
        None => format!("{}…", cut.trim_end()),
    })
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What extends, implements, calls or names `id` or one of its members, written into `group`.
/// Returns the symbols that do, and the types they sit in.
fn incoming(
    conn: &Connection,
    id: i64,
    inside: &HashMap<i64, String>,
    group: &mut TopicGroup,
) -> Result<HashSet<i64>, EngineError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT e.dst_id, e.kind, s.id, s.qname, s.parent_id, f.path, e.line \
         FROM edge_ends e JOIN symbols s ON s.id = e.src_id JOIN files f ON f.id = e.file_id \
         WHERE e.dst_id IN ({}) AND e.kind IN ('calls', 'references', 'inherits', 'implements')",
        id_list(std::iter::once(id).chain(inside.keys().copied()))
    ))?;
    type Row = (i64, String, i64, String, Option<i64>, String, u32);
    let rows: Vec<Row> = stmt
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut extended: BTreeMap<(String, u32), String> = BTreeMap::new();
    let mut uses: BTreeMap<(String, String), (Vec<u32>, Vec<String>)> = BTreeMap::new();
    let mut tests: HashSet<i64> = HashSet::new();
    let mut linked: HashSet<i64> = HashSet::new();
    for (dst, kind, src, qname, parent, path, line) in rows {
        if kind == "inherits" || kind == "implements" {
            if dst == id {
                linked.insert(src);
                extended.insert((path, line), short_qname(&qname));
            }
            continue;
        }
        // Its own code using itself says nothing about who depends on it.
        if src == id || inside.contains_key(&src) || parent.is_some_and(|p| p == id || inside.contains_key(&p)) {
            continue;
        }
        if is_test_path(&path) {
            tests.insert(src);
            continue;
        }
        linked.insert(src);
        linked.extend(parent);
        let (lines, of) = uses.entry((path, short_qname(&qname))).or_default();
        if !lines.contains(&line) {
            lines.push(line);
        }
        if let Some(member) = inside.get(&dst)
            && !of.contains(member)
        {
            of.push(member.clone());
        }
    }
    group.extended_by = extended
        .into_iter()
        .map(|((path, line), symbol)| TopicRef { symbol, path, line })
        .collect();
    group.used_in_tests = tests.len();
    let mut used: Vec<TopicUse> = uses
        .into_iter()
        .map(|((path, symbol), (mut lines, members))| {
            lines.sort_unstable();
            TopicUse {
                symbol,
                path,
                lines,
                members,
            }
        })
        .collect();
    group.used_more = used.len().saturating_sub(USES_SHOWN);
    used.truncate(USES_SHOWN);
    group.used_by = used;
    Ok(linked)
}

/// What `id` extends or implements.
fn outgoing(conn: &Connection, id: i64) -> Result<Vec<(i64, TopicRef)>, EngineError> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT d.qname, f.path, d.line_start, d.id FROM edge_ends e JOIN symbols d ON d.id = e.dst_id \
         JOIN files f ON f.id = d.file_id WHERE e.src_id = ?1 AND e.kind IN ('inherits', 'implements') \
         ORDER BY f.path, d.line_start",
    )?;
    let rows = stmt
        .query_map([id], |row| {
            Ok((
                row.get(3)?,
                TopicRef {
                    symbol: short_qname(&row.get::<_, String>(0)?),
                    path: row.get(1)?,
                    line: row.get(2)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// The names closest to `text`, each with the code around it: the closest first, then the ones
/// that work with those already chosen ahead of names that only sound alike.
pub(crate) fn picture(repo: &Repo, conn: &Connection, text: &str, body: bool) -> Result<Vec<TopicGroup>, EngineError> {
    let ranked = code_near::ranked(repo, conn, text, None, RANKED)?;
    let words = code_near::query_words(text);
    if ranked.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<i64> = ranked.iter().map(|(id, _)| *id).collect();
    let known = symbols(conn, &ids)?;
    let offered: HashSet<i64> = ids.iter().copied().collect();
    let mut groups: Vec<(i64, HashSet<i64>, TopicGroup)> = Vec::new();
    for (id, near) in &ranked {
        let Some(sym) = known.get(id) else { continue };
        // A member gives way to its type, which lists who uses the member.
        if sym.parent.is_some_and(|parent| offered.contains(&parent)) {
            continue;
        }
        // The same name declared again (a copy in another repo, an override) is the same answer.
        if let Some((_, _, first)) = groups.iter_mut().find(|(first, _, _)| {
            known
                .get(first)
                .is_some_and(|f| f.name == sym.name && f.kind == sym.kind)
        }) {
            first.also.push(TopicRef {
                symbol: near.symbol.clone(),
                path: sym.path.clone(),
                line: sym.lines[0],
            });
            continue;
        }
        let inside = if sym.kind == "type" {
            members(conn, *id)?
        } else {
            HashMap::new()
        };
        let mut group = TopicGroup {
            symbol: near.symbol.clone(),
            kind: sym.kind.clone(),
            path: sym.path.clone(),
            lines: sym.lines,
            signature: one_line(&sym.signature),
            summary: sym.doc.as_deref().and_then(summary),
            body: None,
            members: Vec::new(),
            also: Vec::new(),
            extends: Vec::new(),
            extended_by: Vec::new(),
            calls: {
                let mut from: Vec<i64> = inside.keys().copied().collect();
                from.push(*id);
                let skip: HashSet<i64> = from.iter().copied().collect();
                callees(conn, &from, &skip, &words)?
            },
            used_by: Vec::new(),
            used_more: 0,
            used_in_tests: 0,
        };
        let mut linked = incoming(conn, *id, &inside, &mut group)?;
        for (parent, base) in outgoing(conn, *id)? {
            linked.insert(parent);
            group.extends.push(base);
        }
        groups.push((*id, linked, group));
    }
    let mut chosen: Vec<(i64, HashSet<i64>, TopicGroup)> = Vec::new();
    while chosen.len() < HEADS && !groups.is_empty() {
        let total = groups.len();
        let best = groups
            .iter()
            .enumerate()
            .max_by_key(|(place, (id, linked, _))| {
                let links = chosen
                    .iter()
                    .filter(|(other, theirs, _)| linked.contains(other) || theirs.contains(id))
                    .count();
                (links * LINK_PLACES + total - place, total - place)
            })
            .map(|(place, _)| place)
            .unwrap_or(0);
        chosen.push(groups.remove(best));
    }
    let root = repo.store.layout.root.clone();
    let mut spent = 0;
    let mut out = Vec::new();
    for (id, _, mut group) in chosen {
        let span = group.lines[1].saturating_sub(group.lines[0]) + 1;
        if body && span > 1 && span <= BODY_LINES && spent + span <= BODY_LINES_TOTAL {
            group.body = crate::code_find::source_lines(&root, &group.path, group.lines[0], group.lines[1]);
            spent += span;
        } else if group.kind == "type" {
            group.members = member_lines(conn, id)?;
        }
        out.push(group);
    }
    Ok(out)
}
