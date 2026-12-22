//! The times an event happens, out of its components: the whole day or an hour in a zone, repeated,
//! with the occurrences that were moved or cancelled.

use std::collections::{HashMap, HashSet};

use jiff::{
    ToSpan,
    civil::{Date, DateTime},
    tz::TimeZone,
};

use super::{
    ical::{Component, Property},
    repeat::Rule,
    zones::zone_of,
};
use crate::items::schedule;

/// Occurrences taken of one event at most.
const MOST: usize = 3_000;
const DAY: i64 = 24 * 60 * 60 * 1000;

/// When something begins: a whole day, or an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Moment {
    Day(Date),
    At(i64),
}

impl Moment {
    /// Its instant, a day beginning at midnight in the zone.
    pub(super) fn instant(self, zone: &TimeZone) -> i64 {
        match self {
            Self::At(at) => at,
            Self::Day(day) => {
                schedule::instant(zone, day.to_datetime(jiff::civil::Time::midnight()))
                    .unwrap_or_default()
            }
        }
    }

    /// How occurrences are told apart: the moment each was to happen, in UTC.
    pub(super) fn key(self) -> String {
        match self {
            Self::Day(day) => day.strftime("%Y%m%d").to_string(),
            Self::At(at) => utc(at),
        }
    }
}

/// An instant as `YYYYMMDDTHHMMSSZ`.
pub(super) fn utc(at: i64) -> String {
    let at = schedule::local(&TimeZone::UTC, at).unwrap_or_default();
    at.strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// A property of this name that holds this moment, as the one it is like does: in the same zone,
/// in UTC or as a date.
pub(super) fn moment_like(name: &str, like: Option<&Property>, moment: Moment) -> Property {
    match moment {
        Moment::Day(_) => {
            let mut property = Property::new(name, moment.key());
            property.parameters = ";VALUE=DATE".to_owned();
            property
        }
        Moment::At(at) => {
            let zone = like.and_then(|like| Some((like, like.parameter("TZID")?)));
            match zone {
                Some((like, tzid)) => {
                    let zone = zone_of(tzid, &TimeZone::UTC);
                    let local = schedule::local(&zone, at).unwrap_or_default();
                    let mut property =
                        Property::new(name, local.strftime("%Y%m%dT%H%M%S").to_string());
                    property.parameters = like.parameters.clone();
                    property
                }
                None => Property::new(name, utc(at)),
            }
        }
    }
}

/// The values of a property that holds dates or times. `zone` is the one of who reads, for those
/// that name none.
fn moments(property: &Property, zone: &TimeZone) -> Vec<(Moment, DateTime, TimeZone)> {
    let own = property.parameter("TZID").map(|name| zone_of(name, zone));
    property
        .value
        .split(',')
        .filter_map(|value| {
            // Of a period only its beginning is taken.
            let value = value.split('/').next()?.trim();
            if value.len() == 8 {
                let day = Date::strptime("%Y%m%d", value).ok()?;
                let local = day.to_datetime(jiff::civil::Time::midnight());
                return Some((Moment::Day(day), local, zone.clone()));
            }
            let (value, zone) = match value.strip_suffix('Z') {
                Some(value) => (value, TimeZone::UTC),
                None => (value, own.clone().unwrap_or_else(|| zone.clone())),
            };
            let local = DateTime::strptime("%Y%m%dT%H%M%S", value).ok()?;
            let at = schedule::instant(&zone, local)?;
            Some((Moment::At(at), local, zone))
        })
        .collect()
}

pub(super) fn moment(
    event: &Component,
    name: &str,
    zone: &TimeZone,
) -> Option<(Moment, DateTime, TimeZone)> {
    moments(event.property(name)?, zone).into_iter().next()
}

/// `P1D`, `PT1H30M` or `P1W`, in milliseconds.
fn duration(text: &str) -> Option<i64> {
    let text = text.strip_prefix('+').unwrap_or(text).strip_prefix('P')?;
    let mut total: i64 = 0;
    let mut number: i64 = 0;
    for c in text.chars() {
        let unit = match c {
            '0'..='9' => {
                number = number
                    .saturating_mul(10)
                    .saturating_add(i64::from(u32::from(c) - u32::from('0')));
                continue;
            }
            'T' => continue,
            'W' => 7 * DAY,
            'D' => DAY,
            'H' => DAY / 24,
            'M' => 60_000,
            'S' => 1_000,
            _ => return None,
        };
        total = total.saturating_add(number.saturating_mul(unit));
        number = 0;
    }
    Some(total)
}

/// How long it lasts: in days for one of whole days, in milliseconds for one with hours.
#[derive(Debug, Clone, Copy)]
enum Length {
    Days(i32),
    Time(i64),
}

fn length(event: &Component, start: Moment, zone: &TimeZone) -> Length {
    let end = moment(event, "DTEND", zone).map(|(end, ..)| end);
    let lasts = event.value("DURATION").and_then(duration);
    match start {
        Moment::Day(day) => {
            let days = match (end, lasts) {
                (Some(Moment::Day(end)), _) => end.since(day).ok().map(|span| span.get_days()),
                (_, Some(lasts)) => i32::try_from(lasts / DAY).ok(),
                _ => None,
            };
            Length::Days(days.unwrap_or(1).max(1))
        }
        Moment::At(at) => {
            let until = end.map(|end| end.instant(zone) - at);
            Length::Time(until.or(lasts).unwrap_or(0).max(0))
        }
    }
}

/// One time an event happens.
#[derive(Debug, Clone)]
pub(super) struct Occurrence<'a> {
    /// The component it is read from.
    pub(super) event: &'a Component,
    pub(super) start: Moment,
    pub(super) start_at: i64,
    pub(super) end_at: i64,
    /// The last day of one of whole days.
    pub(super) last_day: Option<Date>,
    /// Of one that repeats: the moment this one was to happen.
    pub(super) slot: Option<Moment>,
}

