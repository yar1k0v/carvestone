//! `stone context`: the start of a discussion. One question or one item id in, the route map out,
//! top first: business, product, feature, spec, architecture, decisions, work and code, with the
//! levels that have nothing and the next commands.
//!
//! A question never loses what search finds: its backbone is search's own top hits, in search
//! order, each on its rung. On top come a few lines from the best feature (the feature hit first,
//! else the feature at least two hits point to): the product and business above it and up to three
//! of its components and decisions, each only when it is not there yet. A level whose only line
//! would share no word with the question stays a gap. An id starts from that item: the ladder above it and one hop down from its feature,
//! ranked as one list. CLI and MCP only render the [`Answer`] with [`crate::answer::render`].

use std::collections::{BTreeMap, HashSet};

use carvestone_core::{DocKind, Item, ItemType};
use carvestone_store::Entry;

use crate::answer::{Answer, Level, PathItem};
use crate::code::CodeQuery;
use crate::code_entries;
use crate::create::today;
use crate::ladder::{self, RungKind};
use crate::links::{LinkContext, LinkRow, links_of, paragraph_links};
use crate::repo::{EngineError, Repo};
use crate::resolve::Snapshot;
use crate::search::{SearchQuery, content_words, search, words_of};

/// Search hits read for a question, so hits without a rung can be skipped.
pub const SEARCH_LIMIT: usize = 40;
/// For an id, a rung above the item scores this share of the item's score.
pub const UP_FACTOR: f64 = 0.5;
/// An item one hop down from the anchor feature scores this share of the anchor's score.
pub const DOWN_FACTOR: f64 = 0.5;
/// Search hits on a rung a question's backbone takes, as many as search's own top ten.
pub const BACKBONE: usize = 10;
/// Components and decisions of the feature a question's answer may add to the backbone.
pub const EXTRAS: usize = 3;
/// Most path items a question's answer holds: as many as the default render prints, so an added
/// line never pushes a backbone item out of view.
const PATH_ITEMS: usize = crate::answer::PATH_CAP_DEFAULT;
/// Items each level keeps for an id.
pub const PER_RUNG: usize = 3;
/// Code entry points taken from the anchor's components.
pub const ENTRY_POINTS: usize = 3;
/// Most characters of a one-line purpose.
const PURPOSE_CHARS: usize = 120;
/// The link kinds that lead from the anchor feature to its decisions.
const DECISION_KINDS: [&str; 3] = ["links", "wikilink", "md"];
/// Paragraph link targets a question's answer may add after the feature's extras.
pub const PARA_LINKS: usize = 3;
/// The line that tells a reader how to open any node of the map.
const OPEN_RULE: &str =
    "Open any item with `stone get <id>` (one section: `stone get <id>#<section>`), a task with `stone brief <id>`.";

/// One item that may go on the path. A store item has its entry, a code item its purpose.
struct Candidate<'a> {
    level: Level,
    label: String,
    score: f64,
    entry: Option<&'a Entry>,
    code: Option<String>,
}

/// The candidates by entry id (a code item by its code id); adding one that is there adds to its score.
#[derive(Default)]
struct Candidates<'a>(BTreeMap<String, Candidate<'a>>);

impl<'a> Candidates<'a> {
    /// Adds a store item; one without a level is left out. True when it has a level.
    fn add_entry(&mut self, snapshot: &Snapshot, entry: &'a Entry, score: f64) -> bool {
        let Some(level) = entry.item.as_ref().and_then(item_level) else {
            return false;
        };
        self.0
            .entry(entry.id.as_str().to_string())
            .and_modify(|c| c.score += score)
            .or_insert_with(|| Candidate {
                level,
                label: snapshot.label(entry),
                score,
                entry: Some(entry),
                code: None,
            });
        true
    }

    fn add_code(&mut self, id: String, purpose: String, score: f64) {
        self.0
            .entry(id.clone())
            .and_modify(|c| c.score += score)
            .or_insert_with(|| Candidate {
                level: Level::Code,
                label: id,
                score,
                entry: None,
                code: Some(purpose),
            });
    }

    /// Store candidates, best first (score desc, id asc).
    fn ranked(&self) -> Vec<(&String, &Candidate<'a>)> {
        let mut all: Vec<_> = self.0.iter().collect();
        all.sort_by(|(a_id, a), (b_id, b)| b.score.total_cmp(&a.score).then_with(|| a_id.cmp(b_id)));
        all
    }
}

