//! Our own calendar address: the things with a date of one person, for a phone to subscribe to.
//! Its secret is told once and only its hash is kept. Nothing sealed goes in it, nor anything of
//! another person.

use anarchy_store::{Item, ItemFilter, Period, PersonId, Repeat};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use sha2::{Digest, Sha256};

use super::{
    event::{Moment, moment_like, utc},
    ical::{Component, Property},
};
use crate::{
    Core, CoreError,
    items::schedule,
    now,
    routines::calendar::time_of_day,
    vault::{Secret, hex},
};

const SECRET_BYTES: usize = 32;
/// Things served at most, from a month back.
const MOST: u32 = 2_000;

fn hashed(secret: &str) -> Vec<u8> {
    Sha256::digest(secret.as_bytes()).to_vec()
}

impl Core {
    /// Makes the secret of the address of a person, ending the one before. It is told only here.
    ///
    /// # Errors
    ///
    /// Fails when the system has no random numbers or the database cannot be written.
    pub async fn new_calendar_feed(&self, person: PersonId) -> Result<Secret, CoreError> {
        let mut bytes = [0; SECRET_BYTES];
        getrandom::fill(&mut bytes).map_err(|_| CoreError::Crypto)?;
        let secret = Secret::new(hex(&bytes));
        let hash = hashed(secret.expose());
        self.inner
            .store
            .set_calendar_feed(person, Some(hash))
            .await?;
        Ok(secret)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn end_calendar_feed(&self, person: PersonId) -> Result<(), CoreError> {
        Ok(self.inner.store.set_calendar_feed(person, None).await?)
    }

    /// The calendar served at the address with this secret. `None` when there is no such address.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calendar_feed(&self, secret: &str) -> Result<Option<String>, CoreError> {
        let store = &self.inner.store;
        let Some(person) = store.calendar_feed(hashed(secret)).await? else {
            return Ok(None);
        };
        let from = schedule::local(&TimeZone::UTC, now())
            .and_then(|now| now.date().checked_sub(31.days()).ok());
        let filter = ItemFilter {
            from: from.map(|from| from.to_string()),
            done: Some(false),
            limit: MOST,
            ..ItemFilter::default()
        };
        let items = store.items(Some(person), filter).await?;
        let mut calendar = Component::new("VCALENDAR");
        calendar.set(Property::new("VERSION", "2.0"));
        calendar.set(Property::new("PRODID", "-//anarchy-bot//EN"));
        calendar.inner = items.iter().flat_map(events).collect();
        Ok(Some(calendar.written()))
    }
}

/// A thing as the events of a calendar: one, or one for each time of the day it repeats at.
fn events(item: &Item) -> Vec<Component> {
    let Some(day) = item.day.as_deref().and_then(schedule::date) else {
        return Vec::new();
    };
    let zone = TimeZone::get(&item.zone).unwrap_or(TimeZone::UTC);
    let times = item.repeat.as_ref().map(|repeat| repeat.times.as_slice());
    let starts: Vec<_> = match times.filter(|times| !times.is_empty()) {
        Some(times) => times
            .iter()
            .filter_map(|time| schedule::instant(&zone, day.to_datetime(time_of_day(time)?)))
            .map(Moment::At)
            .collect(),
        None => vec![item.due_at.map_or(Moment::Day(day), Moment::At)],
    };
    starts
        .into_iter()
        .enumerate()
        .map(|(number, start)| event(item, number, start, day))
        .collect()
}

fn event(item: &Item, number: usize, start: Moment, day: Date) -> Component {
    let mut event = Component::new("VEVENT");
    let identifier = format!("{}-{number}@anarchy-bot", item.id);
    event.set(Property::new("UID", identifier));
    event.set(Property::new("DTSTAMP", utc(item.changed_at)));
    event.set(Property::text("SUMMARY", &item.title));
    if !item.text.is_empty() {
        event.set(Property::text("DESCRIPTION", &item.text));
    }
    // One that repeats keeps its hour in its zone over the changes of the clocks.
    let like = item.repeat.as_ref().map(|_| {
        let mut like = Property::new("DTSTART", "");
        like.parameters = format!(";TZID={}", item.zone);
        like
    });
    event.set(moment_like("DTSTART", like.as_ref(), start));
    if matches!(start, Moment::At(_)) {
        event.set(Property::new("DURATION", "PT30M"));
    }
    if let Some(repeat) = &item.repeat {
        let timed = matches!(start, Moment::At(_));
        event.set(Property::new("RRULE", rule(repeat, day, timed)));
    }
    event
}

/// How a thing repeats, as a calendar says it.
fn rule(repeat: &Repeat, day: Date, timed: bool) -> String {
    const DAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let mut rule = match repeat.every {
        Period::Day => "FREQ=DAILY".to_owned(),
        Period::Week => "FREQ=WEEKLY".to_owned(),
        Period::Month => "FREQ=MONTHLY".to_owned(),
        Period::Year => "FREQ=YEARLY".to_owned(),
    };
    let weekdays: Vec<_> = repeat
        .weekdays
        .iter()
        .filter_map(|day| DAYS.get(usize::from(*day).checked_sub(1)?))
        .copied()
        .collect();
    if repeat.every == Period::Week && !weekdays.is_empty() {
        rule.push_str(&format!(";BYDAY={}", weekdays.join(",")));
    }
    if matches!(repeat.every, Period::Month | Period::Year) {
        if repeat.every == Period::Year {
            let month = repeat.month.unwrap_or(day.month().unsigned_abs());
            rule.push_str(&format!(";BYMONTH={month}"));
        }
        let month_day = repeat.month_day.unwrap_or(day.day().unsigned_abs());
        // A day past the end of a month is its last.
        if month_day > 28 {
            let days: Vec<_> = (28..=month_day).map(|day| day.to_string()).collect();
            rule.push_str(&format!(";BYMONTHDAY={};BYSETPOS=-1", days.join(",")));
        } else {
            rule.push_str(&format!(";BYMONTHDAY={month_day}"));
        }
    }
    if let Some(until) = &repeat.until {
        let until = until.replace('-', "");
        let end = if timed { "T235959Z" } else { "" };
        rule.push_str(&format!(";UNTIL={until}{end}"));
    }
    rule
}
