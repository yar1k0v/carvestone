//! Field-value rules of `stone check`: vocabularies, stamps, dates, outcomes.

use carvestone_core::{
    Actor, CONTAINER_KINDS, DocKind, ItemType, LEVELS, SYSTEM_KINDS, USES_MAX_WORDS, section_text, sections,
    uses_bullets,
};
use carvestone_store::{Config, Entry};

use crate::arch_graph::target_id;
use crate::check::Problem;
use crate::resolve::Snapshot;

/// True for a doc that sits at the feature level.
fn is_feature_doc(entry: &Entry) -> bool {
    entry
        .item
        .as_ref()
        .is_some_and(|item| item.doc_kind() == Some(DocKind::Doc) && item.fields.level.as_deref() == Some("feature"))
}

/// True when the item named by `target` has a `feature` of its own.
fn names_feature(snapshot: &Snapshot, target: Option<&String>) -> bool {
    target
        .and_then(|t| snapshot.resolve(t).ok())
        .and_then(|(entry, _)| entry.item.as_ref())
        .is_some_and(|item| item.fields.feature.is_some())
}

pub(crate) fn field_problems(config: &Config, snapshot: &Snapshot, out: &mut Vec<Problem>) {
    // Stores that do not use levels see none of the feature rules.
    let uses_features = snapshot.entries.iter().any(is_feature_doc);
    for entry in &snapshot.entries {
        let (Ok(doc), Some(item)) = (&entry.doc, &entry.item) else {
            continue;
        };
        let Some(ty) = item.item_type() else { continue };
        let path = entry.path.as_str();
        let line_of = |key: &str| doc.key_line(key).unwrap_or(1);
        let fields = &item.fields;

        if let Some(s) = &fields.status {
            let allowed = config.statuses_for(ty, item.doc_kind());
            if !allowed.contains(s) {
                out.push(Problem::new(
                    path,
                    line_of("status"),
                    "status",
                    format!(
                        "status `{s}` is not valid for a {}; use one of: {}",
                        item.type_label(),
                        allowed.join(", ")
                    ),
                ));
            }
        }
        if let Some(level) = &fields.level
            && !LEVELS.contains(&level.as_str())
        {
            out.push(Problem::new(
                path,
                line_of("level"),
                "level",
                format!("level `{level}` is not valid; use one of: {}", LEVELS.join(", ")),
            ));
        }
        if uses_features {
            feature_problems(config, snapshot, entry, ty, &line_of, out);
        }
        if matches!(ty, ItemType::System | ItemType::Container | ItemType::Component) {
            arch_kind_problems(snapshot, path, ty, fields, &line_of, out);
        }
        if ty == ItemType::Task {
            let vocab = [
                ("kind", "kind", &fields.kind, &config.task_kinds),
                ("priority", "priority", &fields.priority, &config.priorities),
            ];
            for (key, rule, value, allowed) in vocab {
                if let Some(v) = value
                    && !allowed.contains(v)
                {
                    out.push(Problem::new(
                        path,
                        line_of(key),
                        rule,
                        format!(
                            "{key} `{v}` is not valid for a task; use one of: {}",
                            allowed.join(", ")
                        ),
                    ));
                }
            }
        }
        if let Some(created) = &fields.created
            && !is_date(created)
        {
            out.push(Problem::new(
                path,
                line_of("created"),
                "date",
                format!("created `{created}` is not a date; use YYYY-MM-DD"),
            ));
        }
        if let Some(stale_after) = &fields.stale_after
            && !is_date(stale_after)
        {
            out.push(Problem::new(
                path,
                line_of("stale_after"),
                "date",
                format!("stale_after `{stale_after}` is not a date; use YYYY-MM-DD"),
            ));
        }
        for key in ["generated", "verified"] {
            let line = line_of(key);
            match doc.get_stamps(key) {
                Err(e) => out.push(Problem::new(path, line, "stamp", e.to_string())),
                Ok(stamps) => {
                    for stamp in stamps {
                        if let Err(e) = stamp.by.parse::<Actor>() {
                            out.push(Problem::new(path, line, "actor", e.to_string()));
                        }
                        if !is_date(&stamp.at) {
                            out.push(Problem::new(
                                path,
                                line,
                                "date",
                                format!("{key} `at` value `{}` is not a date; use YYYY-MM-DD", stamp.at),
                            ));
                        }
                    }
                }
            }
        }
        if ty == ItemType::Task && fields.status.as_deref() == Some("done") {
            let has_outcome = sections(&item.body, item.body_line)
                .iter()
                .find(|s| s.title.eq_ignore_ascii_case("Outcome"))
                .is_some_and(|s| {
                    section_text(&item.body, item.body_line, s)
                        .lines()
                        .skip(1)
                        .any(|l| !l.trim().is_empty())
                });
            if !has_outcome {
                let id = snapshot.label(entry);
                out.push(Problem::new(
                    path,
                    line_of("status"),
                    "outcome",
                    format!("{id} has no ## Outcome; add one with `stone edit {id} --section outcome`"),
                ));
            }
        }
    }
}

