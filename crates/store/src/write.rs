//! Atomic file replace and create.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use carvestone_core::{ItemId, STORE_FORMAT, eol, format_of};

use crate::config::Config;
use crate::frontmatter::Document;
use crate::lock::WriteLock;
use crate::store::{Store, StoreError};

const RENAME_TRIES: u32 = 8;
const RENAME_PAUSE: Duration = Duration::from_millis(15);

/// Numbers the temp files of this process, so two threads writing one path never share a temp file.
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn io_err(path: &Path, source: std::io::Error) -> StoreError {
    StoreError::Io {
        path: path.display().to_string(),
        source,
    }
}

/// Hidden and without a `.md` suffix, so a leftover from a crash is never scanned as an item.
fn temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.tmp-{}-{seq}", std::process::id()))
}

/// Windows reports a target that an editor or scanner holds open as access denied (5),
/// sharing violation (32) or lock violation (33). Elsewhere such errors are real.
fn is_busy(e: &std::io::Error) -> bool {
    cfg!(windows) && (e.kind() == ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(32 | 33)))
}

fn rename_retry(from: &Path, to: &Path) -> Result<(), StoreError> {
    for attempt in 0..RENAME_TRIES {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if is_busy(&e) => {
                // A directory or read-only target will not free up; retrying only hides the cause.
                if fs::metadata(to).is_ok_and(|m| m.is_dir() || m.permissions().readonly()) {
                    return Err(io_err(to, e));
                }
                if attempt + 1 < RENAME_TRIES {
                    std::thread::sleep(RENAME_PAUSE * (attempt + 1));
                }
            }
            Err(e) => return Err(io_err(to, e)),
        }
    }
    Err(StoreError::Busy(to.display().to_string()))
}

fn write_temp(temp: &Path, text: &str) -> Result<(), StoreError> {
    let mut file = File::create(temp).map_err(|e| io_err(temp, e))?;
    file.write_all(text.as_bytes()).map_err(|e| io_err(temp, e))?;
    // On disk before the rename, so a crash never leaves a renamed empty file.
    file.sync_all().map_err(|e| io_err(temp, e))
}

/// Writes `text` next to `path` and renames it over `path`. The temp file is removed
/// when anything fails; the text is written byte for byte.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), StoreError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
    }
    let temp = temp_path(path);
    let result = write_temp(&temp, text).and_then(|()| rename_retry(&temp, path));
    if result.is_err() {
        // The first error is the one worth reporting.
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Creates `path` holding `text` and never replaces a file that is there: the text goes to a fresh
/// temp file that is hard-linked into place, which is atomic, so it needs no lock. Where the hard link
/// fails for another reason (a file system without hard links), the file is created with
/// `create_new` instead, which never replaces one either. `Exists` (with the path) when the name is
/// taken. The temp file is always removed.
pub fn write_new(path: &Path, text: &str) -> Result<(), StoreError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
    }
    let temp = temp_path(path);
    let result = write_temp(&temp, text).and_then(|()| match fs::hard_link(&temp, path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(StoreError::Exists(path.display().to_string())),
        Err(_) => create_new(path, text),
    });
    let _ = fs::remove_file(&temp);
    result
}

/// Creates `path` holding `text` only if no file is there; `Exists` when one is. A file this
/// call created and could not fill is removed.
fn create_new(path: &Path, text: &str) -> Result<(), StoreError> {
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Err(StoreError::Exists(path.display().to_string())),
        Err(e) => return Err(io_err(path, e)),
    };
    let result = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| io_err(path, e));
    if result.is_err() {
        drop(file);
        let _ = fs::remove_file(path);
    }
    result
}

