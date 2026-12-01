//! `stone brief`: a task, its links, entry points, outlines and precedents in one answer; for a
//! doc, decision, plan or architecture item, its links, backlinks, entry points and finished tasks.
//!
//! The engine builds the parts; the adapters cut them with [`crate::tiers::fit`]. The task (or
//! item) and its links are critical, everything else shrinks to fit.

use std::collections::{BTreeSet, HashMap, HashSet};

use carvestone_core::{ItemType, Section, paragraphs, section_text, sections, strip_anchors};
use carvestone_store::Entry;
use serde::Serialize;

use crate::arch_graph::is_arch;
use crate::code::{CodeQuery, OutlineEntry, open, outline};
use crate::code_entries::{EntryState, entries, entry_state};
use crate::design::span_target;
use crate::ladder;
use crate::links::{LinkContext, links_of};
use crate::precedents::{Lookup, Precedent, STOP_WORDS, is_task, precedents, title_words};
use crate::ready::{path_of, plan_lines, plan_spans};
use crate::repo::{EngineError, Repo};
use crate::resolve::Snapshot;
use crate::stale::staleness_in;
use crate::tiers::{Part, tokens};
use crate::timeline::Date;

/// Tokens a brief aims for when --budget is absent.
pub const DEFAULT_BUDGET: usize = 2000;
/// Entry rows listed per component.
const ENTRIES_PER_COMPONENT: usize = 10;
/// Precedent lines listed: a fixed reserve, so large outlines never push them out of the brief.
const PRECEDENTS_SHOWN: usize = 2;
/// Finished tasks listed in the brief of a doc, decision, plan or architecture item.
const PRECEDENTS_SHOWN_ITEM: usize = 5;
/// Finished tasks asked for per component before the word filter picks the ones shown.
const FINISHED_CANDIDATES: usize = 50;
/// Paragraphs of other items that link to a task, printed whole in its brief.
const PARAGRAPH_SOURCES: usize = 3;
/// Characters of the one purpose line a business or product rung keeps in the critical ladder.
const FAR_LINE_CHARS: usize = 70;
/// Characters of each purpose line a feature, spec or work rung keeps in the critical ladder.
const NEAR_LINE_CHARS: usize = 110;
/// The task sections the brief prints whole, as anchor and title.
const TASK_SECTIONS: [(&str, &str); 3] = [
    ("description", "Description"),
    ("acceptance-criteria", "Acceptance criteria"),
    ("plan", "Plan"),
];
/// The relation kinds that make a target a linked item of the task; `paragraph` is a link from one
/// paragraph's anchor comment.
const LINK_KINDS: [&str; 4] = ["links", "components", "wikilink", "paragraph"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Brief {
    /// The label of the item the brief is about, such as `CS-12` or `docs/feature`.
    pub task: String,
    pub parts: Vec<Part>,
}

/// Everything a task needs to start, in print order.
pub fn brief(repo: &Repo, task: &str) -> Result<Brief, EngineError> {
    brief_with(repo, task, true)
}

/// A task brief without code outlines and precedents, the two parts that read the code index and
/// search history; the map prefetches it. Any other item gets its full brief.
pub fn brief_lean(repo: &Repo, task: &str) -> Result<Brief, EngineError> {
    brief_with(repo, task, false)
}

fn brief_with(repo: &Repo, task: &str, full: bool) -> Result<Brief, EngineError> {
    let snapshot = repo.snapshot()?;
    let (entry, _) = snapshot.resolve(task)?;
    let Some(item) = entry.item.as_ref().filter(|_| is_task(entry)) else {
        return item_brief(repo, &snapshot, entry);
    };
    let label = snapshot.label(entry);

    let mut parts = vec![Part::critical("task", task_lines(&label, entry))];
    parts.extend(targets_part(repo, item));
    let rungs = ladder::up_from(repo, &snapshot, entry);
    parts.extend(ladder_parts(&rungs));
    let linked = linked_items(repo, &snapshot, entry);
    if !linked.is_empty() {
        let mut part = Part::critical("links", link_lines(&snapshot, &linked));
        part.heading = Some("Links:".to_string());
        parts.push(part);
    }
    parts.extend(paragraph_part(repo, &snapshot, entry));
    parts.extend(paragraph_sources(repo, &snapshot, entry, &linked));
    for link in &linked {
        // A rung of the ladder is already printed with its purpose.
        let on_ladder = link
            .target
            .is_some_and(|target| rungs.iter().any(|rung| rung.id == snapshot.label(target)));
        if on_ladder {
            continue;
        }
        if let Some(part) = section_part(&snapshot, link) {
            parts.push(part);
        }
    }

    if !item.fields.components.is_empty() {
        let lines = item
            .fields
            .components
            .iter()
            .flat_map(|id| entry_lines(repo, id))
            .collect();
        parts.push(Part::optional("entry points", Some("Entry points:"), lines));
    }
    if !full {
        return Ok(Brief { task: label, parts });
    }
    let index = (!item.fields.paths.is_empty()).then(|| open(repo).ok()).flatten();
    for path in &item.fields.paths {
        // A file that exists but is not code has nothing to outline.
        let not_code = repo.store.layout.root.join(path).is_file()
            && index
                .as_ref()
                .is_some_and(|index| matches!(entry_state(index.conn(), path), Ok(EntryState::NoFile)));
        if !not_code {
            parts.push(outline_part(repo, path));
        }
    }
    if let Some(part) = precedents_part(repo, &label) {
        parts.push(part);
    }
    Ok(Brief { task: label, parts })
}

/// What a doc, decision, plan or architecture item holds together: itself, what it links to,
/// what links to it, the entry points of its components and finished tasks on them.
fn item_brief(repo: &Repo, snapshot: &Snapshot, entry: &Entry) -> Result<Brief, EngineError> {
    let label = snapshot.label(entry);
    let today = Date::today();
    let stale_of = |id: &str| staleness_in(repo, snapshot, id, today).ok().flatten();

    let mut lines = vec![item_line(&label, entry)];
    if let Some(description) = entry.item.as_ref().and_then(|item| item.fields.description.as_deref()) {
        lines.extend(text_lines(description));
    }
    if let Some(stale) = stale_of(&label) {
        lines.push(format!("stale: {}", stale.reason));
    }
    let mut parts = vec![Part::critical("item", lines)];

    let linked = linked_items(repo, snapshot, entry);
    if !linked.is_empty() {
        let lines = link_lines(snapshot, &linked)
            .into_iter()
            .zip(&linked)
            .map(|(line, link)| match link.target {
                Some(target) if stale_of(&snapshot.label(target)).is_some() => format!("{line}  stale"),
                _ => line,
            })
            .collect();
        let mut part = Part::critical("links", lines);
        part.heading = Some("Links:".to_string());
        parts.push(part);
    }
    parts.extend(paragraph_part(repo, snapshot, entry));

    let (sources, source_labels) = backlink_lines(repo, snapshot, entry);
    if !sources.is_empty() {
        parts.push(Part::optional("linked from", Some("Linked from:"), sources));
    }
    for link in &linked {
        if let Some(part) = section_part(snapshot, link) {
            parts.push(part);
        }
    }

    let mut components: Vec<String> = Vec::new();
    let mut add = |id: String| {
        if !components.contains(&id) {
            components.push(id);
        }
    };
    if entry.item.as_ref().is_some_and(|item| is_arch(item.item_type())) {
        add(label.clone());
    }
    for id in entry.item.iter().flat_map(|item| &item.fields.components) {
        add(id.clone());
    }
    for target in linked.iter().filter_map(|link| link.target) {
        if target.item.as_ref().is_some_and(|item| is_arch(item.item_type())) {
            add(snapshot.label(target));
        }
    }
    if !components.is_empty() {
        let lines = components.iter().flat_map(|id| entry_lines(repo, id)).collect();
        parts.push(Part::optional("entry points", Some("Entry points:"), lines));
    }

    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    for id in &components {
        let lookup = Lookup {
            component: Some(id.clone()),
            limit: Some(FINISHED_CANDIDATES),
            ..Lookup::default()
        };
        let Ok(found) = precedents(repo, &lookup) else {
            continue;
        };
        for hit in found.hits {
            if seen.insert(hit.id.clone()) {
                let words = snapshot
                    .resolve(&hit.id)
                    .map(|(task, _)| title_words(task).iter().map(|w| stem(w)).collect())
                    .unwrap_or_default();
                candidates.push((hit, words));
            }
        }
    }
    let finished: Vec<String> = by_words(&item_words(entry), candidates)
        .into_iter()
        .filter(|hit| !source_labels.contains(&hit.id))
        .take(PRECEDENTS_SHOWN_ITEM)
        .map(|hit| hit.line())
        .collect();
    if !finished.is_empty() {
        parts.push(Part::optional("finished tasks", Some("Finished tasks:"), finished));
    }
    Ok(Brief { task: label, parts })
}

/// The words of an item's title and description, stemmed, that say what it is about.
fn item_words(entry: &Entry) -> BTreeSet<String> {
    let Some(item) = entry.item.as_ref() else {
        return BTreeSet::new();
    };
    let text = format!(
        "{} {}",
        item.fields.title.as_deref().unwrap_or(""),
        item.fields.description.as_deref().unwrap_or("")
    );
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.chars().count() >= 4 && !STOP_WORDS.contains(&w.as_str()))
        .map(|w| stem(&w))
        .collect()
}

