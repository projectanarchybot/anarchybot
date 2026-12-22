//! Slows down whoever guesses the code. One count for the whole server: a guesser can change its
//! address at will.

use std::time::{Duration, Instant};

/// Wrong tries before there is any wait.
const TRIES: u32 = 5;
const FIRST_WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);

/// The time is given by the caller, so that it can be tested without waiting for it.
#[derive(Debug, Default)]
pub(crate) struct Lockout {
    wrong: u32,
    until: Option<Instant>,
}

impl Lockout {
    /// How long until the next try, when there is a wait.
    pub(crate) fn wait(&self, now: Instant) -> Option<Duration> {
        let left = self.until?.saturating_duration_since(now);
        (!left.is_zero()).then_some(left)
    }

    pub(crate) fn wrong(&mut self, now: Instant) {
        self.wrong = self.wrong.saturating_add(1);
        let Some(doublings) = self.wrong.checked_sub(TRIES) else {
            return;
        };
        let factor = 1_u32.checked_shl(doublings).unwrap_or(u32::MAX);
        let wait = FIRST_WAIT.saturating_mul(factor).min(LONGEST_WAIT);
        self.until = Some(now + wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_after_five_and_doubles_up_to_a_quarter_of_an_hour() {
        let mut lockout = Lockout::default();
        let mut now = Instant::now();
        for _ in 1..TRIES {
            lockout.wrong(now);
            assert_eq!(lockout.wait(now), None);
        }
        for seconds in [30, 60, 120, 240, 480, 900, 900] {
            lockout.wrong(now);
            let wait = Duration::from_secs(seconds);
            assert_eq!(lockout.wait(now), Some(wait));
            now += wait;
            assert_eq!(lockout.wait(now), None);
        }
    }
}
