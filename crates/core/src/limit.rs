//! How much each may do in a span of time.

use std::{
    array,
    collections::hash_map::RandomState,
    hash::BuildHasher,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

const A_MINUTE: Duration = Duration::from_secs(60);
/// Rows of counts. Each id has one in each row, by a byte of its hash.
const ROWS: usize = 2;
const COUNTS: usize = 256;

type Count = Option<(Instant, u32)>;

/// Counts what each does, told apart by an id. The counts are a fixed number, shared by hash:
/// whoever makes ids up takes no more memory, and learns nothing about which exist. One who did
/// little is refused only when all of their counts are shared with others who did much.
#[derive(Debug)]
pub struct Limit {
    most: u32,
    span: Duration,
    hasher: RandomState,
    /// On the heap: there are limits inside the things built as the program starts, and on
    /// Windows the thread that builds them has little stack.
    counts: Mutex<Box<[[Count; COUNTS]; ROWS]>>,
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
            counts: Mutex::new(Box::new([[None; COUNTS]; ROWS])),
        }
    }

    /// Counts one more.
    ///
    /// # Errors
    ///
    /// Says how long until there may be one, when there were too many.
    pub fn admit(&self, id: &str, now: Instant) -> Result<(), Duration> {
        let hash = self.hasher.hash_one(id).to_le_bytes();
        // Nothing done under this lock can panic halfway.
        let mut rows = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let mine: [(Instant, u32); ROWS] = array::from_fn(|row| {
            rows[row][usize::from(hash[row])]
                .filter(|(since, _)| now.duration_since(*since) < self.span)
                .unwrap_or((now, 0))
        });
        if mine.iter().all(|(_, count)| *count >= self.most) {
            let waits = mine.map(|(since, _)| self.span - now.duration_since(since));
            return Err(waits.into_iter().min().unwrap_or(self.span));
        }
        for (row, (since, count)) in mine.into_iter().enumerate() {
            rows[row][usize::from(hash[row])] = Some((since, count + 1));
        }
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

    #[test]
    fn who_did_too_much_takes_the_place_of_almost_nobody() {
        let limit = Limit::new(30);
        let now = Instant::now();
        while limit.admit("one", now).is_ok() {}

        let others = (0..1000).filter(|other| limit.admit(&other.to_string(), now).is_ok());

        // Sharing both counts with one other is one chance in 65,536.
        assert!(others.count() > 990);
    }
}
