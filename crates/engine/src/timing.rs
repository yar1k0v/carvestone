//! Where the time of one run goes. With `STONE_TIMING=1` each stage a command passes prints one
//! line on stderr: its name, the milliseconds since the stage before it, and since the start.

use std::io::Write;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

struct Clock {
    start: Instant,
    last: Mutex<Instant>,
}

fn clock() -> Option<&'static Clock> {
    static CLOCK: OnceLock<Option<Clock>> = OnceLock::new();
    CLOCK
        .get_or_init(|| {
            let on = std::env::var_os("STONE_TIMING").is_some_and(|v| !v.is_empty() && v != "0");
            on.then(|| {
                let now = Instant::now();
                Clock {
                    start: now,
                    last: Mutex::new(now),
                }
            })
        })
        .as_ref()
}

/// Starts the clock; the first `stage` would start it too, later.
pub fn start() {
    let _ = clock();
}

/// Ends the stage `name`: prints how long it took when timing is on.
pub fn stage(name: &str) {
    let Some(clock) = clock() else { return };
    let now = Instant::now();
    let mut last = clock.last.lock().unwrap_or_else(PoisonError::into_inner);
    // Best effort: a closed stderr is no reason to fail the command.
    let _ = writeln!(
        std::io::stderr(),
        "timing: {name} {} ms (at {} ms)",
        now.duration_since(*last).as_millis(),
        now.duration_since(clock.start).as_millis()
    );
    *last = now;
}