fn occurrence<'a>(
    event: &'a Component,
    start: Moment,
    length: Length,
    slot: Option<Moment>,
    zone: &TimeZone,
) -> Option<Occurrence<'a>> {
    let start_at = start.instant(zone);
    let (end_at, last_day) = match (start, length) {
        (Moment::Day(day), Length::Days(days)) => {
            let after = day.checked_add(days.days()).ok()?;
            (Moment::Day(after).instant(zone), after.yesterday().ok())
        }
        (_, Length::Time(lasts)) => (start_at.saturating_add(lasts), None),
        (Moment::At(_), Length::Days(days)) => (start_at + i64::from(days) * DAY, None),
    };
    Some(Occurrence {
        event,
        start,
        start_at,
        end_at,
        last_day,
        slot,
    })
}

fn is_cancelled(event: &Component) -> bool {
    event
        .value("STATUS")
        .is_some_and(|status| status.eq_ignore_ascii_case("CANCELLED"))
}

/// Whether it happens between the two, one that takes no time included.
fn overlaps(one: &Occurrence<'_>, from: i64, to: i64) -> bool {
    one.start_at < to && one.end_at.max(one.start_at.saturating_add(1)) > from
}

/// The one that says how it repeats, or the only one: the others change one occurrence each.
pub(super) fn master(calendar: &Component) -> Option<&Component> {
    calendar
        .events()
        .find(|event| event.property("RECURRENCE-ID").is_none())
}

/// Every time the events happen between `from` and `to`, in no order.
pub(super) fn occurrences<'a>(
    calendar: &'a Component,
    zone: &TimeZone,
    from: i64,
    to: i64,
) -> Vec<Occurrence<'a>> {
    let mut found = Vec::new();
    let mut changed: HashMap<Moment, &Component> = HashMap::new();
    for event in calendar.events() {
        if let Some((slot, ..)) = moment(event, "RECURRENCE-ID", zone) {
            changed.insert(slot, event);
        }
    }
    if let Some(event) = master(calendar)
        && !is_cancelled(event)
    {
        each_time(event, zone, to, |start, slot, length| {
            let replaced = slot.is_some_and(|slot| changed.contains_key(&slot));
            if !replaced {
                let one = occurrence(event, start, length, slot, zone);
                found.extend(one.filter(|one| overlaps(one, from, to)));
            }
        });
    }
    for (slot, event) in changed {
        let Some((start, ..)) = moment(event, "DTSTART", zone) else {
            continue;
        };
        let length = length(event, start, zone);
        let one = occurrence(event, start, length, Some(slot), zone);
        found.extend(one.filter(|one| !is_cancelled(event) && overlaps(one, from, to)));
    }
    found
}

