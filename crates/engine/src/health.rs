//! Health signals for the lines of `stone context`: what an agent should look at before it drills in.
//!
//! Each item label gets a short list of tags, in a fixed order:
//! - `stale`: `stone check` finds the item stale (its code moved on after it was last re-read);
//! - `no components`, `no tasks`, `no code`: a link on the way down is missing ([`crate::coverage`]);
//! - `blocked` on a task whose `depends_on` names an unfinished task, `blocked N` on the feature,
//!   milestone or plan that holds N such tasks;
//! - `check N`: findings `stone check` reads from the store files alone (fields, ids, links) in the
//!   item's file; the git and code-index rules are left to `stone check`;
//! - `changed today` or `changed Nd`: a commit in the last [`RECENT_DAYS`] days touched the item's
//!   file, or for an architecture part its code.
//!
//! Signals never fail the map: a part that cannot be read (no git, an older store) adds no tag.

use std::collections::{BTreeMap, HashMap};

use carvestone_core::{Item, ItemType};
use carvestone_store::Entry;
use globset::GlobSet;
use rusqlite::params;
use serde::Serialize;

use crate::coverage::link_gaps;
use crate::git_cache::index_with_history;
use crate::owner::arch_elements;
use crate::repo::Repo;
use crate::resolve::Snapshot;
use crate::stale::{day_of, stale_in};
use crate::timeline::Date;

/// Days back a commit counts as a recent change.
pub const RECENT_DAYS: i64 = 7;

/// The tags of every item that has any, by label.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Health {
    pub signals: BTreeMap<String, Vec<String>>,
}

impl Health {
    /// The tags of one label, empty when it has none.
    pub fn of(&self, label: &str) -> &[String] {
        self.signals.get(label).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// The tags as the map prints them: `[stale, check 2]`, or nothing.
pub fn tags(signals: &[String]) -> String {
    if signals.is_empty() {
        String::new()
    } else {
        format!("[{}]", signals.join(", "))
    }
}

/// Per-label counters, kept apart so the tags come out in one order.
#[derive(Default)]
struct Found {
    stale: bool,
    gaps: Vec<&'static str>,
    blocked_self: bool,
    blocked: usize,
    check: usize,
    changed: Option<i64>,
}

fn is_open(item: &Item) -> bool {
    !matches!(item.fields.status.as_deref(), Some("done" | "archived"))
}

/// The entry `value` resolves to.
fn target<'a>(snapshot: &'a Snapshot, value: Option<&str>) -> Option<&'a Entry> {
    snapshot.resolve(value?).ok().map(|(found, _)| found)
}

/// Whether an open task waits on a task that is not done.
fn waits(snapshot: &Snapshot, item: &Item) -> bool {
    item.fields.depends_on.iter().any(|dep| {
        snapshot
            .resolve(dep)
            .ok()
            .and_then(|(found, _)| found.item.as_ref())
            .is_some_and(|dep| dep.item_type() == Some(ItemType::Task) && is_open(dep))
    })
}