/// The answer level of a ladder rung; the two enums order decision and arch differently.
fn level_of(kind: RungKind) -> Level {
    match kind {
        RungKind::Business => Level::Business,
        RungKind::Product => Level::Product,
        RungKind::Feature => Level::Feature,
        RungKind::Spec => Level::Spec,
        RungKind::Decision => Level::Decision,
        RungKind::Arch => Level::Arch,
        RungKind::Work => Level::Work,
        RungKind::Code => Level::Code,
    }
}

/// The level an item shows on. A plain document (a doc with no known `level`, see ADR-24) shows as a
/// spec, so a question that matches it still reaches it; a reference has none.
fn item_level(item: &Item) -> Option<Level> {
    match ladder::rung_of(item) {
        Some(kind) => Some(level_of(kind)),
        None if item.item_type() == Some(ItemType::Document) && item.doc_kind() == Some(DocKind::Doc) => {
            Some(Level::Spec)
        }
        None => None,
    }
}

/// The route map for a question or an item id. An id starts from that item and runs no search;
/// anything else is searched, and an empty question is [`EngineError::EmptyQuery`].
pub fn context(repo: &Repo, input: &str) -> Result<Answer, EngineError> {
    let snapshot = repo.snapshot()?;
    if let Ok((entry, _)) = snapshot.resolve(input.trim()) {
        return Ok(from_item(repo, &snapshot, input, entry));
    }
    from_question(repo, &snapshot, input)
}

/// A question: search's own top hits in search order, each on its rung, then a few lines from the
/// best feature (see [`add_extras`]). Levels with neither are the gaps the renderer prints.
fn from_question(repo: &Repo, snapshot: &Snapshot, input: &str) -> Result<Answer, EngineError> {
    let result = search(
        repo,
        &SearchQuery {
            text: input.to_string(),
            limit: SEARCH_LIMIT,
            budget: None,
            ..SearchQuery::default()
        },
    )?;

    // The backbone: distinct hits that sit on a rung, best first.
    let mut seen: HashSet<String> = HashSet::new();
    let mut path: Vec<(PathItem, Option<&Entry>)> = Vec::new();
    for hit in &result.hits {
        if path.len() == BACKBONE {
            break;
        }
        if hit.kind == "symbol" {
            let id = format!("{}#{}", hit.path.replace('\\', "/"), hit.id);
            if seen.insert(id.clone()) {
                path.push((code_item(id, hit.snippet.clone()), None));
            }
            continue;
        }
        let Ok((entry, _)) = snapshot.resolve(&hit.id) else {
            continue;
        };
        if seen.insert(entry.id.as_str().to_string())
            && let Some(item) = store_item(snapshot, entry)
        {
            path.push((item, Some(entry)));
        }
    }

    // The feature: the best feature hit, else the one most backbone items point to.
    let anchor = feature_of(snapshot, &path);
    if let Some(feature) = anchor {
        add_extras(repo, snapshot, feature, &question_words(input), &mut seen, &mut path);
    }
    add_paragraph_targets(repo, snapshot, &mut seen, &mut path);

    let found = path.len();
    Ok(answer(repo, snapshot, input, anchor, path, found))
}