/// Gives each time of a master event up to `to`, with the slot of one that repeats.
fn each_time(
    event: &Component,
    zone: &TimeZone,
    to: i64,
    mut give: impl FnMut(Moment, Option<Moment>, Length),
) {
    let Some((start, local, own)) = moment(event, "DTSTART", zone) else {
        return;
    };
    let lasts = length(event, start, zone);
    let all = |name: &str| -> Vec<Moment> {
        let properties = event.properties.iter().filter(|one| one.name == name);
        properties
            .flat_map(|one| moments(one, &own))
            .map(|(moment, ..)| moment)
            .collect()
    };
    let excluded: HashSet<_> = all("EXDATE").into_iter().collect();
    let added = all("RDATE");
    let rule = event.value("RRULE").and_then(Rule::parse);
    if rule.is_none() && added.is_empty() {
        give(start, None, lasts);
        return;
    }
    let mut times = vec![start];
    if let Some(rule) = &rule {
        let until = rule.until.as_deref().and_then(|until| {
            let until = Property::new("UNTIL", until);
            moments(&until, &own).into_iter().next()
        });
        let most = rule.count.map_or(MOST, |count| count as usize).min(MOST);
        // The start is the first time, whether or not the rule falls on it.
        let after = rule.days(local.date()).filter(|day| *day > local.date());
        for day in after {
            if times.len() >= most {
                break;
            }
            let time = match start {
                Moment::Day(_) => Moment::Day(day),
                Moment::At(_) => match schedule::instant(&own, day.to_datetime(local.time())) {
                    Some(at) => Moment::At(at),
                    None => break,
                },
            };
            let ended = until
                .as_ref()
                .is_some_and(|(until, ..)| match (time, until) {
                    (Moment::At(at), Moment::At(until)) => at > *until,
                    _ => day > until_day(*until, &own),
                });
            if ended || time.instant(zone) >= to {
                break;
            }
            times.push(time);
        }
    }
    times.extend(added);
    for time in times {
        if !excluded.contains(&time) {
            give(time, Some(time), lasts);
        }
    }
}

fn until_day(until: Moment, zone: &TimeZone) -> Date {
    match until {
        Moment::Day(day) => day,
        Moment::At(at) => schedule::local(zone, at).map_or_else(Date::default, DateTime::date),
    }
}

