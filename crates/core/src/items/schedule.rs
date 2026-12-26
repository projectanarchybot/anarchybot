//! When a thing is due, when it is told and when it comes again. Times are told and typed as each
//! person reads them, in their zone; a date without an hour stays a date.

use anarchy_store::{Item, Period, Quiet, Repeat, When};
use jiff::{
    Timestamp, ToSpan,
    civil::{Date, DateTime, Time},
    tz::TimeZone,
};

use crate::routines::calendar;

pub(crate) const MINUTE: i64 = 60_000;
pub(crate) const HOUR: i64 = 60 * MINUTE;
/// Minutes of a day.
const DAY_MINUTES: u32 = 24 * 60;
/// When a thing of a day without an hour is told.
const MORNING: &str = "09:00";
const EVERY_DAY: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];

/// `YYYY-MM-DD`, strictly.
pub(crate) fn date(text: &str) -> Option<Date> {
    text.parse()
        .ok()
        .filter(|date: &Date| date.to_string() == text)
}

pub(crate) fn is_time(text: &str) -> bool {
    text.len() == 5 && calendar::time_of_day(text).is_some()
}

/// The instant a clock in the zone shows this.
pub(crate) fn instant(zone: &TimeZone, local: DateTime) -> Option<i64> {
    let zoned = zone.to_ambiguous_zoned_datetime(local).compatible().ok()?;
    Some(zoned.timestamp().as_millisecond())
}

pub(crate) fn local(zone: &TimeZone, at: i64) -> Option<DateTime> {
    let at = Timestamp::from_millisecond(at).ok()?;
    Some(at.to_zoned_datetime(zone.clone()).datetime())
}

/// A day and, when typed with one, the instant of its hour: `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`.
pub(crate) fn typed(zone: &TimeZone, text: &str) -> Option<(Date, Option<i64>)> {
    match text.split_once(['T', ' ']) {
        None => Some((date(text)?, None)),
        Some((day, time)) => {
            let day = date(day)?;
            let time: Time = calendar::time_of_day(time)?;
            Some((day, Some(instant(zone, day.to_datetime(time))?)))
        }
    }
}

/// The instant a day is over in the zone.
pub(crate) fn end_of(zone: &TimeZone, day: &str) -> Option<i64> {
    let after = date(day)?.tomorrow().ok()?;
    instant(zone, after.to_datetime(Time::midnight()))
}

/// Minutes before the date a thing is told, when its kind says nothing.
pub(crate) fn lead(warns: Option<u32>) -> u32 {
    warns.unwrap_or(0)
}

/// When a thing of this date is told, `warns` minutes before it: of a day without an hour, in the
/// morning of as many whole days before.
pub(crate) fn warning(zone: &TimeZone, day: &str, due_at: Option<i64>, warns: u32) -> Option<i64> {
    if let Some(due_at) = due_at {
        return Some(due_at - i64::from(warns) * MINUTE);
    }
    let day = date(day)?
        .checked_sub(i64::from(warns / DAY_MINUTES).days())
        .ok()?;
    instant(zone, day.to_datetime(calendar::time_of_day(MORNING)?))
}

/// The reminder of a thing set now: ahead of its date as its kind says, at the date itself when
/// that already passed, and none when the date did too.
pub(crate) fn first_reminder(
    zone: &TimeZone,
    day: &str,
    due_at: Option<i64>,
    warns: u32,
    now: i64,
) -> Option<i64> {
    [warns, 0]
        .into_iter()
        .filter_map(|warns| warning(zone, day, due_at, warns))
        .find(|at| *at > now)
}

/// The occurrence after the one of this day and hour.
pub(crate) fn following(
    zone: &TimeZone,
    repeat: &Repeat,
    day: &str,
    due_at: Option<i64>,
) -> Option<(String, Option<i64>)> {
    let timed = due_at.is_some();
    let after = match due_at {
        Some(due_at) => due_at,
        // The last minute of the day, whatever the clocks did in it.
        None => instant(zone, date(day)?.at(23, 59, 0, 0))?,
    };
    let times = match due_at {
        _ if !repeat.times.is_empty() => repeat.times.clone(),
        Some(due_at) => vec![local(zone, due_at)?.strftime("%H:%M").to_string()],
        None => vec!["00:00".to_owned()],
    };
    let next = times
        .into_iter()
        .filter_map(|at| {
            let days = match repeat.every {
                Period::Day => EVERY_DAY.to_vec(),
                Period::Week => repeat.weekdays.clone(),
                Period::Month | Period::Year => Vec::new(),
            };
            let when = When::Clock {
                days,
                at,
                month_day: repeat.month_day,
                month: repeat.month,
                also: Vec::new(),
            };
            calendar::next(&when, zone, after)
        })
        .min()?;
    let day = local(zone, next)?.date().to_string();
    let ended = repeat.until.as_ref().is_some_and(|until| day > *until);
    (!ended).then_some((day, timed.then_some(next)))
}

/// The occurrence after the current one of an item, and when it is told.
pub(crate) fn next_of(
    zone: &TimeZone,
    item: &Item,
    day: &str,
    due_at: Option<i64>,
    warns: u32,
) -> Option<(String, Option<i64>, i64)> {
    let (day, due_at) = following(zone, item.repeat.as_ref()?, day, due_at)?;
    let told = warning(zone, &day, due_at, warns)?;
    Some((day, due_at, told))
}

