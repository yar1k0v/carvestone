//! Keeps a long-running server from refreshing the index on every read.
//!
//! A refresh walks every code file and asks git for HEAD, which costs far more than most reads.
//! The CLI pays it once per run; a server gets dozens of reads per page. A `Freshness` attached to
//! the repo (`Repo::with_freshness`) lets one refresh serve them all: concurrent reads wait for
//! the same run, and later reads skip it until something says the tree moved.

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::refresh::RefreshReport;
use crate::repo::{EngineError, Repo};

/// The last refresh that finished.
#[derive(Debug, Clone, Copy)]
struct Done {
    at: Instant,
    /// The value of `dirty` when that refresh started.
    dirty: u64,
    /// The history cache was whole.
    history: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Fresh,
    /// Past its age: good enough to answer from, but worth checking.
    Aged,
    Stale,
}

/// A value and the `generation` it was computed at.
type Kept = (u64, Arc<dyn Any + Send + Sync>);

/// When a repo's index needs another refresh.
#[derive(Debug)]
pub struct Freshness {
    max_age: Duration,
    /// A file watcher reports changes, so age alone never makes a read wait.
    watched: bool,
    /// Bumped by `invalidate`: the tree is known to have moved.
    dirty: AtomicU64,
    /// Bumped whenever an answer may differ; caches of answers key on it.
    generation: AtomicU64,
    done: Mutex<Option<Done>>,
    /// Held for the length of a refresh, so only one runs.
    running: Arc<Mutex<()>>,
    /// What was computed at one `generation` and holds until the next, by name.
    kept: Mutex<HashMap<&'static str, Kept>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // The guarded values stay valid whatever a panicking refresh left behind.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Freshness {
    /// `max_age` bounds how late a change nothing reports (a new commit) shows up. With `watched`
    /// a read past that age is answered at once and the refresh runs behind it; without, it waits.
    pub fn new(max_age: Duration, watched: bool) -> Arc<Freshness> {
        Arc::new(Freshness {
            max_age,
            watched,
            dirty: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            done: Mutex::new(None),
            running: Arc::new(Mutex::new(())),
            kept: Mutex::new(HashMap::new()),
        })
    }

    /// What `make` computes, once per `generation`: the file list, the repos, the items. Only a
    /// watched gate keeps it, since its watcher says when the tree moved; any other gate computes
    /// it every time.
    pub(crate) fn kept<T: Any + Send + Sync, E>(
        &self,
        name: &'static str,
        make: impl FnOnce() -> Result<T, E>,
    ) -> Result<Arc<T>, E> {
        if !self.watched {
            return make().map(Arc::new);
        }
        // Read before the work: a change during it leaves the value under the old generation,
        // and the next read computes it again.
        let generation = self.generation();
        let held = locked(&self.kept)
            .get(name)
            .filter(|(at, _)| *at == generation)
            .and_then(|(_, value)| Arc::clone(value).downcast::<T>().ok());
        if let Some(value) = held {
            return Ok(value);
        }
        let value = Arc::new(make()?);
        let any: Arc<dyn Any + Send + Sync> = value.clone();
        locked(&self.kept).insert(name, (generation, any));
        Ok(value)
    }

    /// A gate whose index something else has just brought up to date: a running server vouched
    /// for it, so the reads of this process skip their own refresh.
    pub fn current(max_age: Duration, history: bool) -> Arc<Freshness> {
        let gate = Freshness::new(max_age, false);
        *locked(&gate.done) = Some(Done {
            at: Instant::now(),
            dirty: 0,
            history,
        });
        gate
    }

    /// Brings the index up to date and returns only when it is: unlike `through`, an aged index
    /// is refreshed before the answer too. Returns whether the history cache is whole.
    pub fn settle(self: &Arc<Self>, repo: &Repo) -> Result<bool, EngineError> {
        if self.state() != State::Fresh {
            let running = Arc::clone(&self.running);
            let _one = locked(&running);
            if self.state() != State::Fresh {
                let dirty = self.dirty.load(Ordering::SeqCst);
                let report = crate::refresh::refresh_unguarded(repo)?;
                self.record(dirty, &report);
            }
        }
        Ok(locked(&self.done).is_some_and(|done| done.history))
    }

    /// The tree moved: the next read refreshes first, and cached answers are out of date.
    pub fn invalidate(&self) {
        self.dirty.fetch_add(1, Ordering::SeqCst);
        self.touch();
    }

    /// Answers may differ although the files did not; the index itself need not refresh.
    pub fn touch(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Changes whenever a cached answer may no longer hold.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    /// A file watcher reports changes to this gate, so what `kept` holds stays true.
    pub(crate) fn is_watched(&self) -> bool {
        self.watched
    }

    /// The index needs no refresh right now.
    pub fn is_current(&self) -> bool {
        self.state() == State::Fresh
    }

    fn state(&self) -> State {
        match *locked(&self.done) {
            Some(done) if done.dirty == self.dirty.load(Ordering::SeqCst) => {
                if done.at.elapsed() < self.max_age {
                    State::Fresh
                } else {
                    State::Aged
                }
            }
            _ => State::Stale,
        }
    }

    /// Whether the history cache was whole at the last refresh; `None` when that says nothing.
    pub(crate) fn history_complete(&self) -> Option<bool> {
        match self.state() {
            State::Fresh => locked(&self.done).map(|done| done.history),
            State::Aged if self.watched => locked(&self.done).map(|done| done.history),
            State::Aged | State::Stale => None,
        }
    }

    fn record(&self, dirty: u64, report: &RefreshReport) {
        *locked(&self.done) = Some(Done {
            at: Instant::now(),
            dirty,
            history: report.git_complete,
        });
        if report.changed + report.removed + report.code_changed + report.git_commits > 0 {
            self.touch();
        }
    }

    /// Runs `work` unless the index is known to be current. `work` is the whole refresh.
    pub(crate) fn through(
        self: &Arc<Self>,
        repo: &Repo,
        work: impl FnOnce() -> Result<RefreshReport, EngineError>,
    ) -> Result<RefreshReport, EngineError> {
        match self.state() {
            State::Fresh => return Ok(RefreshReport::default()),
            State::Aged if self.watched => {
                self.refresh_behind(repo);
                return Ok(RefreshReport::default());
            }
            State::Aged | State::Stale => {}
        }
        let running = Arc::clone(&self.running);
        let _one = locked(&running);
        // The refresh this read waited for may be the one it needed.
        if self.state() == State::Fresh {
            return Ok(RefreshReport::default());
        }
        let dirty = self.dirty.load(Ordering::SeqCst);
        let report = work()?;
        self.record(dirty, &report);
        Ok(report)
    }

    /// Starts a refresh on its own thread, unless one is already running.
    fn refresh_behind(self: &Arc<Self>, repo: &Repo) {
        if self.running.try_lock().is_err() {
            return;
        }
        let gate = Arc::clone(self);
        let repo = repo.clone();
        std::thread::spawn(move || {
            let running = Arc::clone(&gate.running);
            let Ok(_one) = running.try_lock() else { return };
            let dirty = gate.dirty.load(Ordering::SeqCst);
            // A failed refresh leaves the age as it was, so the next read tries again.
            if let Ok(report) = crate::refresh::refresh_unguarded(&repo) {
                gate.record(dirty, &report);
            }
        });
    }
}