/// A plural without its `s`, so `violations` meets `violation`. Short words stay as they are.
pub(crate) fn stem(word: &str) -> String {
    match word.strip_suffix('s') {
        Some(root) if word.chars().count() >= 5 => root.to_string(),
        _ => word.to_string(),
    }
}

/// The finished tasks whose title shares a word with `words`, the most shared first.
fn by_words(words: &BTreeSet<String>, found: Vec<(Precedent, BTreeSet<String>)>) -> Vec<Precedent> {
    let mut kept: Vec<(usize, Precedent)> = Vec::new();
    for (mut hit, theirs) in found {
        let shared: Vec<&String> = words.intersection(&theirs).collect();
        if shared.is_empty() {
            continue;
        }
        let shown: Vec<&str> = shared.iter().take(3).map(|w| w.as_str()).collect();
        hit.matched.push(format!("words {}", shown.join(" ")));
        kept.push((shared.len(), hit));
    }
    kept.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    kept.into_iter().map(|(_, hit)| hit).collect()
}

/// `<label>  <title>  <status>` of one item.
fn item_line(label: &str, entry: &Entry) -> String {
    let fields = entry.item.as_ref().map(|item| &item.fields);
    format!(
        "{label}  {}  {}",
        fields.and_then(|f| f.title.as_deref()).unwrap_or(""),
        fields.and_then(|f| f.status.as_deref()).unwrap_or("")
    )
}

