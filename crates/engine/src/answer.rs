//! One answer layout for every agent-facing command: context, brief and recall.
//!
//! Labelled lines, never frontmatter or JSON. The blocks come in a fixed order:
//! the question line, the store/date/budget line, Rules, Path, Memory, Gaps, Left out, Next.
//! A block with nothing to say is left out, except Gaps.
//!
//! The renderer is pure: the caller fills an [`Answer`] and gets text. Two things shrink it. A tier
//! (500, 2,000 or 8,000) caps how much of each part may print at all. Then a cut loop drops
//! units until the text fits the budget, in this order, each stage emptied before the next and
//! the lowest rank first inside a stage:
//!
//! 1. code outlines, 2. episodes, 3. the extras line of each memory, 4. excerpts under path
//!    items, 5. memories, then path items, but never the last item of a level.
//!
//! Never cut: the question line, the header, Rules (as the tier capped them), one path line
//! per level present, Gaps, Left out and Next. When only those are left the text is returned
//! even if it is over budget. Every pass prints the current Left out line, so its cost counts.

use std::fmt::Write as _;

use serde::Serialize;

use crate::tiers::tokens;

/// The budget of a caller that names none: the weakest likely reader's window.
pub const DEFAULT_BUDGET: usize = 1000;
/// The budget tiers, smallest first.
pub const TIERS: [usize; 3] = [500, 2000, 8000];

/// Most path items the 500 tier prints when the budget is below [`DEFAULT_BUDGET`].
const PATH_CAP_SMALL: usize = 8;
/// Most path items the 500 tier prints at the default budget or above.
pub(crate) const PATH_CAP_DEFAULT: usize = 12;
/// Most next commands an answer prints.
const NEXT_MAX: usize = 2;

/// The rungs of the ladder from the reason down to the code, top first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Business,
    Product,
    Feature,
    Spec,
    Arch,
    Decision,
    Work,
    Code,
}

impl Level {
    /// Every level in ladder order.
    pub const ALL: [Level; 8] = [
        Level::Business,
        Level::Product,
        Level::Feature,
        Level::Spec,
        Level::Arch,
        Level::Decision,
        Level::Work,
        Level::Code,
    ];

    /// The lowercase word the answer prints.
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Business => "business",
            Level::Product => "product",
            Level::Feature => "feature",
            Level::Spec => "spec",
            Level::Arch => "arch",
            Level::Decision => "decision",
            Level::Work => "work",
            Level::Code => "code",
        }
    }
}

/// One item on the path from the reason to the code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PathItem {
    pub level: Level,
    pub id: String,
    pub purpose: String,
    pub status: Option<String>,
    /// Body lines shown under the item at the larger tiers.
    pub excerpt: Vec<String>,
    /// Code outline lines, shown at the largest tier only.
    pub outline: Vec<String>,
}

/// One remembered fact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Memory {
    pub id: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub category: String,
    pub text: String,
    /// Labelled extras such as `replaces:`, `about:`, `checked:`, printed on a second line.
    pub extras: Option<String>,
}

/// What a command found, ready to print. Order inside `path`, `memory` and `episodes` is rank
/// order, best first; the renderer re-sorts only for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Answer {
    pub command: String,
    pub question: String,
    pub store: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// How many items the command found before any cut.
    pub found: usize,
    pub rules: Vec<String>,
    pub path: Vec<PathItem>,
    pub memory: Vec<Memory>,
    pub episodes: Vec<String>,
    pub gaps: Vec<String>,
    pub next: Vec<String>,
}

/// The largest tier not above `budget`; 500 when the budget is below it.
pub fn tier_for(budget: usize) -> usize {
    TIERS
        .iter()
        .rev()
        .copied()
        .find(|tier| *tier <= budget)
        .unwrap_or(TIERS[0])
}

/// Renders `answer` for `budget` tokens, [`DEFAULT_BUDGET`] when none is given. The
/// `STONE_BUDGET` variable is the caller's to read.
pub fn render(answer: &Answer, budget: Option<usize>) -> String {
    let budget = budget.unwrap_or(DEFAULT_BUDGET);
    render_at(answer, tier_for(budget), budget)
}

