//! "Cuidar sozinho": what the server does by itself in the calm hour, with no bot and no request
//! to any AI. Off as it comes. New versions of the program and of the tools keep the settings they
//! already have; this adds the freeing of room, once a night, and asks for the person only when
//! it keeps failing.

use std::sync::{Arc, Mutex, PoisonError};

use anarchy_core::now;
use jiff::{civil::Date, tz::TimeZone};

use crate::{App, care, happened::What, space, updating::night};

/// Nights in a row that failed before the person is asked for, and no more is tried.
const TRIES: u8 = 3;

#[derive(Debug, Default)]
pub(crate) struct Alone(Mutex<Nights>);

#[derive(Debug, Default, Clone, Copy)]
struct Nights {
    /// The last night something was tried.
    last: Option<Date>,
    failed: u8,
}

impl Alone {
    fn nights(&self) -> std::sync::MutexGuard<'_, Nights> {
        // Nothing done under this lock can panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether this is a night to try, which it then counts as.
    fn take(&self, now: i64, zone: &TimeZone) -> bool {
        let tonight = night(now, zone);
        let mut nights = self.nights();
        if tonight.is_none() || nights.last == tonight || nights.failed >= TRIES {
            return false;
        }
        nights.last = tonight;
        true
    }

    /// Notes how the try went. Whether the person is to be told now.
    fn ended(&self, done: bool) -> bool {
        let mut nights = self.nights();
        nights.failed = match done {
            true => 0,
            false => nights.failed.saturating_add(1),
        };
        nights.failed == TRIES
    }

    /// Tried again from the start: the person changed what is cared for.
    pub(crate) fn begin_again(&self) {
        *self.nights() = Nights::default();
    }
}

/// Frees room, when that is on, in the night and with nobody at the server.
pub(crate) async fn tidy(app: &Arc<App>) {
    let Ok(care) = app.core.care_alone().await else {
        return;
    };
    if !care.space || !care.on || !app.hub.present().is_empty() {
        return;
    }
    let busy = app.core.at_work(None).await;
    let Ok(zone) = app.core.house_zone().await else {
        return;
    };
    if !busy.is_ok_and(|bots| bots.is_empty()) || !app.alone.take(now(), &zone) {
        return;
    }
    let before = used(app);
    let done = care::clean(app).await;
    if let Err(error) = &done {
        tracing::warn!(
            error = error as &dyn std::error::Error,
            "could not free room"
        );
    }
    let freed = before
        .zip(used(app))
        .map_or(0, |(before, after)| before.saturating_sub(after));
    if freed > 0 {
        app.history.note(What::Freed { bytes: freed });
    }
    if app.alone.ended(done.is_ok()) {
        app.core.care_needs_the_person();
    }
}

fn used(app: &App) -> Option<u64> {
    space::disk(&app.folders.data).ok().map(|(used, _)| used)
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use jiff::ZonedDateTime;

    use super::*;

    fn at(local: &str) -> Result<i64> {
        let shown: ZonedDateTime = format!("{local}[UTC]").parse()?;
        Ok(shown.timestamp().as_millisecond())
    }

    #[test]
    fn once_a_night_and_only_at_night_and_not_for_ever_after_failing() -> Result<()> {
        let alone = Alone::default();
        let zone = TimeZone::UTC;
        ensure!(!alone.take(at("2027-01-01T12:00")?, &zone));
        ensure!(alone.take(at("2027-01-01T02:10")?, &zone));
        ensure!(!alone.take(at("2027-01-01T03:10")?, &zone), "once a night");
        ensure!(!alone.ended(false));
        ensure!(alone.take(at("2027-01-02T02:10")?, &zone));
        ensure!(!alone.ended(false));
        ensure!(alone.take(at("2027-01-03T02:10")?, &zone));
        ensure!(
            alone.ended(false),
            "the third night in a row asks for the person"
        );
        ensure!(
            !alone.take(at("2027-01-04T02:10")?, &zone),
            "and no more is tried"
        );
        alone.begin_again();
        ensure!(alone.take(at("2027-01-04T02:20")?, &zone));
        ensure!(!alone.ended(true));
        Ok(())
    }
}
