//! How long is waited for what says nothing and for what is down, all in one place.

use std::time::Duration;

/// How long an engine may say nothing, by the kind of work it is at.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    /// The model thinking or writing.
    pub model: Duration,
    /// The conversation being summarized.
    pub summary: Duration,
    /// A tool in use.
    pub tool: Duration,
    /// What a command is given beyond its own limit.
    pub command_margin: Duration,
    /// The limit of a command that names none: the longest the tools let one have.
    pub command: Duration,
    /// A minute of the time a run of a routine may take.
    pub run_minute: Duration,
    /// A use of a tool that took this long waited for something: doing it again is not going
    /// round.
    pub long_use: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        const MINUTE: u64 = 60;
        let minutes = |minutes: u64| Duration::from_secs(minutes * MINUTE);
        Self {
            model: minutes(10),
            summary: minutes(15),
            tool: minutes(6),
            command_margin: minutes(3),
            command: minutes(10),
            run_minute: minutes(1),
            long_use: Duration::from_secs(30),
        }
    }
}

/// When a quiet conversation is summarized.
#[derive(Debug, Clone, Copy)]
pub struct Summaries {
    /// How long it must have been quiet.
    pub after: Duration,
    /// How long, for one so long that it would be summed up on the person's return anyway.
    pub due_after: Duration,
    /// Past this long quiet, the service may have forgotten the beginning.
    pub too_late: Duration,
    /// Only one at least this big pays for its summary.
    pub least_tokens: u64,
}

impl Default for Summaries {
    fn default() -> Self {
        Self {
            after: Duration::from_secs(45 * 60),
            due_after: Duration::from_secs(5 * 60),
            too_late: Duration::from_secs(58 * 60),
            least_tokens: 40_000,
        }
    }
}

/// The growing pauses between tries while a service is down.
#[derive(Debug, Clone, Copy)]
pub struct Retries {
    pub first: Duration,
    pub longest: Duration,
    /// After this long, the person is told it failed.
    pub give_up_after: Duration,
}

impl Default for Retries {
    fn default() -> Self {
        Self {
            first: Duration::from_secs(30),
            longest: Duration::from_secs(60 * 60),
            give_up_after: Duration::from_secs(24 * 60 * 60),
        }
    }
}

impl Retries {
    /// How long until the try after `tries` of them, when it has been down for `down_for`. `None`
    /// once that is too long.
    pub(crate) fn pause(&self, tries: u32, down_for: Duration) -> Option<Duration> {
        if down_for >= self.give_up_after {
            return None;
        }
        let doubled = self.first.saturating_mul(1 << tries.min(16));
        Some(doubled.min(self.longest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pauses_grow_up_to_a_day() {
        let retries = Retries::default();
        let seconds = |tries| {
            retries
                .pause(tries, Duration::ZERO)
                .map(|pause| pause.as_secs())
        };

        assert_eq!(
            [0, 1, 2, 6, 7, 40].map(seconds),
            [30, 60, 120, 1920, 3600, 3600].map(Some)
        );
        assert_eq!(retries.pause(1, retries.give_up_after), None);
    }
}
