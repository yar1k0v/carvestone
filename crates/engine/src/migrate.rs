//! `stone migrate`: rewrites a store older than format 3 into the shape this build writes. Doc,
//! plan and reference items become `type: document` with the old type in `kind`; files stay in
//! docs/, plans/ and refs/, so every id and link stays the same.

use carvestone_core::{DocKind, ItemType, STORE_FORMAT};
use serde::Serialize;
use serde_norway::Value;

use crate::repo::{EngineError, Repo};

/// What `stone migrate` changed, or would change on a dry run.
#[derive(Debug, Clone, Serialize)]
pub struct Migrated {
    /// The format `stone/config.yml` named before.
    pub from_format: u32,
    /// The format it names after.
    pub to_format: u32,
    /// The item files rewritten, as `stone/<id>.md`, sorted.
    pub rewritten: Vec<String>,
}

impl Migrated {
    pub fn changed(&self) -> bool {
        self.from_format != self.to_format || !self.rewritten.is_empty()
    }
}

impl Repo {
    /// Rewrites every item with an old `type: doc|plan|reference`, then raises `format:` to
    /// `STORE_FORMAT`. A file that cannot be rewritten (its own `kind` differs from its type, or it
    /// is not UTF-8) stops the run before anything is written. Files are written one by one, so a
    /// stop in between leaves a store this build still reads, and running it again finishes the job.
    pub fn migrate(&self, dry_run: bool) -> Result<Migrated, EngineError> {
        self.store.check_format()?;
        // Held to the end, so no write lands between the read and the rewrite. A dry run takes none.
        let lock = if dry_run { None } else { Some(self.store.lock()?) };
        let snapshot = self.snapshot()?;
        let mut writes = Vec::new();
        let mut blocked = Vec::new();
        for entry in &snapshot.entries {
            let Ok(doc) = &entry.doc else { continue };
            let Some(old) = doc.get_str("type").as_deref().and_then(DocKind::from_name) else {
                continue;
            };
            if let Some(kind) = doc.get_str("kind")
                && kind != old.as_str()
            {
                blocked.push(format!("{} has type `{}` and kind `{kind}`", entry.path, old.as_str()));
                continue;
            }
            if !self.readable(entry) {
                blocked.push(format!("{} is not valid UTF-8", entry.path));
                continue;
            }
            let mut doc = doc.clone();
            doc.set("type", Value::String(ItemType::Document.as_str().to_string()))?;
            doc.set("kind", Value::String(old.as_str().to_string()))?;
            writes.push((entry, doc.to_text()));
        }
        if !blocked.is_empty() {
            return Err(EngineError::Invalid(format!(
                "nothing migrated: {}; fix these files and run `stone migrate` again",
                blocked.join("; ")
            )));
        }
        let from_format = self.store.config.format;
        let mut rewritten: Vec<String> = writes.iter().map(|(entry, _)| entry.path.clone()).collect();
        rewritten.sort();
        if let Some(lock) = &lock {
            for (entry, text) in &writes {
                self.store.save(lock, &entry.id, text)?;
            }
            self.store.raise_format_to_current(lock)?;
        }
        Ok(Migrated {
            from_format,
            to_format: from_format.max(STORE_FORMAT),
            rewritten,
        })
    }
}