impl Repo {
    /// The health signals of the store, judged on `today`.
    pub fn health_on(&self, snapshot: &Snapshot, today: Date) -> Health {
        let mut found: HashMap<String, Found> = HashMap::new();
        let by_path: HashMap<&str, String> = snapshot
            .entries
            .iter()
            .map(|entry| (entry.path.as_str(), snapshot.label(entry)))
            .collect();

        // Only the findings the store files give: the full check (git, code drift, ownership) costs
        // a second, and `stone check` still lists everything.
        if let Ok(problems) = self.store_problems(snapshot) {
            for problem in problems {
                if let Some(label) = by_path.get(problem.path.as_str()) {
                    found.entry(label.clone()).or_default().check += 1;
                }
            }
        }
        crate::timing::stage("health: store problems");
        if let Ok(stale) = stale_in(self, snapshot, today) {
            for (id, _) in stale {
                if let Some(entry) = snapshot.entries.iter().find(|entry| entry.id.as_str() == id) {
                    found.entry(snapshot.label(entry)).or_default().stale = true;
                }
            }
        }

        crate::timing::stage("health: stale");
        for gap in link_gaps(snapshot) {
            found.entry(gap.label).or_default().gaps.push(gap.signal);
        }

        for entry in &snapshot.entries {
            let Some(item) = entry.item.as_ref() else { continue };
            if item.item_type() != Some(ItemType::Task) || !is_open(item) || !waits(snapshot, item) {
                continue;
            }
            found.entry(snapshot.label(entry)).or_default().blocked_self = true;
            let mut holders: Vec<String> = Vec::new();
            for value in [&item.fields.feature, &item.fields.milestone, &item.fields.plan] {
                if let Some(holder) = target(snapshot, value.as_deref()) {
                    holders.push(snapshot.label(holder));
                    // A milestone or plan that names a feature counts for that feature too.
                    let feature = holder
                        .item
                        .as_ref()
                        .and_then(|h| target(snapshot, h.fields.feature.as_deref()));
                    if let Some(feature) = feature {
                        holders.push(snapshot.label(feature));
                    }
                }
            }
            holders.sort();
            holders.dedup();
            for holder in holders {
                found.entry(holder).or_default().blocked += 1;
            }
        }

        crate::timing::stage("health: gaps and blocked");
        for (label, days) in self.recent_changes(snapshot, today) {
            found.entry(label).or_default().changed = Some(days);
        }

        crate::timing::stage("health: recent changes");
        let mut signals = BTreeMap::new();
        for (label, slot) in found {
            let mut tags: Vec<String> = Vec::new();
            if slot.stale {
                tags.push("stale".into());
            }
            tags.extend(slot.gaps.iter().map(|gap| gap.to_string()));
            if slot.blocked_self {
                tags.push("blocked".into());
            } else if slot.blocked > 0 {
                tags.push(format!("blocked {}", slot.blocked));
            }
            if slot.check > 0 {
                tags.push(format!("check {}", slot.check));
            }
            match slot.changed {
                Some(0) => tags.push("changed today".into()),
                Some(days) => tags.push(format!("changed {days}d")),
                None => {}
            }
            if !tags.is_empty() {
                signals.insert(label, tags);
            }
        }
        Health { signals }
    }

    /// The health signals of the store today.
    pub fn health(&self, snapshot: &Snapshot) -> Health {
        self.health_on(snapshot, Date::today())
    }

    /// Days since the last commit of the last [`RECENT_DAYS`] days that touched each item's file or
    /// its code, by label. Without git history it is empty.
    fn recent_changes(&self, snapshot: &Snapshot, today: Date) -> Vec<(String, i64)> {
        let Ok(Some(index)) = index_with_history(self) else {
            return Vec::new();
        };
        let after = today.minus_days(RECENT_DAYS + 1);
        let rows: Vec<(String, String)> = (|| -> rusqlite::Result<Vec<(String, String)>> {
            let mut stmt = index.conn().prepare(
                "SELECT substr(c.date, 1, 10), f.path FROM commits c \
                 JOIN commit_files f ON f.repo = c.repo AND f.sha = c.sha WHERE substr(c.date, 1, 10) > ?1",
            )?;
            stmt.query_map(params![after.iso()], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect()
        })()
        .unwrap_or_default();
        if rows.is_empty() {
            return Vec::new();
        }
        // The last day each changed file was touched, so each item looks up paths, not commits.
        let mut latest: HashMap<&str, i64> = HashMap::new();
        for (day, path) in &rows {
            if let Some(day) = day_of(day) {
                let slot = latest.entry(path.as_str()).or_insert(i64::MIN);
                *slot = (*slot).max(day.days());
            }
        }
        let elements = arch_elements(snapshot, &mut Vec::new());
        let mut out = Vec::new();
        for entry in &snapshot.entries {
            let Some(item) = entry.item.as_ref() else { continue };
            let own_file = latest.get(entry.path.as_str()).copied();
            // Only an architecture part changes with its code. A doc or a work item changes with its
            // own file: code moving under a doc already shows as `stale`, and a catch-all glob would
            // mark every doc changed.
            if !matches!(
                item.item_type(),
                Some(ItemType::System | ItemType::Container | ItemType::Component)
            ) {
                if let Some(last) = own_file {
                    out.push((snapshot.label(entry), (today.days() - last).max(0)));
                }
                continue;
            }
            let globs: Vec<&GlobSet> = elements
                .iter()
                .filter(|e| e.id == entry.id.as_str())
                .map(|e| &e.globs)
                .collect();
            let by_code = (!globs.is_empty())
                .then(|| {
                    latest
                        .iter()
                        .filter(|(path, _)| globs.iter().any(|g| g.is_match(path)))
                        .map(|(_, day)| *day)
                        .max()
                })
                .flatten();
            let last = own_file.max(by_code);
            if let Some(last) = last {
                out.push((snapshot.label(entry), (today.days() - last).max(0)));
            }
        }
        out
    }
}