/// One line per item that links to `entry`, tasks first, each group in id order, and the labels.
fn backlink_lines(repo: &Repo, snapshot: &Snapshot, entry: &Entry) -> (Vec<String>, HashSet<String>) {
    let found = match repo.backlinks(entry.id.as_str(), None) {
        Ok(found) => found,
        Err(error) => return (vec![format!("not available: {}", one_line(&error))], HashSet::new()),
    };
    let mut seen = HashSet::new();
    let (mut tasks, mut rest) = (Vec::new(), Vec::new());
    for link in found {
        let Ok((source, _)) = snapshot.resolve(&link.id) else {
            continue;
        };
        if source.id == entry.id || !seen.insert(source.id.as_str().to_string()) {
            continue;
        }
        let label = snapshot.label(source);
        // A link from one paragraph names the paragraph, so the reader opens only that.
        let shown = match link.anchor.as_deref() {
            Some(anchor) if anchor.starts_with('^') => format!("{label}#{anchor}"),
            _ => label.clone(),
        };
        let line = item_line(&shown, source);
        if is_task(source) {
            tasks.push((label, line));
        } else {
            rest.push((label, line));
        }
    }
    tasks.append(&mut rest);
    let labels = tasks.iter().map(|(label, _)| label.clone()).collect();
    (tasks.into_iter().map(|(_, line)| line).collect(), labels)
}