/// When the first and the last time of all the events are, to find them by. `None` for no time at
/// all; no last one for what repeats without end.
pub(super) fn span(calendar: &Component) -> Option<(i64, Option<i64>)> {
    let zone = TimeZone::UTC;
    let endless = calendar.events().any(|event| {
        let rule = event.value("RRULE").and_then(Rule::parse);
        rule.is_some_and(|rule| rule.count.is_none() && rule.until.is_none())
    });
    if endless {
        let first = calendar
            .events()
            .filter_map(|event| moment(event, "DTSTART", &zone))
            .map(|(start, ..)| start.instant(&zone))
            .min()?;
        return Some((first, None));
    }
    let found = occurrences(calendar, &zone, i64::MIN, i64::MAX);
    let first = found.iter().map(|one| one.start_at).min()?;
    Some((first, found.iter().map(|one| one.end_at).max()))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::{super::ical::parse, *};

    fn calendar(events: &str) -> Result<Component> {
        parse(&format!("BEGIN:VCALENDAR\n{events}\nEND:VCALENDAR")).context("not a calendar")
    }

    fn at(zone: &TimeZone, text: &str) -> Result<i64> {
        schedule::typed(zone, text)
            .and_then(|(_, at)| at)
            .context("no hour")
    }

    /// The times in a range, as local texts.
    fn shown(calendar: &Component, zone: &str, from: &str, to: &str) -> Result<Vec<String>> {
        let zone = TimeZone::get(zone)?;
        let (from, to) = (at(&zone, from)?, at(&zone, to)?);
        let mut found = occurrences(calendar, &zone, from, to);
        found.sort_by_key(|one| one.start_at);
        found
            .iter()
            .map(|one| {
                let start = schedule::local(&zone, one.start_at).context("no time")?;
                let title = one.event.text("SUMMARY");
                Ok(format!("{} {title}", start.strftime("%d %H:%M")))
            })
            .collect()
    }

    #[test]
    fn a_weekly_one_keeps_its_hour_over_summer_time_with_one_moved_and_one_cancelled() -> Result<()>
    {
        let calendar = calendar(
            "BEGIN:VEVENT
UID:a
SUMMARY:Aula
DTSTART;TZID=America/New_York:20270301T090000
DTEND;TZID=America/New_York:20270301T100000
RRULE:FREQ=WEEKLY;COUNT=5
EXDATE;TZID=America/New_York:20270308T090000
END:VEVENT
BEGIN:VEVENT
UID:a
SUMMARY:Aula mudada
RECURRENCE-ID;TZID=America/New_York:20270315T090000
DTSTART;TZID=America/New_York:20270316T150000
END:VEVENT
BEGIN:VEVENT
UID:a
STATUS:CANCELLED
RECURRENCE-ID;TZID=America/New_York:20270322T090000
DTSTART;TZID=America/New_York:20270322T090000
END:VEVENT",
        )?;

        let found = shown(
            &calendar,
            "America/New_York",
            "2027-03-01T00:00",
            "2027-05-01T00:00",
        )?;

        assert_eq!(
            found,
            ["01 09:00 Aula", "16 15:00 Aula mudada", "29 09:00 Aula"]
        );
        // In UTC the hour moved with the clocks.
        let utc = shown(&calendar, "UTC", "2027-03-29T00:00", "2027-03-30T00:00")?;
        assert_eq!(utc, ["29 13:00 Aula"]);
        Ok(())
    }

    #[test]
    fn whole_days_are_days_wherever_one_is() -> Result<()> {
        let calendar = calendar(
            "BEGIN:VEVENT
UID:a
SUMMARY:Viagem
DTSTART;VALUE=DATE:20270310
DTEND;VALUE=DATE:20270313
END:VEVENT",
        )?;
        for zone in ["Pacific/Auckland", "America/Sao_Paulo"] {
            let zone = TimeZone::get(zone)?;
            let found = occurrences(
                &calendar,
                &zone,
                at(&zone, "2027-03-12T23:00")?,
                at(&zone, "2027-03-20T00:00")?,
            );
            let last = found.first().and_then(|one| one.last_day);
            assert_eq!(
                last.map(|day| day.to_string()).as_deref(),
                Some("2027-03-12")
            );
        }
        Ok(())
    }

    #[test]
    fn what_ends_has_a_last_time_and_what_does_not_has_none() -> Result<()> {
        let event = |rule: &str| {
            calendar(&format!(
                "BEGIN:VEVENT\nDTSTART:20270101T100000Z\nDURATION:PT1H\n{rule}\nEND:VEVENT"
            ))
        };
        let first = at(&TimeZone::UTC, "2027-01-01T10:00")?;
        let hour = 60 * 60 * 1000;

        let counted = span(&event("RRULE:FREQ=DAILY;COUNT=3")?);
        let endless = span(&event("RRULE:FREQ=DAILY")?);
        let until = span(&event("RRULE:FREQ=DAILY;UNTIL=20270102T100000Z")?);

        assert_eq!(counted, Some((first, Some(first + 2 * DAY + hour))));
        assert_eq!(endless, Some((first, None)));
        assert_eq!(until, Some((first, Some(first + DAY + hour))));
        Ok(())
    }
}
