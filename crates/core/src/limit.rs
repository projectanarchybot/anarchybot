//! How much each may do in a span of time.

use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

const A_MINUTE: Duration = Duration::from_secs(60);
const COUNTS: usize = 256;

/// Counts what each does, told apart by an id. The counts are a fixed number, shared by hash:
/// whoever makes ids up takes no more memory, and learns nothing about which exist.
#[derive(Debug)]
pub struct Limit {
    most: u32,
    span: Duration,
    hasher: RandomState,
    counts: Mutex<[Option<(Instant, u32)>; COUNTS]>,
}

impl Limit {
    /// Takes `most` of each in a minute.
    #[must_use]
    pub fn new(most: u32) -> Self {
        Self::within(most, A_MINUTE)
    }

    /// Takes `most` of each in a `span`.
    #[must_use]
    pub fn within(most: u32, span: Duration) -> Self {
        Self {
            most,
            span,
            hasher: RandomState::new(),
            counts: Mutex::new([None; COUNTS]),
        }
    }

    /// Counts one more.
    ///
    /// # Errors
    ///
    /// Says how long until there may be one, when there were too many.
    pub fn admit(&self, id: &str, now: Instant) -> Result<(), Duration> {
        let at = usize::try_from(self.hasher.hash_one(id) % COUNTS as u64).unwrap_or_default();
        // Nothing done under this lock can panic halfway.
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, count) = counts[at]
            .filter(|(since, _)| now.duration_since(*since) < self.span)
            .unwrap_or((now, 0));
        if count >= self.most {
            return Err(self.span - now.duration_since(since));
        }
        counts[at] = Some((since, count + 1));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_many_a_minute_for_each() {
        let limit = Limit::new(30);
        let now = Instant::now();
        for _ in 0..30 {
            assert_eq!(limit.admit("one", now), Ok(()));
        }

        let later = now + Duration::from_secs(45);
        assert_eq!(limit.admit("one", later), Err(Duration::from_secs(15)));
        assert_eq!(limit.admit("one", now + A_MINUTE), Ok(()));
    }
}