/// True when the folder of `path` holds a file with the same name ignoring ASCII case:
/// `cs-7.md` and `CS-7.md` are one file on NTFS and two confusable ones elsewhere.
fn taken(path: &Path) -> Result<bool, StoreError> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Ok(false);
    };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(io_err(dir, e)),
    };
    let want = name.to_string_lossy();
    for entry in entries {
        let entry = entry.map_err(|e| io_err(dir, e))?;
        if entry.file_name().to_string_lossy().eq_ignore_ascii_case(&want) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// True when the folder of `dst` holds an entry named exactly like `dst` that is not `src`.
/// On a case-sensitive filesystem this is a different file a rename would overwrite.
fn clobbers(dst: &Path, src: &Path) -> Result<bool, StoreError> {
    let (Some(dir), Some(name)) = (dst.parent(), dst.file_name()) else {
        return Ok(false);
    };
    if src.file_name() == Some(name) {
        return Ok(false);
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(io_err(dir, e)),
    };
    for entry in entries {
        if entry.map_err(|e| io_err(dir, e))?.file_name() == name {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Store {
    /// Replaces the item's file, or creates it. The lock must cover the read that
    /// produced `text`, so two writers cannot overwrite each other from a stale copy.
    pub fn save(&self, lock: &WriteLock, id: &ItemId, text: &str) -> Result<(), StoreError> {
        lock.check(&self.layout)?;
        write_atomic(&self.layout.item_path(id), text)?;
        self.raise_format(text)
    }

    /// Creates the item's file; `Exists` when the name is taken in any letter case.
    pub fn create(&self, lock: &WriteLock, id: &ItemId, text: &str) -> Result<(), StoreError> {
        lock.check(&self.layout)?;
        let path = self.layout.item_path(id);
        if taken(&path)? {
            return Err(StoreError::Exists(id.to_string()));
        }
        write_atomic(&path, text)?;
        self.raise_format(text)
    }

    /// Creates the file of an append-only item without the write lock: `write_new` never replaces a
    /// file, so concurrent writers cannot overwrite each other. Only for items whose file is never
    /// rewritten (memories). `Exists` (with the id) when the id is taken. It does not raise the store
    /// format, which needs the lock.
    pub fn append(&self, id: &ItemId, text: &str) -> Result<(), StoreError> {
        self.check_format()?;
        write_new(&self.layout.item_path(id), text).map_err(|e| match e {
            StoreError::Exists(_) => StoreError::Exists(id.to_string()),
            other => other,
        })
    }

    /// Once an item needs a newer store format (a doc level or a `feature` needs 2, `type: document`
    /// needs 3), `stone/config.yml` says so, so an older stone refuses to write or check this store
    /// instead of misjudging it. The caller holds the write lock.
    fn raise_format(&self, text: &str) -> Result<(), StoreError> {
        let Ok(doc) = Document::parse(text) else {
            return Ok(());
        };
        let need = format_of(
            doc.get_str("type").as_deref(),
            doc.get_str("level").as_deref(),
            doc.get_str("feature").is_some(),
        );
        self.write_format(need).map(|_| ())
    }

    /// Raises `format:` to the format this build writes, as `stone migrate` does once every item is
    /// in that shape. `true` when the file changed.
    pub fn raise_format_to_current(&self, lock: &WriteLock) -> Result<bool, StoreError> {
        lock.check(&self.layout)?;
        self.write_format(STORE_FORMAT)
    }

    /// Writes `format: need` into `stone/config.yml` when it says less. Only the `format:` line
    /// changes. The caller holds the write lock, so the re-read cannot race.
    fn write_format(&self, need: u32) -> Result<bool, StoreError> {
        if self.config.format >= need {
            return Ok(false);
        }
        let path = self.layout.data_dir.join("config.yml");
        let old = fs::read_to_string(&path).map_err(|e| io_err(&path, e))?;
        // The item is already saved: a config that does not parse is `check`'s to report, not this save's.
        if Config::parse(&old).map_or(true, |config| config.format >= need) {
            return Ok(false);
        }
        let nl = eol(&old);
        let line = format!("format: {need}");
        let mut lines: Vec<String> = old.split_inclusive('\n').map(str::to_string).collect();
        match lines.iter().position(|l| l.starts_with("format:")) {
            Some(at) => {
                let end = if lines[at].ends_with("\r\n") {
                    "\r\n"
                } else if lines[at].ends_with('\n') {
                    "\n"
                } else {
                    ""
                };
                lines[at] = format!("{line}{end}");
            }
            None => {
                if let Some(last) = lines.last_mut()
                    && !last.ends_with('\n')
                {
                    last.push_str(nl);
                }
                lines.push(format!("{line}{nl}"));
            }
        }
        write_atomic(&path, &lines.concat())?;
        Ok(true)
    }

    /// The root `index.md` as it is on disk; `None` when the store has none yet.
    pub fn read_index(&self) -> Result<Option<String>, StoreError> {
        let path = self.layout.data_dir.join("index.md");
        match fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(io_err(&path, e)),
        }
    }

    /// Replaces the root `index.md`. The lock must cover the read that produced `text`.
    pub fn save_index(&self, lock: &WriteLock, text: &str) -> Result<(), StoreError> {
        lock.check(&self.layout)?;
        write_atomic(&self.layout.data_dir.join("index.md"), text)
    }

    /// Deletes the item's file. The lock must cover the read that decided the file may go.
    pub fn remove(&self, lock: &WriteLock, id: &ItemId) -> Result<(), StoreError> {
        lock.check(&self.layout)?;
        let path = self.layout.item_path(id);
        for attempt in 0..RENAME_TRIES {
            match fs::remove_file(&path) {
                Ok(()) => return Ok(()),
                Err(e) if is_busy(&e) => {
                    if attempt + 1 < RENAME_TRIES {
                        std::thread::sleep(RENAME_PAUSE * (attempt + 1));
                    }
                }
                Err(e) => return Err(io_err(&path, e)),
            }
        }
        Err(StoreError::Busy(path.display().to_string()))
    }

    /// Moves an item's file to a new id; `Exists` when the target name is taken,
    /// except for a change of letter case alone.
    pub fn rename(&self, lock: &WriteLock, from: &ItemId, to: &ItemId) -> Result<(), StoreError> {
        lock.check(&self.layout)?;
        let src = self.layout.item_path(from);
        let dst = self.layout.item_path(to);
        fs::metadata(&src).map_err(|e| io_err(&src, e))?;
        let case_only = src.to_string_lossy().eq_ignore_ascii_case(&dst.to_string_lossy());
        let blocked = if case_only { clobbers(&dst, &src)? } else { taken(&dst)? };
        if blocked {
            return Err(StoreError::Exists(to.to_string()));
        }
        if let Some(dir) = dst.parent() {
            fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
        }
        rename_retry(&src, &dst)
    }
}
