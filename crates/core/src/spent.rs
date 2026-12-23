//! Where the time of a turn goes while it runs, each moment counted once.

use std::mem::replace;

use anarchy_store::Times;
use tokio::time::Instant;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Phase {
    Opening,
    Thinking,
    Tools,
    Writing,
}

pub(crate) struct Clock {
    since: Instant,
    phase: Phase,
    spent: Times,
}

impl Clock {
    pub(crate) fn start() -> Self {
        Self {
            since: Instant::now(),
            phase: Phase::Opening,
            spent: Times::default(),
        }
    }

    /// What passed goes to what was being done, and `phase` is what is done from now on.
    pub(crate) fn enter(&mut self, phase: Phase) {
        let now = Instant::now();
        let passed = i64::try_from((now - self.since).as_millis()).unwrap_or(i64::MAX);
        self.since = now;
        match replace(&mut self.phase, phase) {
            Phase::Opening => self.spent.opened += passed,
            Phase::Thinking => self.spent.thought += passed,
            Phase::Tools => self.spent.tools += passed,
            // What is left of the whole turn.
            Phase::Writing => {}
        }
    }

    pub(crate) fn stop(mut self) -> Times {
        self.enter(Phase::Writing);
        self.spent
    }
}