/// The feature rules: `feature` names a feature doc, an open task reaches one, a feature doc says why.
fn feature_problems(
    config: &Config,
    snapshot: &Snapshot,
    entry: &Entry,
    ty: ItemType,
    line_of: &dyn Fn(&str) -> usize,
    out: &mut Vec<Problem>,
) {
    let Some(item) = &entry.item else { return };
    let path = entry.path.as_str();
    let fields = &item.fields;
    if let Some(target) = &fields.feature
        && let Ok((found, _)) = snapshot.resolve(target)
        && !is_feature_doc(found)
    {
        out.push(Problem::warning(
            path,
            line_of("feature"),
            "feature",
            format!("feature `{target}` is not a doc with `level: feature`; point it at a feature doc"),
        ));
    }
    let open = !fields.status.as_deref().is_some_and(|s| config.task_finished(s));
    if ty == ItemType::Task
        && open
        && fields.feature.is_none()
        && !names_feature(snapshot, fields.plan.as_ref())
        && !names_feature(snapshot, fields.milestone.as_ref())
    {
        out.push(Problem::warning(
            path,
            line_of("status"),
            "feature",
            "no path up to a feature; set feature=<doc> on the task, its plan or its milestone",
        ));
    }
    if is_feature_doc(entry) {
        let has_why = sections(&item.body, item.body_line)
            .iter()
            .any(|s| s.title.eq_ignore_ascii_case("Why"));
        if !has_why {
            out.push(Problem::warning(
                path,
                line_of("level"),
                "feature",
                "a feature doc says why in plain words under ## Why: what it is for, who uses it and how",
            ));
        }
    }
}

/// The `kind` and `parent` rules of arch items: a kind fits the item's type, a system with a kind sits
/// in no product, and only a system with no kind is a parent.
fn arch_kind_problems(
    snapshot: &Snapshot,
    path: &str,
    ty: ItemType,
    fields: &carvestone_core::Fields,
    line_of: &dyn Fn(&str) -> usize,
    out: &mut Vec<Problem>,
) {
    if let Some(kind) = &fields.kind {
        let (name, allowed): (&str, &[&str]) = match ty {
            ItemType::System => ("system", &SYSTEM_KINDS),
            ItemType::Container => ("container", &CONTAINER_KINDS),
            _ => ("component", &[]),
        };
        if !allowed.contains(&kind.as_str()) {
            let tail = if allowed.is_empty() {
                "a component takes no kind".to_string()
            } else {
                format!("use one of: {}", allowed.join(", "))
            };
            out.push(Problem::new(
                path,
                line_of("kind"),
                "kind",
                format!("kind `{kind}` is not valid for a {name}; {tail}"),
            ));
        }
    }
    let Some(parent) = &fields.parent else { return };
    if ty == ItemType::System
        && let Some(kind) = &fields.kind
        && SYSTEM_KINDS.contains(&kind.as_str())
    {
        out.push(Problem::new(
            path,
            line_of("parent"),
            "parent",
            format!("a system with kind `{kind}` cannot have a parent; remove `parent`"),
        ));
    }
    // A parent that does not resolve is the link rule's to report.
    let Ok((found, _)) = snapshot.resolve(parent) else {
        return;
    };
    let Some(parent_item) = &found.item else { return };
    let parent_ty = parent_item.item_type();
    if ty == ItemType::System && parent_ty != Some(ItemType::System) {
        out.push(Problem::new(
            path,
            line_of("parent"),
            "parent",
            format!("parent `{parent}` is not a system; a system's parent must be a system"),
        ));
    }
    if parent_ty == Some(ItemType::System)
        && let Some(kind) = &parent_item.fields.kind
    {
        out.push(Problem::new(
            path,
            line_of("parent"),
            "parent",
            format!("parent `{parent}` is a system with kind `{kind}`; only a system with no kind can be a parent"),
        ));
    }
}