/// Renders `answer` with the caps of `tier` and a cut to `budget` tokens. Public so a test can
/// hold the caps fixed while the budget moves.
pub fn render_at(answer: &Answer, tier: usize, budget: usize) -> String {
    let caps = Caps::of(tier, budget);
    let mut shown = Shown::capped(answer, &caps);
    loop {
        let text = print(answer, &shown, budget, false);
        if tokens(&text) <= budget {
            return text;
        }
        if !shown.cut_one(answer) {
            // Only the never-cut set is left and it does not fit: say so on line 2.
            return print(answer, &shown, budget, true);
        }
    }
}

/// What a tier lets through, before any budget cut.
struct Caps {
    rules: usize,
    path: usize,
    memories: usize,
    /// Path items, by rank, that may carry an excerpt.
    excerpts: usize,
    extras: bool,
    outlines: bool,
    episodes: usize,
}

impl Caps {
    fn of(tier: usize, budget: usize) -> Caps {
        if tier >= TIERS[2] {
            Caps {
                rules: usize::MAX,
                path: usize::MAX,
                memories: 15,
                excerpts: usize::MAX,
                extras: true,
                outlines: true,
                episodes: 2,
            }
        } else if tier >= TIERS[1] {
            Caps {
                rules: usize::MAX,
                path: usize::MAX,
                memories: 8,
                excerpts: 2,
                extras: true,
                outlines: false,
                episodes: 0,
            }
        } else {
            Caps {
                rules: 3,
                path: if budget >= DEFAULT_BUDGET {
                    PATH_CAP_DEFAULT
                } else {
                    PATH_CAP_SMALL
                },
                memories: 3,
                excerpts: 0,
                extras: false,
                outlines: false,
                episodes: 0,
            }
        }
    }
}

/// What prints of one path item.
#[derive(Clone, Copy)]
struct PathShow {
    line: bool,
    excerpt: bool,
    outline: bool,
}

/// What prints of one memory.
#[derive(Clone, Copy)]
struct MemoryShow {
    line: bool,
    extras: bool,
}

/// Which units print, in the order of the answer's own lists.
struct Shown {
    rules: usize,
    path: Vec<PathShow>,
    memory: Vec<MemoryShow>,
    episodes: Vec<bool>,
}

impl Shown {
    /// The units the caps let through. The best item of each level always passes, so a cap
    /// never hides a whole level; the rest of the cap goes to the next best by rank.
    fn capped(answer: &Answer, caps: &Caps) -> Shown {
        let mut line = vec![false; answer.path.len()];
        for level in Level::ALL {
            if let Some(best) = answer.path.iter().position(|item| item.level == level) {
                line[best] = true;
            }
        }
        let mut room = caps.path.saturating_sub(line.iter().filter(|on| **on).count());
        for on in line.iter_mut().filter(|on| !**on) {
            if room == 0 {
                break;
            }
            *on = true;
            room -= 1;
        }
        let path = answer
            .path
            .iter()
            .enumerate()
            .map(|(rank, item)| PathShow {
                line: line[rank],
                excerpt: line[rank] && rank < caps.excerpts && !item.excerpt.is_empty(),
                outline: line[rank] && caps.outlines && !item.outline.is_empty(),
            })
            .collect();
        let memory = answer
            .memory
            .iter()
            .enumerate()
            .map(|(rank, memory)| MemoryShow {
                line: rank < caps.memories,
                extras: rank < caps.memories && caps.extras && extras_of(memory).is_some(),
            })
            .collect();
        Shown {
            rules: caps.rules,
            path,
            memory,
            episodes: (0..answer.episodes.len()).map(|rank| rank < caps.episodes).collect(),
        }
    }