/// One line per linked item: label, title and size; a link that resolves to nothing says so.
fn link_lines(snapshot: &Snapshot, linked: &[Linked]) -> Vec<String> {
    linked
        .iter()
        .map(|link| match link.target {
            Some(target) => {
                let body = target.item.as_ref().map_or("", |item| item.body.as_str());
                let title = target.item.as_ref().and_then(|item| item.fields.title.as_deref());
                format!(
                    "{}  {}  about {} tokens",
                    snapshot.label(target),
                    title.unwrap_or(""),
                    tokens(body)
                )
            }
            None => format!("{}  not found; run stone check", link.written),
        })
        .collect()
}

/// One item the task links to, with the anchor the link names.
struct Linked<'a> {
    /// The target as the link wrote it.
    written: String,
    anchor: Option<String>,
    target: Option<&'a Entry>,
}

/// The items the task links, in file order, one per target; the task itself is skipped.
fn linked_items<'a>(repo: &Repo, snapshot: &'a Snapshot, entry: &Entry) -> Vec<Linked<'a>> {
    let context = LinkContext::new(&repo.store.config);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for row in links_of(&context, entry, &[]) {
        if !LINK_KINDS.contains(&row.kind.as_str()) {
            continue;
        }
        let target = snapshot.resolve(&row.dst_item).ok().map(|(found, _)| found);
        if target.is_some_and(|found| found.id == entry.id) {
            continue;
        }
        let key = target.map_or_else(|| row.dst_item.clone(), |found| found.id.as_str().to_string());
        if seen.insert(key) {
            out.push(Linked {
                written: row.dst_item,
                anchor: row.dst_anchor,
                target,
            });
        }
    }
    out
}

/// The label line, then the three task sections whole, the paths and the dependencies.
fn task_lines(label: &str, entry: &Entry) -> Vec<String> {
    let Some(item) = &entry.item else {
        return vec![label.to_string()];
    };
    let mut lines = vec![format!(
        "{label}  {}  {}",
        item.fields.title.as_deref().unwrap_or(""),
        item.fields.status.as_deref().unwrap_or("")
    )];
    let found = sections(&item.body, item.body_line);
    for (at, (anchor, title)) in TASK_SECTIONS.iter().enumerate() {
        if at > 0 {
            lines.push(String::new());
        }
        match found.iter().find(|section| section.anchor == *anchor) {
            Some(section) => lines.extend(text_lines(section_text(&item.body, item.body_line, section))),
            None => lines.push(format!("(no ## {title} section)")),
        }
    }
    if !item.fields.paths.is_empty() {
        lines.push(format!("Paths: {}", item.fields.paths.join(", ")));
    }
    if !item.fields.depends_on.is_empty() {
        lines.push(format!("Depends on: {}", item.fields.depends_on.join(", ")));
    }
    lines
}

/// The code targets of the plan, read as the ready check reads them.
fn targets_part(repo: &Repo, item: &carvestone_core::Item) -> Option<Part> {
    let spans = plan_spans(&plan_lines(item));
    let marked: HashSet<&str> = spans.iter().filter(|s| s.marked).map(|s| s.text.as_str()).collect();
    let mut seen = HashSet::new();
    // One outline per file; `None` is a file whose outline failed.
    let mut outlines: HashMap<String, Option<Vec<OutlineEntry>>> = HashMap::new();
    let mut lines = Vec::new();
    for target in spans.iter().filter_map(|s| span_target(&s.text)) {
        if !seen.insert(target.clone()) {
            continue;
        }
        if marked.contains(target.as_str()) || marked.contains(path_of(&target)) {
            lines.push(format!("{target}  (new)"));
            continue;
        }
        lines.extend(target_line(repo, &mut outlines, &target));
    }
    if lines.is_empty() {
        return None;
    }
    let mut part = Part::critical("plan targets", lines);
    part.heading = Some("Plan targets:".to_string());
    Some(part)
}

