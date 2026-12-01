//! `/api/code/native`: GET is the current or last pass, POST starts one in the background.
//!
//! One pass runs at a time. Each step updates the shared status and goes out as `event: native`
//! with the whole status, so a page opened mid-pass catches up from GET and then follows events.
//!
//! The watcher also starts passes by itself: [`Auto`] waits until the files of a repo have been
//! quiet for [`SETTLE`], then runs the pass for that repo. A repo that changes while a pass runs
//! is queued once and runs after it.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use carvestone_engine::api::CodeEvent;
use carvestone_engine::code_native::{
    NativeQuery, NativeReport, NativeStatus, native_queue, native_running, native_stale_repos, native_take_queued,
    native_with,
};
use carvestone_engine::{EngineError, ErrorKind, Repo};

use crate::AppState;
use crate::error::ApiError;
use crate::events::{Bus, Change};

/// A repo's pass starts after its files have been quiet this long.
const SETTLE: Duration = Duration::from_secs(30);
/// A pass that finds another one running asks again after this long.
const RETRY: Duration = Duration::from_secs(15);

/// The status every request and the running pass share.
#[derive(Clone, Default)]
pub(crate) struct Native(Arc<Mutex<NativeStatus>>);

impl Native {
    fn lock(&self) -> MutexGuard<'_, NativeStatus> {
        // A pass that panicked leaves a status worth showing; take it as it is.
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Changes the status and returns a copy to publish.
    fn update(&self, change: impl FnOnce(&mut NativeStatus)) -> NativeStatus {
        let mut status = self.lock();
        change(&mut status);
        status.clone()
    }

    /// Marks a new pass as running, or `None` when one runs already.
    fn begin(&self) -> Option<NativeStatus> {
        let mut status = self.lock();
        if status.running {
            return None;
        }
        status.start();
        Some(status.clone())
    }
}

/// Runs a pass on this thread, publishing each step.
fn run(repo: &Repo, bus: &Bus, native: &Native, query: &NativeQuery) -> Result<NativeReport, EngineError> {
    native_with(repo, query, &mut |step| {
        let now = native.update(|status| status.push(step));
        bus.publish(Change::Native(now));
    })
}

/// Records how a pass ended and tells the clients that the code answers may have changed.
fn finish(repo: &Repo, bus: &Bus, native: &Native, result: Result<NativeReport, String>) {
    let ok = result.is_ok();
    let last = native.update(|status| status.finish(result));
    bus.publish(Change::Native(last));
    if ok {
        // Code answers may have changed; the paths are unknown, so every code query refetches.
        if let Some(gate) = repo.freshness() {
            gate.touch();
        }
        bus.publish(Change::Code(CodeEvent { paths: Vec::new() }));
    }
}

/// How one automatic pass went.
enum Outcome {
    /// Nothing was stale in the repo, or no pass ever ran: nothing to do.
    Skipped,
    /// Another pass runs; ask again later.
    Busy,
    /// The pass ended; these repos were asked for while it ran.
    Done(Vec<String>),
}

/// Runs the pass for the repo folder `name` if its native edges are out of date and no other
/// pass runs.
fn pass(repo: &Repo, bus: &Bus, native: &Native, name: &str) -> Outcome {
    if native_running(repo) {
        return Outcome::Busy;
    }
    match native_stale_repos(repo, None) {
        Ok(stale) if stale.iter().any(|one| one == name) => {}
        _ => return Outcome::Skipped,
    }
    let Some(first) = native.begin() else {
        return Outcome::Busy;
    };
    bus.publish(Change::Native(first));
    eprintln!("native: refreshing exact links of {}", shown(name));
    let query = NativeQuery {
        repo: Some(name.to_string()),
        ..NativeQuery::default()
    };
    let result = run(repo, bus, native, &query);
    if matches!(result, Err(EngineError::Conflict(_))) {
        // Another process took the lock first.
        let last = native.update(|status| status.running = false);
        bus.publish(Change::Native(last));
        return Outcome::Busy;
    }
    match &result {
        Ok(report) => eprintln!(
            "native: refreshed {} in {} s, {} exact edges",
            shown(name),
            report.millis / 1000,
            report.edges
        ),
        Err(err) => eprintln!("native: refreshing {} failed: {err}", shown(name)),
    }
    finish(repo, bus, native, result.map_err(|err| err.to_string()));
    Outcome::Done(native_take_queued(repo).unwrap_or_default())
}

