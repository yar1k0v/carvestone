//! The ladder: the chain of items above a task, from the business down to the work, and the short
//! purpose text of each rung.
//!
//! `stone brief` prints it for a task now; `stone context` (CS-296) and `stone map --tree` (CS-297)
//! reuse [`up`], [`purpose`] and [`lines`]. Rungs run top first: business, product, feature, spec,
//! decision, arch, work, code. [`up`] collects business, product, feature, spec and work rungs only;
//! decisions, architecture items and code are for the callers that ask for them.

use std::collections::{HashSet, VecDeque};

use carvestone_core::{Item, ItemType, section_text, sections};
use carvestone_store::Entry;
use serde::Serialize;

use crate::links::{LinkContext, links_of};
use crate::repo::{EngineError, Repo};
use crate::resolve::Snapshot;
use crate::tiers::tokens;

/// Tokens the purpose text of one rung may take, not counting the line that points to the rest.
pub const RUNG_TOKENS: usize = 120;

/// The relation kinds that always lead one rung up (or to the work that serves it).
const CLIMB_KINDS: [&str; 3] = ["feature", "plan", "milestone"];
/// The link kinds that lead up only to a business, product, feature or spec item above the current one.
const LOOSE_KINDS: [&str; 3] = ["links", "wikilink", "md"];

/// One step of the ladder, top first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RungKind {
    Business,
    Product,
    Feature,
    Spec,
    Decision,
    Arch,
    Work,
    /// For context (CS-296); [`up`] never makes it.
    Code,
}

impl RungKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RungKind::Business => "business",
            RungKind::Product => "product",
            RungKind::Feature => "feature",
            RungKind::Spec => "spec",
            RungKind::Decision => "decision",
            RungKind::Arch => "arch",
            RungKind::Work => "work",
            RungKind::Code => "code",
        }
    }
}

/// One item on the ladder with its purpose text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rung {
    pub kind: RungKind,
    /// The label of the item in the snapshot, such as `docs/feature` or `M-2`.
    pub id: String,
    pub title: String,
    /// The purpose text of the item, see [`purpose`].
    pub lines: Vec<String>,
}

/// The rung an item sits on; `None` for a doc without a known level and for a reference.
pub fn rung_of(item: &Item) -> Option<RungKind> {
    match item.item_type()? {
        ItemType::Doc => match item.fields.level.as_deref() {
            Some("business") => Some(RungKind::Business),
            Some("product") => Some(RungKind::Product),
            Some("feature") => Some(RungKind::Feature),
            Some("spec") => Some(RungKind::Spec),
            Some("hld" | "lld") => Some(RungKind::Arch),
            _ => None,
        },
        ItemType::Plan => Some(RungKind::Spec),
        ItemType::Decision => Some(RungKind::Decision),
        ItemType::System | ItemType::Container | ItemType::Component => Some(RungKind::Arch),
        ItemType::Task | ItemType::Milestone => Some(RungKind::Work),
        ItemType::Reference => None,
    }
}

/// Why an item exists, in a few lines: the sections that say it, each with its heading line, blank
/// lines dropped. An item without those sections gives its description, its lead text and its first
/// level-2 section instead. The text is cut by whole lines at [`RUNG_TOKENS`], and a cut ends with a
/// line that names `stone get <label>`. Nothing found gives no lines.
pub fn purpose(item: &Item, label: &str) -> Vec<String> {
    let found = sections(&item.body, item.body_line);
    let anchors: &[&str] = match item.item_type() {
        Some(ItemType::Doc) => &["why"],
        Some(ItemType::Plan) => &["goal", "users-and-scenarios"],
        Some(ItemType::Milestone) => &["goal"],
        Some(ItemType::System | ItemType::Container | ItemType::Component) => &["responsibilities", "uses"],
        Some(ItemType::Decision) => &["decision"],
        Some(ItemType::Task) => &["description"],
        _ => &[],
    };
    let text = |anchor: &str| {
        found
            .iter()
            .find(|section| section.anchor == anchor)
            .map(|section| section_text(&item.body, item.body_line, section))
    };
    let mut lines: Vec<String> = anchors
        .iter()
        .filter_map(|anchor| text(anchor))
        .flat_map(non_blank)
        .collect();
    if lines.is_empty() {
        lines.extend(item.fields.description.iter().flat_map(|text| non_blank(text)));
        let lead_end = found.first().map_or(item.body.len(), |first| {
            let before = first.start_line.saturating_sub(item.body_line);
            item.body.split_inclusive('\n').take(before).map(str::len).sum()
        });
        lines.extend(non_blank(&item.body[..lead_end]));
        if let Some(section) = found.iter().find(|section| section.level == 2) {
            lines.extend(non_blank(section_text(&item.body, item.body_line, section)));
        }
    }
    cap(lines, label)
}

fn non_blank(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect()
}

