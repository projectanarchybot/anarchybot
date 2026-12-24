//! An error the person sees carries a short code they can tell someone, and the same code is in
//! the record of the server. What is recorded is what failed, never the words of a conversation,
//! an address, a key or the name of a file.

use std::{
    collections::VecDeque,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use anarchy_core::{CoreError, now};
use jiff::Timestamp;
use uuid::Uuid;

/// The ones kept for the report.
const KEPT: usize = 200;
/// Without the letters and digits that are taken for one another.
const LETTERS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const LENGTH: usize = 6;

struct Failure {
    at: i64,
    code: String,
    cause: String,
}

static RECENT: Mutex<VecDeque<Failure>> = Mutex::new(VecDeque::new());
static COUNT: AtomicU64 = AtomicU64::new(0);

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

/// Records a failure and gives the code to say it by. `cause` has to be safe to write down.
pub(crate) fn note(cause: String) -> String {
    let code: String = Uuid::new_v4()
        .as_bytes()
        .iter()
        .take(LENGTH)
        .map(|byte| char::from(LETTERS[usize::from(*byte) % LETTERS.len()]))
        .collect();
    tracing::error!(code, cause, "a request failed");
    COUNT.fetch_add(1, Ordering::Relaxed);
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
        let code = note(cause(&CoreError::from(error)));
        ensure!(code.len() == LENGTH, "{code}");
        let report = report(&[]);
        ensure!(
            report.contains(&format!("{code} files: PermissionDenied")),
            "{report}"
        );
        ensure!(!report.contains("segredo"), "{report}");
        Ok(())
    }
}
