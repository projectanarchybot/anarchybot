//! Temporary: where the time of the first seconds goes.

use std::{
    fmt::Write as _,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const SECONDS: usize = 16;
pub const NAMES: [&str; 12] = [
    "read: waiting for a thread",
    "read: opening a connection",
    "read: on a fresh connection",
    "read: on a kept connection",
    "write: asked to saved",
    "write: one batch",
    "process: spawn",
    "workspace: common",
    "workspace: everybody",
    "tab: a request handled",
    "tab: frame bytes",
    "runtime: a tick late",
];

static BEGAN: OnceLock<Instant> = OnceLock::new();
static CELLS: [AtomicU64; SECONDS * NAMES.len() * 3] =
    [const { AtomicU64::new(0) }; SECONDS * NAMES.len() * 3];

pub fn begin() {
    let _ = BEGAN.set(Instant::now());
}

pub fn note(what: usize, took: Duration) {
    add(what, u64::try_from(took.as_micros()).unwrap_or(u64::MAX));
}

pub fn add(what: usize, amount: u64) {
    let Some(began) = BEGAN.get() else {
        return;
    };
    let second = usize::try_from(began.elapsed().as_secs()).unwrap_or(SECONDS);
    let at = (second.min(SECONDS - 1) * NAMES.len() + what) * 3;
    CELLS[at].fetch_add(1, Ordering::Relaxed);
    CELLS[at + 1].fetch_add(amount, Ordering::Relaxed);
    CELLS[at + 2].fetch_max(amount, Ordering::Relaxed);
}

/// Per second: how many, their sum and the largest, in microseconds or bytes.
#[must_use]
pub fn report() -> String {
    let mut said = String::new();
    for (what, name) in NAMES.iter().enumerate() {
        let _ = writeln!(said, "probe: {name} (second: count sum max)");
        for second in 0..SECONDS {
            let at = (second * NAMES.len() + what) * 3;
            let of = |one: usize| CELLS[at + one].load(Ordering::Relaxed);
            if of(0) > 0 {
                let _ = writeln!(said, "probe:   {second:>2}: {} {} {}", of(0), of(1), of(2));
            }
        }
    }
    said
}