    /// Drops the next unit in cut order; false when only the never-cut set is left.
    fn cut_one(&mut self, answer: &Answer) -> bool {
        fn last<T>(items: &[T], on: impl Fn(&T) -> bool) -> Option<usize> {
            items.iter().rposition(on)
        }
        if let Some(rank) = last(&self.path, |p| p.outline) {
            self.path[rank].outline = false;
        } else if let Some(rank) = last(&self.episodes, |on| *on) {
            self.episodes[rank] = false;
        } else if let Some(rank) = last(&self.memory, |m| m.extras) {
            self.memory[rank].extras = false;
        } else if let Some(rank) = last(&self.path, |p| p.excerpt) {
            self.path[rank].excerpt = false;
        } else if let Some(rank) = last(&self.memory, |m| m.line) {
            self.memory[rank].line = false;
        } else if let Some(rank) = (0..self.path.len())
            .rev()
            .find(|&rank| self.path[rank].line && self.kept_at_level(answer, answer.path[rank].level) > 1)
        {
            self.path[rank].line = false;
        } else {
            return false;
        }
        true
    }

    fn kept_at_level(&self, answer: &Answer, level: Level) -> usize {
        answer
            .path
            .iter()
            .zip(&self.path)
            .filter(|(item, show)| item.level == level && show.line)
            .count()
    }
}

fn extras_of(memory: &Memory) -> Option<&str> {
    memory.extras.as_deref().filter(|extras| !extras.is_empty())
}

fn path_line(item: &PathItem) -> String {
    let mut line = format!("- {}: {} - {}", item.level.as_str(), item.id, item.purpose);
    if let Some(status) = &item.status {
        let _ = write!(line, " [{status}]");
    }
    line
}

fn memory_line(memory: &Memory) -> String {
    format!("- [{}] {} {}: {}", memory.id, memory.date, memory.category, memory.text)
}

fn indented(lines: &[String]) -> impl Iterator<Item = String> + '_ {
    lines.iter().map(|line| format!("  {line}"))
}

/// The whole text for what `shown` lets through; `over` marks a text that cannot fit the budget.
fn print(answer: &Answer, shown: &Shown, budget: usize, over: bool) -> String {
    let mut blocks: Vec<String> = Vec::new();
    let printed_items = shown.path.iter().filter(|p| p.line).count() + shown.memory.iter().filter(|m| m.line).count();
    let found = answer.found.max(answer.path.len() + answer.memory.len());
    let over = if over { " (over budget)" } else { "" };
    blocks.push(format!(
        "# {}: \"{}\"\nstore: {} | as of: {} | budget: {budget}{over} | shown: {printed_items} of {found} items",
        answer.command,
        answer.question.replace('"', "\\\""),
        answer.store,
        answer.date
    ));

    let rules: Vec<String> = answer
        .rules
        .iter()
        .take(shown.rules)
        .map(|rule| format!("- {rule}"))
        .collect();
    push_block(&mut blocks, "## Rules", rules);

    let mut path = Vec::new();
    for level in Level::ALL {
        for (item, show) in answer.path.iter().zip(&shown.path) {
            if item.level != level || !show.line {
                continue;
            }
            path.push(path_line(item));
            if show.excerpt {
                path.extend(indented(&item.excerpt));
            }
            if show.outline {
                path.extend(indented(&item.outline));
            }
        }
    }
    push_block(&mut blocks, "## Path, top first", path);

    let mut order: Vec<usize> = (0..answer.memory.len())
        .filter(|&rank| shown.memory[rank].line)
        .collect();
    order.sort_by(|a, b| answer.memory[*a].date.cmp(&answer.memory[*b].date));
    let mut memory = Vec::new();
    for rank in order {
        memory.push(memory_line(&answer.memory[rank]));
        if shown.memory[rank].extras
            && let Some(extras) = extras_of(&answer.memory[rank])
        {
            memory.push(format!("  {extras}"));
        }
    }
    for (episode, on) in answer.episodes.iter().zip(&shown.episodes) {
        if *on {
            memory.push(format!("- {episode}"));
        }
    }
    push_block(&mut blocks, "## Memory, oldest first", memory);

    let mut gaps: Vec<String> = Level::ALL
        .into_iter()
        .filter(|level| answer.path.iter().all(|item| item.level != *level))
        .map(|level| format!("- no {} item", level.as_str()))
        .collect();
    gaps.extend(answer.gaps.iter().map(|gap| format!("- {gap}")));
    if gaps.is_empty() {
        gaps.push("- none".to_string());
    }
    push_block(&mut blocks, "## Gaps", gaps);

    if let Some(line) = left_out(answer, shown) {
        push_block(&mut blocks, "## Left out", vec![line]);
    }

    let next = answer
        .next
        .iter()
        .take(NEXT_MAX)
        .map(|cmd| format!("- {cmd}"))
        .collect();
    push_block(&mut blocks, "## Next", next);

    let mut text = blocks.join("\n\n");
    text.push('\n');
    text
}

