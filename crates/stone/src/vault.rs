//! The standard layout of a vault: its folders, the label each one gets in the graph, and the
//! meta.json and index.md files that make the folder a readable site (the form Fumadocs reads).

use serde_json::{Value, json};

use crate::text;

/// The vault folders of the documentation standard and the label each one gets.
pub const LABELS: [(&str, &str); 14] = [
    ("delivery/tasks", "Task"),
    ("delivery/jira", "Task"),
    ("delivery/plans", "Plan"),
    ("delivery/milestones", "Milestone"),
    ("delivery/releases", "Doc"),
    ("architecture/components", "Arch"),
    ("architecture/decisions", "Decision"),
    ("architecture", "Doc"),
    ("business", "Doc"),
    ("functional", "Doc"),
    ("operations", "Doc"),
    ("library/memory", "Memory"),
    ("library/references", "Ref"),
    ("library", "Doc"),
];

/// Front matter keys that hold [[links]] and the relationship each one becomes.
pub const RELATIONS: [(&str, &str); 12] = [
    ("links", "LINKS_TO"),
    ("depends_on", "DEPENDS_ON"),
    ("components", "ABOUT_COMPONENT"),
    ("plan", "HAS_PLAN"),
    ("milestone", "IN_MILESTONE"),
    ("parent", "PART_OF"),
    ("uses", "USES"),
    ("about", "ABOUT"),
    ("supersedes", "SUPERSEDES"),
    ("jira", "TRACKED_AS"),
    ("realises", "REALISES"),
    ("tasks", "LINKS_TO"),
];

/// The six areas: folder, title, what it holds, icon.
const AREAS: [(&str, &str, &str, &str); 6] = [
    (
        "business",
        "Business",
        "Why: product overview and business requirements",
        "Briefcase",
    ),
    (
        "functional",
        "Functional",
        "What: one requirements document per feature",
        "ListChecks",
    ),
    (
        "architecture",
        "Architecture",
        "How: system, components, decisions",
        "Boxes",
    ),
    ("delivery", "Delivery", "Tasks, plans, milestones", "Rocket"),
    (
        "operations",
        "Operations",
        "Environments, runbooks, postmortems, testing",
        "Wrench",
    ),
    (
        "library",
        "Library",
        "Documents not yet sorted, references, memory",
        "Library",
    ),
];

/// The meta.json files and index.md of a vault, as (path inside the vault, content).
/// notes: the paths of the notes the vault will hold, without ".md". converted: the notes come from an
/// old stone store, which adds library/docs and says so in index.md. Every standard folder gets a
/// meta.json, so writing these files makes the whole skeleton.
pub fn pages(product: &str, notes: &[&str], converted: bool) -> anyhow::Result<Vec<(String, String)>> {
    // The notes directly in a folder, by name; numbered: the highest number first (ADR-12 before ADR-9).
    let names = |folder: &str, numbered: bool| -> Vec<String> {
        let direct = notes
            .iter()
            .filter_map(|n| n.strip_prefix(folder)?.strip_prefix('/'))
            .filter(|name| !name.contains('/'));
        let mut names: Vec<String> = direct.map(str::to_string).collect();
        names.sort();
        if numbered {
            let number = |name: &String| name.rsplit_once('-').and_then(|(_, n)| n.parse::<i64>().ok());
            names.sort_by_key(|name| number(name).map_or((1, 0), |n| (0, -n)));
        }
        names
    };
    let with_rest = |mut pages: Vec<String>| {
        pages.push("...".into());
        pages
    };
    let list = |title: &str, open: bool, pages: Vec<String>| {
        let mut meta = json!({"title": title, "defaultOpen": open});
        if !pages.is_empty() {
            meta["pages"] = json!(pages);
        }
        meta
    };
    let has = |folder: &str| notes.iter().any(|n| n.starts_with(&format!("{folder}/")));

    let mut metas: Vec<(&str, Value)> = vec![(
        "",
        json!({
            "title": format!("{product} knowledge"),
            "pages": ["index", "business", "functional", "architecture", "delivery", "operations", "library"],
        }),
    )];
    for (folder, title, holds, icon) in AREAS {
        let pages: Vec<String> = match folder {
            "business" | "functional" => names(folder, false),
            "architecture" => vec!["components".into(), "decisions".into()],
            "delivery" => vec!["tasks".into(), "plans".into(), "milestones".into()],
            "library" => [
                ("docs", converted),
                ("references", has("library/references")),
                ("memory", true),
            ]
            .iter()
            .filter(|(_, there)| *there)
            .map(|(name, _)| name.to_string())
            .collect(),
            _ => Vec::new(),
        };
        metas.push((
            folder,
            json!({"title": title, "description": holds, "root": true, "icon": icon, "pages": with_rest(pages)}),
        ));
    }
    metas.push((
        "architecture/components",
        list("Components", true, with_rest(names("architecture/components", false))),
    ));
    metas.push((
        "architecture/decisions",
        list("Decisions", false, names("architecture/decisions", true)),
    ));
    metas.push(("delivery/tasks", list("Tasks", false, names("delivery/tasks", true))));
    metas.push(("delivery/plans", list("Plans", false, Vec::new())));
    metas.push((
        "delivery/milestones",
        list("Milestones", false, names("delivery/milestones", true)),
    ));
    if converted {
        metas.push(("library/docs", list("Documents", false, Vec::new())));
    }
    if has("library/references") {
        metas.push(("library/references", list("References", false, Vec::new())));
    }
    metas.push(("library/memory", list("Memory", false, Vec::new())));

    let mut files = Vec::new();
    for (folder, meta) in metas {
        let path = if folder.is_empty() {
            "meta.json".to_string()
        } else {
            format!("{folder}/meta.json")
        };
        files.push((path, format!("{}\n", text::json_text(&meta)?)));
    }
    let (mark, first) = if converted {
        (
            "origin: stone-conversion\n",
            "Converted from the old stone store. The text of every note is unchanged.\n\n",
        )
    } else {
        ("", "")
    };
    let areas: String = AREAS
        .iter()
        .map(|(_, title, holds, _)| format!("| {title} | {holds} |\n"))
        .collect();
    let name = product.replace('"', "'");
    files.push((
        "index.md".into(),
        format!(
            "---\ntitle: {name} knowledge\ndescription: \"Everything written about {name} in one place.\"\n{mark}---\n\n{first}| Area | Holds |\n|---|---|\n{areas}"
        ),
    ));
    Ok(files)
}