/// The lines a question's answer adds from its feature, after the backbone and within
/// [`PATH_ITEMS`]: the product and business above the feature, one line each, then at most
/// [`EXTRAS`] of its components and decisions. Each only when it is not on the path yet. A line
/// that would be the only one of its level must share a word with the question, so a level with
/// nothing real stays a gap.
fn add_extras<'a>(
    repo: &Repo,
    snapshot: &'a Snapshot,
    feature: &'a Entry,
    words: &HashSet<String>,
    seen: &mut HashSet<String>,
    path: &mut Vec<(PathItem, Option<&'a Entry>)>,
) {
    let above: Vec<&Entry> = ladder::up_from(repo, snapshot, feature)
        .iter()
        .filter(|rung| matches!(rung.kind, RungKind::Product | RungKind::Business))
        .filter_map(|rung| snapshot.resolve(&rung.id).ok().map(|(entry, _)| entry))
        .collect();
    let mut below: Vec<&Entry> = Vec::new();
    if let Some(item) = &feature.item {
        below.extend(
            item.fields
                .components
                .iter()
                .filter_map(|id| snapshot.resolve(id).ok().map(|(entry, _)| entry))
                .filter(|entry| entry.item.as_ref().and_then(ladder::rung_of) == Some(RungKind::Arch)),
        );
        let context = LinkContext::new(&repo.store.config);
        below.extend(
            links_of(&context, feature, &[])
                .iter()
                // A paragraph's link to a decision counts here too; `down` adds those itself.
                .filter(|row| DECISION_KINDS.contains(&row.kind.as_str()) || row.kind == "paragraph")
                .filter_map(|row| snapshot.resolve(&row.dst_item).ok().map(|(entry, _)| entry))
                .filter(|entry| entry.item.as_ref().and_then(ladder::rung_of) == Some(RungKind::Decision)),
        );
    }
    let mut below_added = 0;
    let candidates = above
        .into_iter()
        .map(|entry| (entry, true))
        .chain(below.into_iter().map(|entry| (entry, false)));
    for (entry, is_ladder) in candidates {
        if path.len() >= PATH_ITEMS {
            break;
        }
        if (!is_ladder && below_added == EXTRAS) || seen.contains(entry.id.as_str()) {
            continue;
        }
        let Some(item) = store_item(snapshot, entry) else {
            continue;
        };
        let alone = path.iter().all(|(kept, _)| kept.level != item.level);
        let overlaps = entry
            .item
            .as_ref()
            .is_some_and(|stored| !stems(&shown_text(stored, &item)).is_disjoint(words));
        if alone && !overlaps {
            continue;
        }
        seen.insert(entry.id.as_str().to_string());
        path.push((item, Some(entry)));
        if !is_ladder {
            below_added += 1;
        }
    }
}

/// The targets of the anchored paragraphs of the path's store items, in path order, at most
/// [`PARA_LINKS`] and within [`PATH_ITEMS`]; one already on the path is skipped. A paragraph link
/// was written on purpose, so it needs no word shared with the question.
fn add_paragraph_targets<'a>(
    repo: &Repo,
    snapshot: &'a Snapshot,
    seen: &mut HashSet<String>,
    path: &mut Vec<(PathItem, Option<&'a Entry>)>,
) {
    let context = LinkContext::new(&repo.store.config);
    let sources: Vec<&'a Entry> = path.iter().filter_map(|(_, entry)| *entry).collect();
    let mut added = 0;
    for source in sources {
        let label = snapshot.label(source);
        for row in paragraph_links(&context, source) {
            if added == PARA_LINKS || path.len() >= PATH_ITEMS {
                return;
            }
            let next = match paragraph_target(snapshot, &row) {
                Some(Target::Code(id)) => seen
                    .insert(id.clone())
                    .then(|| (code_item(id, format!("linked from {label}#{}", row.src_anchor)), None)),
                Some(Target::Item(entry)) => store_item(snapshot, entry)
                    .filter(|_| seen.insert(entry.id.as_str().to_string()))
                    .map(|item| (item, Some(entry))),
                None => None,
            };
            if let Some(next) = next {
                path.push(next);
                added += 1;
            }
        }
    }
}

/// Where one paragraph link row leads.
enum Target<'a> {
    Item(&'a Entry),
    /// A code id as the path shows it: `path` or `path#Symbol`.
    Code(String),
}

/// The target of a paragraph link row; none for one that resolves to nothing.
fn paragraph_target<'a>(snapshot: &'a Snapshot, row: &LinkRow) -> Option<Target<'a>> {
    match row.dst_item.strip_prefix("code:") {
        Some(code) => Some(Target::Code(code.to_string())),
        None => snapshot
            .resolve(&row.dst_item)
            .ok()
            .map(|(entry, _)| Target::Item(entry)),
    }
}

/// Adds the paragraph link targets of `source` to the candidates, each scoring `score`.
fn add_paragraph_found<'a>(
    repo: &Repo,
    snapshot: &'a Snapshot,
    source: &Entry,
    score: f64,
    found: &mut Candidates<'a>,
) {
    let context = LinkContext::new(&repo.store.config);
    let label = snapshot.label(source);
    for row in paragraph_links(&context, source) {
        match paragraph_target(snapshot, &row) {
            Some(Target::Code(id)) => found.add_code(id, format!("linked from {label}#{}", row.src_anchor), score),
            Some(Target::Item(entry)) if entry.id != source.id => {
                found.add_entry(snapshot, entry, score);
            }
            _ => {}
        }
    }
}

