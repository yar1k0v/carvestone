//! One sync at a time per graph: a lock file beside the graph folder, created exclusively.
//! It holds the process id and the time of the holder, so a lock left by a process that died is taken over.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};

/// A lock this old is taken over even when its process seems to run. The holder renews the time as it works.
const STALE: Duration = Duration::from_secs(300);
/// A lock with no readable content this old was left by a process that died while writing it.
const UNWRITTEN: Duration = Duration::from_secs(10);
/// How often a waiting process looks at the lock, and how often it asks whether the holder still runs.
const POLL: Duration = Duration::from_millis(100);
const ASK: Duration = Duration::from_secs(2);
/// How long a lock file that can be neither created nor read is taken for one that is being deleted.
const UNCLEAR: Duration = Duration::from_secs(3);

pub struct Lock {
    path: PathBuf,
    /// The process id and a number no other lock has: what tells this lock from a later one.
    id: (u32, u128),
}

pub enum Acquire {
    /// The lock is held. waited: another process held it first, so the graph may be new by now.
    Got { lock: Lock, waited: bool },
    /// Another process still holds it after the limit.
    Busy { pid: String, seconds: u64 },
}

/// A name part no other process and no earlier call has: the process id and the time in nanoseconds.
pub fn unique() -> String {
    format!("{}-{}", std::process::id(), nanos())
}

fn nanos() -> u128 {
    since_epoch(SystemTime::now()).as_nanos()
}

fn since_epoch(time: SystemTime) -> Duration {
    time.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default()
}

/// path with a suffix after its last name: graph gives graph.lock.
pub fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// What a lock file says: the holder's process id, the time it wrote, its number.
fn parse(content: &str) -> Option<(u32, u64, u128)> {
    let mut parts = content.split_whitespace();
    Some((
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ))
}

impl Lock {
    /// Takes the lock of a graph, waiting up to limit for a process that holds it.
    pub fn acquire(graph: &Path, limit: Duration) -> Result<Acquire> {
        let path = beside(graph, ".lock");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| format!("cannot create {}", parent.display()))?;
        }
        let started = Instant::now();
        let cannot = || format!("cannot create the lock {}", path.display());
        // The holder that was last asked about: the lock's content, when, and the answer.
        let mut asked: Option<(String, Instant, bool)> = None;
        let mut unclear: Option<Instant> = None;
        let mut waited = false;
        loop {
            let id = (std::process::id(), nanos());
            match std::fs::File::create_new(&path) {
                Ok(mut file) => {
                    file.write_all(content(id).as_bytes()).with_context(cannot)?;
                    let lock = Self { path, id };
                    return Ok(Acquire::Got { lock, waited });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                // Windows answers "access denied" while a lock that was just released is still being deleted.
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    if unclear.get_or_insert_with(Instant::now).elapsed() > UNCLEAR {
                        return Err(e).with_context(cannot);
                    }
                    std::thread::sleep(POLL);
                    continue;
                }
                Err(e) => return Err(e).with_context(cannot),
            }
            let Ok(seen) = std::fs::read_to_string(&path) else {
                // Released between the two calls, or being deleted.
                if unclear.get_or_insert_with(Instant::now).elapsed() > UNCLEAR {
                    return Err(anyhow::anyhow!("it exists and cannot be read")).with_context(cannot);
                }
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            unclear = None;
            let holder = parse(&seen);
            let age = match holder {
                Some((_, written, _)) => since_epoch(SystemTime::now()).saturating_sub(Duration::from_secs(written)),
                None => std::fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .unwrap_or_default(),
            };
            let stale = match holder {
                None => age > UNWRITTEN,
                Some(_) if age > STALE => true,
                // No lock of this process is held here: one with its id is left from an earlier process.
                Some((pid, _, _)) if pid == std::process::id() => true,
                Some((pid, _, _)) => {
                    let known = asked
                        .as_ref()
                        .filter(|(content, at, _)| *content == seen && at.elapsed() < ASK);
                    let runs = known.map_or_else(|| alive(pid), |(_, _, runs)| *runs);
                    if known.is_none() {
                        asked = Some((seen.clone(), Instant::now(), runs));
                    }
                    !runs
                }
            };
            if stale {
                take_over(&path, &seen);
                continue;
            }
            if started.elapsed() >= limit {
                return Ok(Acquire::Busy {
                    pid: holder.map_or_else(|| "unknown".into(), |(pid, _, _)| pid.to_string()),
                    seconds: started.elapsed().as_secs(),
                });
            }
            waited = true;
            std::thread::sleep(POLL);
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// True while the lock file is still this lock: false after another process took it over as stale.
    pub fn mine(&self) -> bool {
        let content = std::fs::read_to_string(&self.path).unwrap_or_default();
        parse(&content).is_some_and(|(pid, _, number)| (pid, number) == self.id)
    }

    /// Writes the time again, so a long sync is not taken for a dead one.
    pub fn renew(&self) {
        if self.mine() {
            let _ = std::fs::write(&self.path, content(self.id));
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if self.mine() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn content(id: (u32, u128)) -> String {
    format!("{} {} {}\n", id.0, since_epoch(SystemTime::now()).as_secs(), id.1)
}

/// Removes a stale lock. Two waiting processes can both find it stale; the rename lets only one of them
/// remove it, and a lock that turns out to be a newer one is put back.
fn take_over(path: &Path, seen: &str) {
    let aside = beside(path, &format!(".stale-{}", unique()));
    if std::fs::rename(path, &aside).is_err() {
        return;
    }
    if std::fs::read_to_string(&aside).is_ok_and(|now| now != seen) {
        // hard_link never replaces a file: when a third lock exists by now, its holder keeps it.
        let _ = std::fs::hard_link(&aside, path);
    }
    let _ = std::fs::remove_file(&aside);
}

/// Whether a process with this id runs. When that cannot be asked, yes: the lock's age then decides.
#[cfg(windows)]
fn alive(pid: u32) -> bool {
    let filter = format!("PID eq {pid}");
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &filter, "/FO", "CSV", "/NH"])
        .output();
    match out {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let pid = pid.to_string();
            // "stone.exe","1234","Console","1","9,000 K"; with no such process, one line of words.
            text.lines()
                .any(|line| line.split(',').nth(1).map(|field| field.trim_matches('"')) == Some(pid.as_str()))
        }
        _ => true,
    }
}

#[cfg(not(windows))]
fn alive(pid: u32) -> bool {
    let status = std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status();
    status.map_or(true, |s| s.success())
}