fn is_heading(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// Whole lines while they fit [`RUNG_TOKENS`]. The first line and the first line that is not a
/// heading always stay, so a long paragraph under a heading is never left with the heading alone.
fn cap(lines: Vec<String>, label: &str) -> Vec<String> {
    let total = lines.len();
    let mut out: Vec<String> = Vec::new();
    let mut used = 0;
    for line in lines {
        let cost = tokens(&line);
        let kept_text = out.iter().any(|kept| !is_heading(kept));
        let must = out.is_empty() || (!kept_text && !is_heading(&line));
        if !must && used + cost > RUNG_TOKENS {
            break;
        }
        used += cost;
        out.push(line);
    }
    if out.len() < total {
        // A heading with nothing under it says nothing.
        while out.len() > 1 && out.last().is_some_and(|line| is_heading(line)) {
            out.pop();
        }
        out.push(format!("(more: stone get {label})"));
    }
    out
}

/// The ladder above an item, top first, one rung per item. `id` is anything `stone get` takes.
pub fn up(repo: &Repo, id: &str) -> Result<Vec<Rung>, EngineError> {
    let snapshot = repo.snapshot()?;
    let (entry, _) = snapshot.resolve(id)?;
    Ok(up_from(repo, &snapshot, entry))
}

/// The ladder above `entry`, which is not a rung itself. The walk follows `feature`, `plan` and
/// `milestone` links always, and `links`, wikilinks and markdown links only to a business, product,
/// feature or spec item that ranks above the item they leave. Then a missing product and a missing
/// business rung are filled from the docs that point at what was found.
pub fn up_from(repo: &Repo, snapshot: &Snapshot, entry: &Entry) -> Vec<Rung> {
    let context = LinkContext::new(&repo.store.config);
    let start = entry.item.as_ref().and_then(rung_of).unwrap_or(RungKind::Work);
    let mut seen: HashSet<&str> = HashSet::from([entry.id.as_str()]);
    let mut found: Vec<(&Entry, RungKind)> = Vec::new();
    let mut queue = VecDeque::from([(entry, start)]);
    while let Some((current, rank)) = queue.pop_front() {
        for row in links_of(&context, current, &[]) {
            let Ok((target, _)) = snapshot.resolve(&row.dst_item) else {
                continue;
            };
            let Some(kind) = target.item.as_ref().and_then(rung_of) else {
                continue;
            };
            let climbs = CLIMB_KINDS.contains(&row.kind.as_str());
            let loose = LOOSE_KINDS.contains(&row.kind.as_str()) && kind <= RungKind::Spec && kind < rank;
            if (climbs || loose) && seen.insert(target.id.as_str()) {
                found.push((target, kind));
                queue.push_back((target, kind));
            }
        }
    }

    let has = |found: &[(&Entry, RungKind)], kind| found.iter().any(|(_, k)| *k == kind);
    if has(&found, RungKind::Feature) && !has(&found, RungKind::Product) {
        let pick = fill(&context, snapshot, &found, RungKind::Product, &[RungKind::Feature]);
        found.extend(pick);
    }
    if (has(&found, RungKind::Feature) || has(&found, RungKind::Product)) && !has(&found, RungKind::Business) {
        let pick = fill(
            &context,
            snapshot,
            &found,
            RungKind::Business,
            &[RungKind::Product, RungKind::Feature],
        );
        found.extend(pick);
    }

    found.sort_by_key(|(_, kind)| *kind);
    found
        .into_iter()
        .map(|(rung, kind)| {
            let label = snapshot.label(rung);
            let item = rung.item.as_ref();
            Rung {
                kind,
                title: item.and_then(|item| item.fields.title.clone()).unwrap_or_default(),
                lines: item.map(|item| purpose(item, &label)).unwrap_or_default(),
                id: label,
            }
        })
        .collect()
}

/// The first doc of `kind`, in store order, that links to a found item of one of the `below` kinds;
/// else the only doc of that kind in the store.
fn fill<'a>(
    context: &LinkContext,
    snapshot: &'a Snapshot,
    found: &[(&Entry, RungKind)],
    kind: RungKind,
    below: &[RungKind],
) -> Option<(&'a Entry, RungKind)> {
    let docs: Vec<&Entry> = snapshot
        .entries
        .iter()
        .filter(|entry| entry.item.as_ref().and_then(rung_of) == Some(kind))
        .collect();
    let points_at_found = |doc: &&Entry| {
        links_of(context, doc, &[]).iter().any(|row| {
            snapshot
                .resolve(&row.dst_item)
                .is_ok_and(|(target, _)| found.iter().any(|(rung, k)| below.contains(k) && rung.id == target.id))
        })
    };
    let pick = docs.iter().find(|doc| points_at_found(doc)).or(match docs.as_slice() {
        [only] => Some(only),
        _ => None,
    });
    pick.map(|doc| (*doc, kind))
}

/// The printed form: per rung `<kind>  <id>  <title>`, then each purpose line indented by two spaces.
pub fn lines(rungs: &[Rung]) -> Vec<String> {
    let mut out = Vec::new();
    for rung in rungs {
        out.push(
            format!("{}  {}  {}", rung.kind.as_str(), rung.id, rung.title)
                .trim_end()
                .to_string(),
        );
        out.extend(rung.lines.iter().map(|line| format!("  {line}")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| line.to_string()).collect()
    }

    #[test]
    fn cap_points_to_the_rest_keeps_the_first_text_line_and_drops_a_lone_heading() {
        // Short text stays whole and gets no pointer.
        let short = owned(&["## Why", "Because."]);
        assert_eq!(cap(short.clone(), "docs/a"), short);

        // A first paragraph over the cap stays; the heading after it is dropped with the rest.
        let long = "word ".repeat(4 * RUNG_TOKENS);
        let cut = cap(owned(&["## Why", &long, "## Next", "More."]), "docs/a");
        assert_eq!(
            cut,
            [owned(&["## Why", &long]), owned(&["(more: stone get docs/a)"])].concat()
        );

        // A heading that would end the kept lines is dropped before the pointer.
        let fill = "x".repeat(4 * RUNG_TOKENS);
        let cut = cap(owned(&["First.", "## Next", &fill]), "docs/a");
        assert_eq!(cut, owned(&["First.", "(more: stone get docs/a)"]));
    }
}