/// One code target (`path` or `path#Symbol`) with the line range the outline gives it, or
/// `not found` / `ambiguous`. A file on disk that the code graph does not hold (a doc, a
/// manifest) is not judged, as the ready check does not judge it: `None`. A bare path that the
/// graph holds is printed as it is.
fn target_line(repo: &Repo, outlines: &mut HashMap<String, Option<Vec<OutlineEntry>>>, target: &str) -> Option<String> {
    let path = path_of(target).to_string();
    let found = outlines.entry(path.clone()).or_insert_with(|| {
        let query = CodeQuery {
            target: path.clone(),
            ..CodeQuery::default()
        };
        outline(repo, &query).ok().map(|found| found.entries)
    });
    let Some(entries) = found else {
        return (!repo.store.layout.root.join(&path).is_file()).then(|| format!("{target}  not found"));
    };
    let Some((_, symbol)) = target.split_once('#') else {
        return Some(target.to_string());
    };
    // A bare name must not pick the first of several entries; a `Type::method` target is
    // compared with the qualified name, which holds the type with the method.
    let mut matches: Vec<&OutlineEntry> = if symbol.contains("::") {
        let tail = format!("::{symbol}");
        entries
            .iter()
            .filter(|entry| entry.qname == symbol || entry.qname.ends_with(&tail))
            .collect()
    } else {
        entries.iter().filter(|entry| entry.name == symbol).collect()
    };
    matches.sort_by_key(|entry| entry.lines[0]);
    Some(match matches.as_slice() {
        [] => format!("{target}  not found"),
        [only] => format!("{target}  {}", range(only)),
        many => {
            let ranges: Vec<String> = many.iter().map(|entry| range(entry)).collect();
            format!("{target}  ambiguous, {} matches: {}", many.len(), ranges.join(", "))
        }
    })
}

/// The paragraphs of other items that link to the task, at most [`PARAGRAPH_SOURCES`], each as its
/// own part: `<label>#^id:` and the paragraph's text without its anchor comment.
/// A paragraph inside a section the brief already prints through `linked` is not printed again.
fn paragraph_sources(repo: &Repo, snapshot: &Snapshot, entry: &Entry, linked: &[Linked]) -> Vec<Part> {
    let found = repo.backlinks(entry.id.as_str(), None).unwrap_or_default();
    let mut seen = HashSet::new();
    let mut parts = Vec::new();
    for link in found {
        let Some(anchor) = link.anchor.filter(|anchor| anchor.starts_with('^')) else {
            continue;
        };
        if parts.len() == PARAGRAPH_SOURCES || !seen.insert((link.id.clone(), anchor.clone())) {
            continue;
        }
        let Ok((source, _)) = snapshot.resolve(&link.id) else {
            continue;
        };
        let (Some(item), Ok(section)) = (source.item.as_ref(), snapshot.find_section(source, &anchor)) else {
            continue;
        };
        let printed = linked
            .iter()
            .filter(|link| link.target.is_some_and(|target| target.id == source.id))
            .filter_map(|link| shown_section(snapshot, link))
            .any(|shown| shown.start_line <= section.start_line && section.end_line <= shown.end_line);
        if printed {
            continue;
        }
        let lines: Vec<String> = text_lines(section_text(&item.body, item.body_line, &section))
            .into_iter()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let name = format!("{}#{anchor}", snapshot.label(source));
        parts.push(Part::optional(&name, Some(&format!("{name}:")), lines));
    }
    parts
}

