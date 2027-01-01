//! An error the person sees carries a short code they can tell someone, and the same code is in
//! the record of the server. What is recorded is what failed, never the words of a conversation,
//! an address, a key or the name of a file. How many there were of each kind is also counted,
//! by day and in numbers alone, and saved from time to time.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use anarchy_core::{CoreError, now};
use anarchy_store::{ErrorCount, StoreError, file_number};
use jiff::Timestamp;
use uuid::Uuid;

/// The ones kept for the report.
const KEPT: usize = 200;
/// Without the letters and digits that are taken for one another.
const LETTERS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const LENGTH: usize = 6;
const DAY: i64 = 24 * 60 * 60 * 1000;

/// A command the server refused by itself, and what has no kind of its own.
pub(crate) const REFUSED: u16 = 2;
const OTHER: u16 = 1;

struct Failure {
    at: i64,
    code: String,
    cause: String,
}

static RECENT: Mutex<VecDeque<Failure>> = Mutex::new(VecDeque::new());
static COUNT: AtomicU64 = AtomicU64::new(0);
static UNSAVED: Mutex<Tally> = Mutex::new(Tally(BTreeMap::new()));

/// How many there were of each number on each day of UTC, not yet saved.
struct Tally(BTreeMap<(i64, u16), u32>);

impl Tally {
    fn add(&mut self, day: i64, number: u16, count: u32) {
        let counted = self.0.entry((day, number)).or_default();
        *counted = counted.saturating_add(count);
    }

    fn take(&mut self) -> Vec<ErrorCount> {
        std::mem::take(&mut self.0)
            .into_iter()
            .map(|((day, code), count)| ErrorCount {
                day,
                version: env!("CARGO_PKG_VERSION").to_owned(),
                code,
                count,
            })
            .collect()
    }
}

fn unsaved() -> MutexGuard<'static, Tally> {
    UNSAVED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The day of UTC of a moment, as errors are counted by.
pub(crate) fn day_of(at: i64) -> i64 {
    at.div_euclid(DAY)
}

/// What was counted since it was last taken.
pub(crate) fn take_counted() -> Vec<ErrorCount> {
    unsaved().take()
}

/// What could not be saved waits for the next time.
pub(crate) fn put_back(counted: Vec<ErrorCount>) {
    let mut tally = unsaved();
    for one in counted {
        tally.add(one.day, one.code, one.count);
    }
}

/// The number a failure is counted by, one for each kind: the record says more, and only the
/// number leaves the server.
pub(crate) fn number(error: &CoreError) -> u16 {
    match error {
        CoreError::Store(error) => error.number(),
        CoreError::Files(error) => file_number(error),
        CoreError::Voice(_) => 30,
        CoreError::Crypto => 40,
        CoreError::Unanswered => 50,
        CoreError::Git(_) => 60,
        _ => OTHER,
    }
}

/// How many there were since the server started.
pub(crate) fn count() -> u64 {
    COUNT.load(Ordering::Relaxed)
}

/// What failed in an error of the team, safe to write down.
pub(crate) fn cause(error: &CoreError) -> String {
    match error {
        CoreError::Store(error) => error.cause(),
        CoreError::Files(error) => format!("files: {:?}", error.kind()),
        CoreError::Voice(_) => "voice".to_owned(),
        CoreError::Crypto => "secrets".to_owned(),
        CoreError::Unanswered => "engine".to_owned(),
        CoreError::Git(_) => "git".to_owned(),
        _ => "other".to_owned(),
    }
}

/// Records a failure, counts it by its `number` and gives the code to say it by. `cause` has to
/// be safe to write down.
pub(crate) fn note(number: u16, cause: String) -> String {
    let code: String = Uuid::new_v4()
        .as_bytes()
        .iter()
        .take(LENGTH)
        .map(|byte| char::from(LETTERS[usize::from(*byte) % LETTERS.len()]))
        .collect();
    tracing::error!(code, cause, "a request failed");
    COUNT.fetch_add(1, Ordering::Relaxed);
    unsaved().add(day_of(now()), number, 1);
    let mut recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    if recent.len() == KEPT {
        recent.pop_front();
    }
    recent.push_back(Failure {
        at: now(),
        code: code.clone(),
        cause,
    });
    code
}

/// The text of the report, which the person reads before giving it to anybody.
pub(crate) fn report(about: &[String]) -> String {
    let recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    let mut lines = vec![
        format!("anarchy-bot {}", env!("CARGO_PKG_VERSION")),
        format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
    ];
    lines.extend_from_slice(about);
    lines.push(format!("errors since the start: {}", count()));
    let failures = recent.iter().map(|failure| {
        let Failure { at, code, cause } = failure;
        format!("{} {code} {cause}", when(*at))
    });
    lines.extend(failures);
    lines.push(String::new());
    lines.join("\n")
}

/// A time as the report writes it, in UTC.
pub(crate) fn when(at: i64) -> String {
    Timestamp::from_millisecond(at)
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use std::io;

    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn what_is_recorded_of_a_failure_names_no_file() -> Result<()> {
        let error = io::Error::new(io::ErrorKind::PermissionDenied, "/home/ana/segredo.txt");
        let error = CoreError::from(error);
        let code = note(number(&error), cause(&error));
        ensure!(code.len() == LENGTH, "{code}");
        let report = report(&[]);
        ensure!(
            report.contains(&format!("{code} files: PermissionDenied")),
            "{report}"
        );
        ensure!(!report.contains("segredo"), "{report}");
        Ok(())
    }

    /// Catches: errors of two days or two kinds counted together, and what could not be saved
    /// lost.
    #[test]
    fn errors_are_counted_by_day_and_number_until_saved() -> Result<()> {
        let mut tally = Tally(BTreeMap::new());
        tally.add(day_of(DAY - 1), 22, 1);
        tally.add(day_of(DAY), 22, 1);
        tally.add(day_of(DAY), 22, 2);
        tally.add(day_of(DAY), number(&CoreError::Unanswered), 1);
        let counted = tally.take();
        let told: Vec<_> = counted
            .iter()
            .map(|one| (one.day, one.code, one.count))
            .collect();
        ensure!(told == [(0, 22, 1), (1, 22, 3), (1, 50, 1)], "{told:?}");
        ensure!(tally.take().is_empty());
        Ok(())
    }
}