/// Warnings for the `## Uses` section of arch items: a bullet whose target `uses` does not list, and a
/// description over `USES_MAX_WORDS` words. A description with several reasons is judged part by part.
pub(crate) fn uses_problems(snapshot: &Snapshot, out: &mut Vec<Problem>) {
    for entry in &snapshot.entries {
        let Some(item) = &entry.item else { continue };
        if !crate::arch_graph::is_arch(item.item_type()) {
            continue;
        }
        let listed: Vec<String> = item.fields.uses.iter().map(|v| target_id(snapshot, v)).collect();
        for bullet in uses_bullets(&item.body, item.body_line) {
            if snapshot.resolve(&bullet.target).is_err() {
                continue; // `body-link` already reports it.
            }
            let id = target_id(snapshot, &bullet.target);
            if !listed.contains(&id) {
                out.push(Problem::warning(
                    &entry.path,
                    bullet.line,
                    "uses-link",
                    format!(
                        "`## Uses` names {} but `uses` does not list it; add it to `uses` or remove the bullet",
                        bullet.target
                    ),
                ));
            }
            let longest = bullet
                .description
                .split(';')
                .map(|part| part.split_whitespace().count())
                .max()
                .unwrap_or(0);
            if longest > USES_MAX_WORDS {
                out.push(Problem::warning(
                    &entry.path,
                    bullet.line,
                    "uses-words",
                    format!(
                        "the description of {} in `## Uses` has {longest} words; shorten it to a verb phrase of {USES_MAX_WORDS} or fewer, such as `Saves items`",
                        bullet.target
                    ),
                ));
            }
        }
    }
}

/// `YYYY-MM-DD`, alone or followed by `T`, a time and a UTC offset.
pub(crate) fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() < 10 || (b.len() > 10 && !(b[10] == b'T' && is_time(&b[11..]))) {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| -> Option<u32> {
        let part = &b[r];
        if part.iter().all(u8::is_ascii_digit) {
            Some(part.iter().fold(0u32, |acc, d| acc * 10 + u32::from(d - b'0')))
        } else {
            None
        }
    };
    if b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let (Some(year), Some(month), Some(day)) = (digits(0..4), digits(5..7), digits(8..10)) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// `hh:mm:ss`, an optional `.` and digits, then `Z` or `+hh:mm` or `-hh:mm`, and nothing more.
fn is_time(rest: &[u8]) -> bool {
    // Every number is two digits; `max` is the highest value it may have.
    let two = |at: usize, max: u8| -> bool {
        matches!(rest.get(at..at + 2), Some([t, u]) if t.is_ascii_digit() && u.is_ascii_digit() && (t - b'0') * 10 + (u - b'0') <= max)
    };
    if !(two(0, 23) && rest.get(2) == Some(&b':') && two(3, 59) && rest.get(5) == Some(&b':') && two(6, 59)) {
        return false;
    }
    let mut at = 8;
    if rest.get(at) == Some(&b'.') {
        let digits = rest[at + 1..].iter().take_while(|d| d.is_ascii_digit()).count();
        if digits == 0 {
            return false;
        }
        at += 1 + digits;
    }
    match rest.get(at..) {
        Some(b"Z") => true,
        Some([b'+' | b'-', ..]) => rest.len() == at + 6 && two(at + 1, 23) && rest[at + 3] == b':' && two(at + 4, 59),
        _ => false,
    }
}