/// One line per anchored paragraph of the item: `<label>#^id  <first words>: <targets>`, then one
/// indented line per code target with its range (see [`target_line`]). None without anchors.
fn paragraph_part(repo: &Repo, snapshot: &Snapshot, entry: &Entry) -> Option<Part> {
    let item = entry.item.as_ref()?;
    let label = snapshot.label(entry);
    let mut outlines = HashMap::new();
    let mut lines = Vec::new();
    for para in paragraphs(&item.body, item.body_line) {
        let Some(anchor) = para.anchor.filter(|anchor| !anchor.targets.is_empty()) else {
            continue;
        };
        lines.push(format!(
            "{label}#{}  {}  links {}",
            anchor.anchor,
            para.title,
            anchor.targets.join(", ")
        ));
        for code in anchor.targets.iter().filter_map(|target| target.strip_prefix("code:")) {
            lines.extend(target_line(repo, &mut outlines, code).map(|line| format!("  {line}")));
        }
    }
    if lines.is_empty() {
        return None;
    }
    let mut part = Part::critical("paragraph links", lines);
    part.heading = Some("Paragraph links:".to_string());
    Some(part)
}

fn range(entry: &OutlineEntry) -> String {
    if entry.lines[0] == entry.lines[1] {
        format!("L{}", entry.lines[0])
    } else {
        format!("L{}-{}", entry.lines[0], entry.lines[1])
    }
}

/// The lines of a text, each without its anchor comment.
fn text_lines(text: &str) -> Vec<String> {
    text.trim_end().lines().map(strip_anchors).collect()
}

/// The ladder as parts. Feature, spec and work rungs stay in the critical part, each line cut to
/// `NEAR_LINE_CHARS`; the business and product rungs, which sit far from the task, keep one header
/// line and one short line of purpose there, and the rest of their purpose goes to an optional part.
fn ladder_parts(rungs: &[ladder::Rung]) -> Vec<Part> {
    let far = |rung: &ladder::Rung| rung.kind <= ladder::RungKind::Product;
    let short: Vec<ladder::Rung> = rungs
        .iter()
        .map(|rung| {
            let mut rung = rung.clone();
            if far(&rung) {
                let first = rung.lines.iter().find(|line| !line.trim_start().starts_with('#'));
                rung.lines = first.map(|line| short_line(line, FAR_LINE_CHARS)).into_iter().collect();
            } else {
                rung.lines = without_headings(&rung.lines)
                    .iter()
                    .map(|line| short_line(line, NEAR_LINE_CHARS))
                    .collect();
            }
            rung
        })
        .collect();
    let mut parts = Vec::new();
    if !short.is_empty() {
        let mut part = Part::critical("ladder", ladder::lines(&short));
        part.heading = Some("Ladder:".to_string());
        parts.push(part);
    }
    // The rest of the far rungs' purpose, without headings (a cut must never leave one alone) and
    // without the line the critical part already shows whole.
    let mut rest = Vec::new();
    for rung in rungs.iter().filter(|rung| far(rung)) {
        let mut text = without_headings(&rung.lines);
        if text.first().is_some_and(|line| line.chars().count() <= FAR_LINE_CHARS) {
            text.remove(0);
        }
        if !text.is_empty() {
            let (first, others) = text.split_first().expect("not empty");
            rest.push(format!("{} {}: {first}", rung.kind.as_str(), rung.id));
            rest.extend(others.iter().map(|line| format!("  {line}")));
        }
    }
    if !rest.is_empty() {
        parts.push(Part::optional("ladder purpose", Some("Ladder purpose:"), rest));
    }
    parts
}

/// The lines that are not markdown headings.
fn without_headings(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|line| !line.trim_start().starts_with('#'))
        .cloned()
        .collect()
}

/// A purpose line cut to about `limit` characters at a word end.
fn short_line(line: &str, limit: usize) -> String {
    if line.chars().count() <= limit {
        return line.to_string();
    }
    let cut: String = line.chars().take(limit).collect();
    let end = cut.rfind(' ').unwrap_or(cut.len());
    format!("{}...", cut[..end].trim_end_matches([',', ';', ':', '.']))
}