/// An id: the item, the ladder above it and one hop down from its feature, ranked as one list.
fn from_item<'a>(repo: &Repo, snapshot: &'a Snapshot, input: &str, entry: &'a Entry) -> Answer {
    let mut found = Candidates::default();
    found.add_entry(snapshot, entry, 1.0);
    for rung in ladder::up_from(repo, snapshot, entry) {
        if let Ok((above, _)) = snapshot.resolve(&rung.id) {
            found.add_entry(snapshot, above, UP_FACTOR);
        }
    }
    let anchor = found
        .ranked()
        .into_iter()
        .find(|(_, c)| c.level == Level::Feature)
        .and_then(|(_, c)| c.entry.map(|entry| (entry, c.score)));
    if let Some((feature, score)) = anchor {
        down(repo, snapshot, feature, score * DOWN_FACTOR, &mut found);
    }
    // The item's own paragraph links are one hop down from it; the feature's come with `down`.
    if anchor.is_none_or(|(feature, _)| feature.id != entry.id) {
        add_paragraph_found(repo, snapshot, entry, DOWN_FACTOR, &mut found);
    }
    let count = found.0.len();
    let path = pick(found);
    answer(repo, snapshot, input, anchor.map(|(entry, _)| entry), path, count)
}

/// The best feature for a backbone: the first feature on it (the best own search hit), else the
/// feature most of its items point to through their `feature` field or by being one of its
/// components, at least two of them; on a tie the one pointed to first. Never a climb from one hit.
fn feature_of<'a>(snapshot: &'a Snapshot, path: &[(PathItem, Option<&'a Entry>)]) -> Option<&'a Entry> {
    if let Some((_, Some(entry))) = path.iter().find(|(item, _)| item.level == Level::Feature) {
        return Some(entry);
    }
    let features: Vec<&Entry> = snapshot
        .entries
        .iter()
        .filter(|entry| entry.item.as_ref().and_then(ladder::rung_of) == Some(RungKind::Feature))
        .collect();
    let mut best: Option<(&Entry, usize, usize)> = None;
    for feature in features {
        let Some(fields) = feature.item.as_ref().map(|item| &item.fields) else {
            continue;
        };
        let owns = |entry: &Entry| {
            fields
                .components
                .iter()
                .any(|c| snapshot.resolve(c).is_ok_and(|(e, _)| e.id == entry.id))
        };
        let points = |entry: &Entry| {
            entry.item.as_ref().is_some_and(|item| {
                item.fields
                    .feature
                    .as_deref()
                    .is_some_and(|f| snapshot.resolve(f).is_ok_and(|(e, _)| e.id == feature.id))
            }) || owns(entry)
        };
        let ranks: Vec<usize> = path
            .iter()
            .enumerate()
            .filter(|(_, (_, entry))| entry.is_some_and(points))
            .map(|(rank, _)| rank)
            .collect();
        // One hit is not enough to climb from.
        if ranks.len() < 2 {
            continue;
        }
        let Some(first) = ranks.first().copied() else {
            continue;
        };
        if best.is_none_or(|(_, count, at)| ranks.len() > count || (ranks.len() == count && first < at)) {
            best = Some((feature, ranks.len(), first));
        }
    }
    best.map(|(feature, _, _)| feature)
}

/// The answer around a finished path: rules, Next and the rest.
fn answer(
    repo: &Repo,
    snapshot: &Snapshot,
    input: &str,
    anchor: Option<&Entry>,
    path: Vec<(PathItem, Option<&Entry>)>,
    found: usize,
) -> Answer {
    let mut next = Vec::new();
    match anchor {
        Some(entry) => {
            let label = snapshot.label(entry);
            next.push(if snapshot.find_section(entry, "why").is_ok() {
                format!("stone get {label}#why")
            } else {
                format!("stone get {label}")
            });
        }
        None => {
            if let Some((item, _)) = path.iter().find(|(_, entry)| entry.is_some()) {
                next.push(format!("stone get {}", item.id));
            }
        }
    }
    let is_task = |entry: &Option<&Entry>| {
        entry
            .and_then(|entry| entry.item.as_ref())
            .is_some_and(|item| item.item_type() == Some(ItemType::Task))
    };
    if let Some((item, _)) = path.iter().find(|(_, entry)| is_task(entry)) {
        next.push(format!("stone brief {}", item.id));
    }
    Answer {
        command: "context".into(),
        question: input.to_string(),
        store: repo.store.config.project.clone(),
        date: today(),
        found,
        rules: vec![OPEN_RULE.to_string()],
        path: path.into_iter().map(|(item, _)| item).collect(),
        memory: Vec::new(),
        episodes: Vec::new(),
        gaps: Vec::new(),
        next,
    }
}

/// The question's content words, stemmed.
fn question_words(question: &str) -> HashSet<String> {
    content_words(&words_of(question))
        .iter()
        .map(|word| stem(word))
        .collect()
}

/// What a reader sees of an item on the path: its title, description, one-line purpose and excerpt.
fn shown_text(item: &Item, shown: &PathItem) -> String {
    format!(
        "{} {} {} {}",
        item.fields.title.as_deref().unwrap_or_default(),
        item.fields.description.as_deref().unwrap_or_default(),
        shown.purpose,
        shown.excerpt.join(" ")
    )
}

fn stems(text: &str) -> HashSet<String> {
    words_of(text).iter().map(|word| stem(word)).collect()
}

/// Lowercase, with a plural ending dropped, so "tables" matches "table".
fn stem(word: &str) -> String {
    let word = word.to_lowercase();
    if let Some(base) = word.strip_suffix("ies").filter(|base| base.len() >= 2) {
        return format!("{base}y");
    }
    match word.strip_suffix('s') {
        Some(base) if base.len() >= 3 && !base.ends_with('s') => base.to_string(),
        _ => word,
    }
}

/// The anchor's components, the decisions it links to, its open plans, milestones and tasks, and
/// up to [`ENTRY_POINTS`] code entry points of its components, each scoring `score`.
fn down<'a>(repo: &Repo, snapshot: &'a Snapshot, anchor: &'a Entry, score: f64, found: &mut Candidates<'a>) {
    let Some(item) = &anchor.item else { return };
    let mut components: Vec<(String, String)> = Vec::new();
    for component in &item.fields.components {
        let Ok((entry, _)) = snapshot.resolve(component) else {
            continue;
        };
        if entry.item.as_ref().and_then(ladder::rung_of) == Some(RungKind::Arch) {
            found.add_entry(snapshot, entry, score);
            components.push((component.clone(), snapshot.label(entry)));
        }
    }

    let context = LinkContext::new(&repo.store.config);
    for row in links_of(&context, anchor, &[]) {
        if !DECISION_KINDS.contains(&row.kind.as_str()) {
            continue;
        }
        if let Ok((entry, _)) = snapshot.resolve(&row.dst_item)
            && entry.item.as_ref().and_then(ladder::rung_of) == Some(RungKind::Decision)
        {
            found.add_entry(snapshot, entry, score);
        }
    }
    add_paragraph_found(repo, snapshot, anchor, score, found);

    for backlink in repo.backlinks(anchor.id.as_str(), None).unwrap_or_default() {
        if backlink.kind != "feature" {
            continue;
        }
        let Ok((entry, _)) = snapshot.resolve(&backlink.id) else {
            continue;
        };
        let open = entry.item.as_ref().is_some_and(|item| {
            (item.doc_kind() == Some(DocKind::Plan)
                || matches!(item.item_type(), Some(ItemType::Milestone | ItemType::Task)))
                && !matches!(item.fields.status.as_deref(), Some("done" | "archived"))
        });
        if open {
            found.add_entry(snapshot, entry, score);
        }
    }

    let mut room = ENTRY_POINTS;
    for (component, label) in components {
        if room == 0 {
            break;
        }
        let query = CodeQuery {
            target: component,
            limit: ENTRY_POINTS,
            ..CodeQuery::default()
        };
        let Ok(entries) = code_entries::entries(repo, &query) else {
            continue;
        };
        for row in entries.groups.iter().flat_map(|group| &group.entries).take(room) {
            let what = format!("{} {}", row.kind, row.detail);
            found.add_code(row.target.clone(), format!("{}, entry of {label}", what.trim()), score);
            room -= 1;
        }
    }
}

/// The path line of a store item on its rung; none for an item without a level.
fn store_item(snapshot: &Snapshot, entry: &Entry) -> Option<PathItem> {
    let item = entry.item.as_ref()?;
    let level = item_level(item)?;
    let label = snapshot.label(entry);
    Some(PathItem {
        level,
        purpose: one_line(item, &label),
        status: item.fields.status.clone(),
        excerpt: ladder::purpose(item, &label),
        outline: Vec::new(),
        id: label,
    })
}

fn code_item(id: String, purpose: String) -> PathItem {
    PathItem {
        level: Level::Code,
        id,
        purpose,
        status: None,
        excerpt: Vec::new(),
        outline: Vec::new(),
    }
}

/// The best [`PER_RUNG`] of each level, in rank order (score desc, then level, then id), each
/// with its entry.
fn pick(found: Candidates<'_>) -> Vec<(PathItem, Option<&Entry>)> {
    let mut all: Vec<(String, Candidate<'_>)> = found.0.into_iter().collect();
    all.sort_by(|(a_id, a), (b_id, b)| b.score.total_cmp(&a.score).then_with(|| a_id.cmp(b_id)));
    let mut kept: Vec<(String, Candidate<'_>)> = Vec::new();
    for (id, candidate) in all {
        if kept.iter().filter(|(_, c)| c.level == candidate.level).count() < PER_RUNG {
            kept.push((id, candidate));
        }
    }
    kept.sort_by(|(a_id, a), (b_id, b)| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.level.cmp(&b.level))
            .then_with(|| a_id.cmp(b_id))
    });
    kept.into_iter()
        .map(|(_, c)| {
            let item = c.entry.and_then(|entry| entry.item.as_ref());
            let path_item = match (item, c.code) {
                (Some(item), _) => PathItem {
                    level: c.level,
                    purpose: one_line(item, &c.label),
                    status: item.fields.status.clone(),
                    excerpt: ladder::purpose(item, &c.label),
                    outline: Vec::new(),
                    id: c.label,
                },
                (None, purpose) => PathItem {
                    level: c.level,
                    id: c.label,
                    purpose: purpose.unwrap_or_default(),
                    status: None,
                    excerpt: Vec::new(),
                    outline: Vec::new(),
                },
            };
            (path_item, c.entry)
        })
        .collect()
}

/// The item's description, else the first line of its purpose that is not a heading, else its
/// title; cut to [`PURPOSE_CHARS`] at a word boundary.
fn one_line(item: &Item, label: &str) -> String {
    let text = item
        .fields
        .description
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| text.lines().next().unwrap_or_default().to_string())
        .or_else(|| {
            ladder::purpose(item, label)
                .into_iter()
                .find(|line| !line.trim_start().starts_with('#') && !line.starts_with("(more: ") && !is_date_note(line))
                .map(|line| {
                    let line = line.trim();
                    // A list item reads as a sentence without its bullet.
                    line.strip_prefix("- ")
                        .or_else(|| line.strip_prefix("* "))
                        .unwrap_or(line)
                        .to_string()
                })
        })
        .or_else(|| item.fields.title.clone())
        .unwrap_or_default();
    cut(&text)
}

/// A short line that only records when something happened, such as "The owner confirmed each
/// line on 2026-11-11.": it says nothing about what the item is for.
fn is_date_note(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let dated = words.last().is_some_and(|last| {
        let date = last.trim_end_matches(['.', ')']);
        date.len() == 10
            && date.as_bytes()[4] == b'-'
            && date.as_bytes()[7] == b'-'
            && date.chars().filter(char::is_ascii_digit).count() == 8
    });
    dated && words.len() <= 12
}

fn cut(text: &str) -> String {
    if text.chars().count() <= PURPOSE_CHARS {
        return text.to_string();
    }
    let head: String = text.chars().take(PURPOSE_CHARS - 3).collect();
    let head = match head.rfind(' ') {
        Some(at) if at > 0 => &head[..at],
        _ => head.as_str(),
    };
    format!("{}...", head.trim_end())
}
