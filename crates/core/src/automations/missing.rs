//! What did not happen: something that had to come by a day of the week or of the month, counted
//! in the time of the person, once for each period.

use anarchy_store::{Expecting, Missing, PastVerdict, Period, Tally};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use serde_json::{Map, Value};

use crate::{CoreError, Inner, items::schedule, log};

/// One of the days by which it has to happen, with the one before it, where its period began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Deadline {
    pub(super) began: i64,
    pub(super) at: i64,
}

/// The latest day that is over at `now`, and the next one.
pub(super) fn deadlines(missing: Missing, zone: &TimeZone, now: i64) -> Option<(Deadline, i64)> {
    let today = schedule::local(zone, now)?.date();
    let days: Vec<i64> = (-3..=2)
        .filter_map(|ahead| moment(missing, zone, day_of(missing, today, ahead)?))
        .collect();
    let latest = days.iter().rposition(|day| *day <= now)?;
    let began = *days.get(latest.checked_sub(1)?)?;
    let at = days[latest];
    Some((Deadline { began, at }, *days.get(latest + 1)?))
}

/// The day of the week or of the month that is `ahead` periods from the one of `today`.
fn day_of(missing: Missing, today: Date, ahead: i64) -> Option<Date> {
    if missing.every == Period::Week {
        let weekday = i64::from(today.weekday().to_monday_one_offset());
        let away = i64::from(missing.day) - weekday + 7 * ahead;
        return today.checked_add(away.days()).ok();
    }
    let first = today.first_of_month().checked_add(ahead.months()).ok()?;
    let day = i8::try_from(missing.day).ok()?.min(first.days_in_month());
    Date::new(first.year(), first.month(), day).ok()
}

/// The hour asked for, or the end of the day.
fn moment(missing: Missing, zone: &TimeZone, day: Date) -> Option<i64> {
    let local = match missing.hour {
        Some(hour) => day.at(i8::try_from(hour).ok()?, 0, 0, 0),
        None => day.tomorrow().ok()?.at(0, 0, 0, 0),
    };
    schedule::instant(zone, local)
}

/// Whether anything of it came between the start of a period and its day.
pub(super) fn came(events: &Tally, deadline: Deadline) -> bool {
    events.entries.iter().any(|event| {
        event.verdict != PastVerdict::No && event.at > deadline.began && event.at <= deadline.at
    })
}

/// Whether what happened in a period is known: of what is only kept while somebody listens, only
/// of a period that began after someone did.
pub(super) fn is_known(events: &Tally, deadline: Deadline) -> bool {
    events.since.is_none_or(|since| since <= deadline.began)
}

impl Inner {
    /// Settles each day that is over: what did not come by it is noted to be run.
    pub(super) async fn note_missing(
        self: &std::sync::Arc<Self>,
        now: i64,
    ) -> Result<(), CoreError> {
        for expecting in self.store.expecting().await? {
            // One that cannot be looked at, as of a mail server that does not answer, is tried
            // again at the next time the clock wakes, and holds no other back.
            if let Err(error) = self.note_one_missing(expecting, now).await {
                log("could not see whether something happened", &error);
            }
        }
        Ok(())
    }

    async fn note_one_missing(
        self: &std::sync::Arc<Self>,
        expecting: Expecting,
        now: i64,
    ) -> Result<(), CoreError> {
        let Expecting {
            automation,
            since,
            through,
        } = expecting;
        let Some(missing) = automation.plan.missing else {
            return Ok(());
        };
        let person = automation.person_id;
        let (zone, _) = self.zone_of(Some(person.clone())).await?;
        let Some((deadline, _)) = deadlines(missing, &zone, now) else {
            return Ok(());
        };
        if deadline.at <= since.max(through) {
            return Ok(());
        }
        let plan = automation.plan;
        let id = plan.id.clone();
        let data = told(&zone, &plan.event, deadline, &plan.with);
        let events = self
            .events_of_time(person, plan, deadline.began, deadline.at)
            .await?;
        let data = (is_known(&events, deadline) && !came(&events, deadline)).then_some(data);
        let tell = data.is_some();
        self.store.settle_day(id, deadline.at, data, now).await?;
        if tell {
            self.rescheduled.notify_one();
        }
        Ok(())
    }

    /// When the next day of some automation is over, but for those already looked at.
    pub(super) async fn next_missing(&self, through: i64) -> Result<Option<i64>, CoreError> {
        let mut next = None;
        for expecting in self.store.expecting().await? {
            let Some(missing) = expecting.automation.plan.missing else {
                continue;
            };
            let person = expecting.automation.person_id;
            let (zone, _) = self.zone_of(Some(person)).await?;
            let Some((latest, following)) = deadlines(missing, &zone, crate::now()) else {
                continue;
            };
            let waits = latest.at > expecting.since.max(expecting.through) && latest.at > through;
            let at = if waits { latest.at } else { following };
            next = Some(next.map_or(at, |next: i64| next.min(at)));
        }
        Ok(next)
    }
}

/// What the bot is told of what did not come.
fn told(
    zone: &TimeZone,
    event: &str,
    deadline: Deadline,
    with: &std::collections::BTreeMap<String, String>,
) -> Map<String, Value> {
    let local = |at| {
        schedule::local(zone, at)
            .map(|local| local.strftime("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default()
    };
    let own = [
        ("nothing_happened_of", event.to_owned()),
        ("between", local(deadline.began)),
        ("and", local(deadline.at)),
    ];
    let with = with.iter().map(|(name, value)| (name.as_str(), value));
    own.iter()
        .map(|(name, value)| (*name, value))
        .chain(with)
        .map(|(name, value)| (name.to_owned(), Value::from(value.as_str())))
        .collect()
}