/// When the quiet that holds at `now` ends. `None` when it is not quiet.
pub(crate) fn quiet_until(quiet: &Quiet, now: i64) -> Option<i64> {
    let zone = TimeZone::get(&quiet.zone).ok()?;
    let from = calendar::time_of_day(&quiet.from)?;
    let to = calendar::time_of_day(&quiet.to)?;
    let today = local(&zone, now)?.date();
    // What began yesterday may still hold.
    [today.yesterday().ok()?, today]
        .into_iter()
        .find_map(|day| {
            if !quiet
                .days
                .contains(&u8::try_from(day.weekday().to_monday_one_offset()).ok()?)
            {
                return None;
            }
            let last = if to > from { day } else { day.tomorrow().ok()? };
            let start = instant(&zone, day.to_datetime(from))?;
            let end = instant(&zone, last.to_datetime(to))?;
            (start <= now && now < end).then_some(end)
        })
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn zone(name: &str) -> Result<TimeZone> {
        Ok(TimeZone::get(name)?)
    }

    fn at(zone: &TimeZone, text: &str) -> Result<i64> {
        typed(zone, text)
            .and_then(|(_, instant)| instant)
            .context("no hour")
    }

    fn repeat(every: Period) -> Repeat {
        Repeat {
            every,
            weekdays: Vec::new(),
            month_day: None,
            month: None,
            times: Vec::new(),
            until: None,
        }
    }

    #[test]
    fn a_repeat_keeps_its_hour_through_a_change_of_summer_time() -> Result<()> {
        let zone = zone("America/New_York")?;
        let daily = Repeat {
            times: vec!["02:30".to_owned()],
            ..repeat(Period::Day)
        };
        let mut current = (
            "2027-03-13".to_owned(),
            Some(at(&zone, "2027-03-13T02:30")?),
        );
        let mut seen = Vec::new();
        for _ in 0..3 {
            current = following(&zone, &daily, &current.0, current.1).context("ended")?;
            let local = local(&zone, current.1.context("no hour")?).context("no time")?;
            seen.push(local.strftime("%d %H:%M").to_string());
        }
        // The hour that does not exist is run later, once.
        assert_eq!(seen, ["14 03:30", "15 02:30", "16 02:30"]);
        Ok(())
    }

    #[test]
    fn the_end_of_the_month_stays_the_end_of_the_month() -> Result<()> {
        let zone = zone("Europe/Lisbon")?;
        let monthly = Repeat {
            month_day: Some(31),
            ..repeat(Period::Month)
        };
        let mut day = "2027-01-31".to_owned();
        let mut days = Vec::new();
        for _ in 0..3 {
            day = following(&zone, &monthly, &day, None).context("ended")?.0;
            days.push(day.clone());
        }

        assert_eq!(days, ["2027-02-28", "2027-03-31", "2027-04-30"]);
        let until = Repeat {
            until: Some("2027-02-01".to_owned()),
            ..monthly
        };
        assert_eq!(following(&zone, &until, "2027-01-31", None), None);
        Ok(())
    }

    #[test]
    fn several_times_a_day_go_one_after_the_other() -> Result<()> {
        let zone = zone("America/Sao_Paulo")?;
        let twice = Repeat {
            times: vec!["08:00".to_owned(), "20:00".to_owned()],
            ..repeat(Period::Day)
        };
        let morning = at(&zone, "2027-05-01T08:00")?;

        let evening = following(&zone, &twice, "2027-05-01", Some(morning));

        let expected = Some(at(&zone, "2027-05-01T20:00")?);
        assert_eq!(evening, Some(("2027-05-01".to_owned(), expected)));
        Ok(())
    }

    #[test]
    fn a_warning_already_past_waits_for_the_date_itself() -> Result<()> {
        let zone = zone("UTC")?;
        let day = "2027-05-02";
        let morning = |day: &str| at(&zone, &format!("{day}T09:00"));
        let before = at(&zone, "2027-04-30T12:00")?;
        let late = at(&zone, "2027-05-01T12:00")?;
        let past = at(&zone, "2027-05-02T12:00")?;

        let told = |now| first_reminder(&zone, day, None, DAY_MINUTES, now);

        assert_eq!(told(before), Some(morning("2027-05-01")?));
        assert_eq!(told(late), Some(morning("2027-05-02")?));
        assert_eq!(told(past), None);
        Ok(())
    }

    #[test]
    fn quiet_hours_cross_midnight_and_end_when_they_say() -> Result<()> {
        let zone = zone("America/Sao_Paulo")?;
        // Fridays only.
        let quiet = Quiet {
            from: "22:00".to_owned(),
            to: "07:00".to_owned(),
            zone: "America/Sao_Paulo".to_owned(),
            days: vec![5],
        };
        let end = at(&zone, "2027-01-02T07:00")?;
        for (now, held) in [
            ("2027-01-01T21:59", false),
            ("2027-01-01T22:00", true),
            ("2027-01-02T06:59", true),
            ("2027-01-02T07:00", false),
            ("2027-01-02T23:00", false),
        ] {
            let until = quiet_until(&quiet, at(&zone, now)?);
            assert_eq!(until, held.then_some(end), "{now}");
        }
        Ok(())
    }
}
