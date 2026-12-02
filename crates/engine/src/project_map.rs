//! The project at the start of a session: the components with their code and entry
//! points, the tasks in review, the next ready tasks, how far each milestone is and
//! the state of the working tree.

use serde::Serialize;

use crate::arch_graph::arch_graph;
use crate::code::CodeQuery;
use crate::code_entries;
use crate::health::Health;
use crate::ladder::RungKind;
use crate::project_tree::{docs_at, drill_command};
use crate::query::{ListFilter, ListRow};
use crate::repo::{EngineError, Repo};

/// Ready tasks the map lists; the rest are counted only.
pub const READY: usize = 5;

/// Everything `stone context` prints with no argument, in the order a session asks for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectMap {
    pub project: String,
    /// The first product doc, when the store has one.
    pub product: Option<MapDoc>,
    /// The feature docs, by id.
    pub features: Vec<MapDoc>,
    pub git: Option<GitState>,
    pub components: Vec<MapComponent>,
    pub review: Vec<MapTask>,
    pub ready: Vec<MapTask>,
    pub ready_total: usize,
    pub milestones: Vec<MapMilestone>,
}

/// The working tree of the first git repo at or below the root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitState {
    pub branch: Option<String>,
    pub changed: usize,
}

/// An architecture element that names code, with the entry points the code graph found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapComponent {
    pub id: String,
    pub title: String,
    pub code: Vec<String>,
    pub entries: Vec<String>,
    pub signals: Vec<String>,
    pub drill: String,
}

/// A product or feature doc as the map names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapDoc {
    pub id: String,
    pub title: String,
    pub status: Option<String>,
    pub description: Option<String>,
    pub signals: Vec<String>,
    pub drill: String,
}

/// A task as a session reads it: its id and its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapTask {
    pub id: String,
    pub title: String,
    pub signals: Vec<String>,
    pub drill: String,
}

/// A milestone, or any other item that tasks point at, with its task counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapMilestone {
    pub id: String,
    pub title: String,
    pub done: usize,
    pub total: usize,
    pub signals: Vec<String>,
    pub drill: String,
}

impl Repo {
    /// The map of the repository, in one pass over the store and the code index.
    pub fn project_map(&self) -> Result<ProjectMap, EngineError> {
        let snapshot = self.snapshot()?;
        crate::timing::stage("map: snapshot");
        let health = self.health(&snapshot);
        crate::timing::stage("map: health");
        let map_task = |row: ListRow| map_task(row, &health);
        let found = code_entries::entries(
            self,
            &CodeQuery {
                target: String::new(),
                limit: usize::MAX,
                ..CodeQuery::default()
            },
        )?;
        crate::timing::stage("map: code entries");
        let components = arch_graph(self)?
            .nodes
            .iter()
            .filter(|node| matches!(node.type_name.as_str(), "container" | "component"))
            .filter(|node| !node.code.is_empty())
            .map(|node| {
                // A group is labelled with the element's short id, or its id when it has none.
                let group = node
                    .short
                    .as_ref()
                    .into_iter()
                    .chain(std::iter::once(&node.id))
                    .find_map(|key| found.groups.iter().find(|group| group.component == *key));
                let entries = group
                    .map(|group| {
                        group
                            .entries
                            .iter()
                            .filter(|row| row.kind != "gone")
                            .map(|row| row.target.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                MapComponent {
                    signals: health.of(&node.id).to_vec(),
                    drill: drill_command(&node.id),
                    id: node.id.clone(),
                    title: node.title.clone().unwrap_or_default(),
                    code: node.code.clone(),
                    entries,
                }
            })
            .collect();

        crate::timing::stage("map: components");
        let review = self
            .list(&ListFilter {
                item_type: Some("task".into()),
                status: Some("review".into()),
                ..ListFilter::default()
            })?
            .into_iter()
            .map(map_task)
            .collect();

        crate::timing::stage("map: review");
        // The map must match the in-progress gate, so a task with gaps is not offered.
        let mut all_ready = Vec::new();
        for row in self.next(usize::MAX)? {
            let label = row.short.clone().unwrap_or_else(|| row.id.clone());
            let (entry, _) = snapshot.resolve(&label)?;
            let Some(item) = entry.item.as_ref() else { continue };
            if crate::ready::gaps(self, &snapshot.label(entry), item)?.is_empty() {
                all_ready.push(row);
            }
        }
        crate::timing::stage("map: ready");
        let ready_total = all_ready.len();
        let ready = all_ready.into_iter().take(READY).map(map_task).collect();

        let mut milestones = Vec::new();
        for row in self.list(&ListFilter {
            item_type: Some("milestone".into()),
            ..ListFilter::default()
        })? {
            if row.status.as_deref() == Some("done") {
                continue;
            }
            let id = row.short.clone().unwrap_or_else(|| row.id.clone());
            let tasks = self.list(&ListFilter {
                item_type: Some("task".into()),
                milestone: Some(id.clone()),
                ..ListFilter::default()
            })?;
            // An archived task is out of the count, as on the planning page.
            let live = |task: &&ListRow| task.status.as_deref() != Some("archived");
            let total = tasks.iter().filter(live).count();
            let done = tasks
                .iter()
                .filter(|task| task.status.as_deref() == Some("done"))
                .count();
            milestones.push(MapMilestone {
                signals: health.of(&id).to_vec(),
                drill: drill_command(&id),
                id,
                title: row.title.clone().unwrap_or_default(),
                done,
                total,
            });
        }

        crate::timing::stage("map: milestones");
        let doc = |entry: &carvestone_store::Entry| MapDoc {
            signals: health.of(&snapshot.label(entry)).to_vec(),
            drill: drill_command(&snapshot.label(entry)),
            id: snapshot.label(entry),
            title: entry
                .item
                .as_ref()
                .and_then(|item| item.fields.title.clone())
                .unwrap_or_default(),
            status: entry.item.as_ref().and_then(|item| item.fields.status.clone()),
            description: entry.item.as_ref().and_then(|item| item.fields.description.clone()),
        };
        let product = docs_at(&snapshot, RungKind::Product).first().map(|entry| doc(entry));
        let features = docs_at(&snapshot, RungKind::Feature).into_iter().map(doc).collect();

        let git = self.repos().all().first().and_then(|found| {
            // A repo git cannot answer for is left out rather than failing the whole map.
            let changed = found.git().working_changes(&[]).ok()?.len();
            Some(GitState {
                branch: found.git().branch().ok().flatten(),
                changed,
            })
        });

        crate::timing::stage("map: git");
        Ok(ProjectMap {
            project: self.store.config.project.clone(),
            product,
            features,
            git,
            components,
            review,
            ready,
            ready_total,
            milestones,
        })
    }
}

/// A row as a session reads it: its short id when it has one, its title, signals and drill.
fn map_task(row: ListRow, health: &Health) -> MapTask {
    let id = row.short.unwrap_or(row.id);
    MapTask {
        signals: health.of(&id).to_vec(),
        drill: drill_command(&id),
        id,
        title: row.title.unwrap_or_default(),
    }
}