/// The section [`section_part`] prints for a link, when it prints one.
fn shown_section(snapshot: &Snapshot, link: &Linked) -> Option<Section> {
    let target = link.target?;
    let item = target.item.as_ref()?;
    match &link.anchor {
        Some(anchor) => snapshot.find_section(target, anchor).ok(),
        None if item.item_type() == Some(ItemType::Decision) => snapshot.find_section(target, "decision").ok(),
        None => None,
    }
}

/// The text of the section a link names. A link without an anchor gives the `decision` section of a
/// decision and the purpose of any other item (see [`ladder::purpose`]), under the bare label.
fn section_part(snapshot: &Snapshot, link: &Linked) -> Option<Part> {
    let target = link.target?;
    let item = target.item.as_ref()?;
    let section: Section = match &link.anchor {
        Some(anchor) => snapshot.find_section(target, anchor).ok()?,
        None if item.item_type() == Some(ItemType::Decision) => snapshot.find_section(target, "decision").ok()?,
        None => {
            let label = snapshot.label(target);
            let lines = without_headings(&ladder::purpose(item, &label));
            return (!lines.is_empty()).then(|| Part::optional(&label, Some(&format!("{label}:")), lines));
        }
    };
    let name = format!("{}#{}", snapshot.label(target), section.anchor);
    let lines: Vec<String> = text_lines(section_text(&item.body, item.body_line, &section))
        .split_off(1)
        .into_iter()
        .filter(|line| !line.trim().is_empty())
        .collect();
    Some(Part::optional(&name, Some(&format!("{name}:")), lines))
}

/// The entry rows of one component; a failed lookup becomes a line, never an error.
fn entry_lines(repo: &Repo, id: &str) -> Vec<String> {
    let query = CodeQuery {
        target: id.to_string(),
        limit: ENTRIES_PER_COMPONENT,
        ..CodeQuery::default()
    };
    match entries(repo, &query) {
        Ok(found) => {
            let rows: Vec<String> = found
                .groups
                .iter()
                .flat_map(|group| group.entries.iter().map(|row| row.line()))
                .collect();
            if rows.is_empty() {
                vec![format!("{id}: none found")]
            } else {
                rows
            }
        }
        Err(error) => vec![format!("{id}: not available: {}", one_line(&error))],
    }
}

fn outline_part(repo: &Repo, path: &str) -> Part {
    let name = format!("outline {path}");
    let query = CodeQuery {
        target: path.to_string(),
        ..CodeQuery::default()
    };
    match outline(repo, &query) {
        Ok(found) if found.entries.is_empty() => Part::optional(&name, None, vec![format!("{path}: declares nothing")]),
        Ok(found) => Part::optional(
            &name,
            Some(path),
            found.entries.iter().map(|entry| entry.line()).collect(),
        ),
        Err(error) => Part::optional(&name, None, vec![format!("{path}: no outline: {}", one_line(&error))]),
    }
}

fn precedents_part(repo: &Repo, label: &str) -> Option<Part> {
    let lookup = Lookup {
        task: Some(label.to_string()),
        limit: Some(PRECEDENTS_SHOWN),
        ..Lookup::default()
    };
    let lines = match precedents(repo, &lookup) {
        Ok(found) if found.hits.is_empty() => return None,
        Ok(found) => found.hits.iter().map(|hit| hit.line()).collect(),
        Err(error) => vec![format!("not available: {}", one_line(&error))],
    };
    // Critical: the budget goes to the optional outlines only after this small reserve.
    let mut part = Part::critical("precedents", lines);
    part.heading = Some("Precedents:".to_string());
    Some(part)
}

/// An error on one line, so a cut by lines never splits it.
fn one_line(error: &EngineError) -> String {
    error.to_string().split_whitespace().collect::<Vec<_>>().join(" ")
}