/// The folder as a person reads it: the root repo has no name.
fn shown(name: &str) -> &str {
    if name.is_empty() { "the root repo" } else { name }
}

#[derive(Default)]
struct Plan {
    /// When each repo's pass is due.
    due: BTreeMap<String, Instant>,
    closed: bool,
}

/// Starts the passes the watcher asks for; dropping it stops its thread.
pub(crate) struct Auto {
    plan: Arc<(Mutex<Plan>, Condvar)>,
}

impl Auto {
    pub(crate) fn start(repo: Repo, bus: Bus, native: Native) -> std::io::Result<Auto> {
        let plan = Arc::new((Mutex::new(Plan::default()), Condvar::new()));
        let shared = Arc::clone(&plan);
        std::thread::Builder::new()
            .name("stone-native".to_string())
            .spawn(move || work(&repo, &bus, &native, &shared))?;
        Ok(Auto { plan })
    }

    /// Files of these repo folders changed: each repo's pass is due `SETTLE` from now, so more
    /// edits before then push it back and two close edits make one pass.
    pub(crate) fn touched(&self, names: impl IntoIterator<Item = String>) {
        let (lock, wake) = &*self.plan;
        let mut plan = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let at = Instant::now() + SETTLE;
        for name in names {
            plan.due.insert(name, at);
        }
        wake.notify_all();
    }
}

impl Drop for Auto {
    fn drop(&mut self) {
        let (lock, wake) = &*self.plan;
        lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).closed = true;
        wake.notify_all();
    }
}

/// The thread of [`Auto`]: waits for the earliest due repo, runs its pass, repeats.
fn work(repo: &Repo, bus: &Bus, native: &Native, shared: &(Mutex<Plan>, Condvar)) {
    let (lock, wake) = shared;
    let mut plan = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    loop {
        if plan.closed {
            return;
        }
        let next = plan
            .due
            .iter()
            .min_by_key(|(_, at)| **at)
            .map(|(name, at)| (name.clone(), *at));
        let Some((name, at)) = next else {
            plan = wake.wait(plan).unwrap_or_else(|poisoned| poisoned.into_inner());
            continue;
        };
        let now = Instant::now();
        if at > now {
            plan = wake
                .wait_timeout(plan, at - now)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
            continue;
        }
        plan.due.remove(&name);
        drop(plan);
        let outcome = pass(repo, bus, native, &name);
        plan = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match outcome {
            Outcome::Skipped => {}
            Outcome::Busy => {
                plan.due.entry(name).or_insert_with(|| Instant::now() + RETRY);
            }
            Outcome::Done(queued) => {
                for name in queued {
                    plan.due.entry(name).or_insert_with(Instant::now);
                }
            }
        }
    }
}

pub(crate) async fn status(State(state): State<AppState>) -> Json<NativeStatus> {
    Json(state.native.lock().clone())
}

pub(crate) async fn start(State(state): State<AppState>) -> Result<(StatusCode, Json<NativeStatus>), ApiError> {
    let Some(first) = state.native.begin() else {
        return Err(ApiError::new(
            ErrorKind::Conflict,
            "code links are already being made exact; wait for that pass to end",
        ));
    };
    state.bus.publish(Change::Native(first.clone()));

    let pass_state = state.clone();
    let job = tokio::task::spawn_blocking(move || {
        run(
            &pass_state.repo,
            &pass_state.bus,
            &pass_state.native,
            &NativeQuery::default(),
        )
        .map_err(|err| err.to_string())
    });
    let done = state.clone();
    tokio::spawn(async move {
        let result = job
            .await
            .unwrap_or_else(|err| Err(format!("the pass stopped unexpectedly: {err}")));
        finish(&done.repo, &done.bus, &done.native, result);
        // Repos asked for while it ran take their turn, one after another.
        let queued = native_take_queued(&done.repo).unwrap_or_default();
        for name in queued {
            let next = done.clone();
            let again = name.clone();
            let outcome = tokio::task::spawn_blocking(move || pass(&next.repo, &next.bus, &next.native, &name)).await;
            if !matches!(outcome, Ok(Outcome::Done(_) | Outcome::Skipped)) {
                native_queue(&done.repo, &[again]);
            }
        }
    });
    Ok((StatusCode::ACCEPTED, Json(first)))
}