/// A heading and its lines; nothing when there are no lines.
fn push_block(blocks: &mut Vec<String>, heading: &str, lines: Vec<String>) {
    if !lines.is_empty() {
        blocks.push(format!("{heading}\n{}", lines.join("\n")));
    }
}

/// The unit name for `count`: the plural form unless there is exactly one.
fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// The one line naming what the caps and the cut left out. A unit counts once: a dropped item
/// takes its excerpt, outline or extras with it, and only an item that still prints counts its
/// own cut excerpt, outline or extras.
fn left_out(answer: &Answer, shown: &Shown) -> Option<String> {
    let mut lines: Vec<String> = Vec::new();
    let (mut outlines, mut episodes, mut extras, mut excerpts, mut memories) = (0, 0, 0, 0, 0);
    let mut levels = [0usize; 8];
    let rules = answer.rules.len().saturating_sub(shown.rules);
    lines.extend(answer.rules.iter().skip(shown.rules).map(|rule| format!("- {rule}")));
    for (item, show) in answer.path.iter().zip(&shown.path) {
        if !show.line {
            levels[item.level as usize] += 1;
            lines.push(path_line(item));
            lines.extend(indented(&item.excerpt));
            lines.extend(indented(&item.outline));
            continue;
        }
        if !show.outline && !item.outline.is_empty() {
            outlines += 1;
            lines.extend(indented(&item.outline));
        }
        if !show.excerpt && !item.excerpt.is_empty() {
            excerpts += 1;
            lines.extend(indented(&item.excerpt));
        }
    }
    for (memory, show) in answer.memory.iter().zip(&shown.memory) {
        if !show.line {
            memories += 1;
            lines.push(memory_line(memory));
            lines.extend(extras_of(memory).map(|text| format!("  {text}")));
        } else if let Some(text) = extras_of(memory)
            && !show.extras
        {
            extras += 1;
            lines.push(format!("  {text}"));
        }
    }
    for (episode, on) in answer.episodes.iter().zip(&shown.episodes) {
        if !*on {
            episodes += 1;
            lines.push(format!("- {episode}"));
        }
    }
    let mut parts: Vec<String> = [
        (rules, "rule", "rules"),
        (outlines, "code outline", "code outlines"),
        (episodes, "episode", "episodes"),
        (extras, "memory extra", "memory extras"),
        (excerpts, "excerpt", "excerpts"),
        (memories, "memory", "memories"),
    ]
    .into_iter()
    .filter(|(count, _, _)| *count > 0)
    .map(|(count, one, many)| counted(count, one, many))
    .collect();
    for level in Level::ALL {
        let count = levels[level as usize];
        if count > 0 {
            parts.push(counted(
                count,
                &format!("{} item", level.as_str()),
                &format!("{} items", level.as_str()),
            ));
        }
    }
    let items: usize = [rules, outlines, episodes, extras, excerpts, memories]
        .iter()
        .chain(levels.iter())
        .sum();
    (items > 0).then(|| {
        format!(
            "- {}, about {} tokens: {}",
            counted(items, "item", "items"),
            tokens(&lines.join("\n")),
            parts.join(", ")
        )
    })
}
