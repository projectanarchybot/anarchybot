//! When the clock says a routine runs. Everything takes the time it is as an argument, in Unix
//! milliseconds, so that summer time, short months and a computer that slept are tested without
//! waiting for them.

use anarchy_store::When;
use jiff::{Timestamp, ToSpan, civil::Time, tz::TimeZone};

/// A time missed by this much or more, because the server was not running, is let go.
const TOO_LATE: i64 = 6 * 60 * 60 * 1000;
const MINUTE: i64 = 60_000;
/// Days looked ahead: more than the longest wait, which is for a day of the next year.
const AHEAD: i32 = 400;

/// The first time after `after` a routine runs by the clock. Absent when it runs otherwise.
///
/// A time of day that summer time skips is run as much later as it was skipped, and one that
/// happens twice is run the first time only.
pub(crate) fn next(when: &When, zone: &TimeZone, after: i64) -> Option<i64> {
    match when {
        When::Call => None,
        When::Every { minutes } => Some(after + i64::from(*minutes) * MINUTE),
        When::Clock {
            days,
            at,
            month_day,
            month,
        } => {
            let at = time_of_day(at)?;
            let today = Timestamp::from_millisecond(after)
                .ok()?
                .to_zoned_datetime(zone.clone())
                .date();
            (0..=AHEAD).find_map(|ahead| {
                let date = today.checked_add(ahead.days()).ok()?;
                let is_one = match month_day {
                    // Past the end of the month means its last day.
                    Some(day) => {
                        i16::from(date.day()) == i16::from(*day).min(date.days_in_month().into())
                            && month.is_none_or(|month| i16::from(month) == i16::from(date.month()))
                    }
                    None => days.iter().any(|day| {
                        i16::from(*day) == i16::from(date.weekday().to_monday_one_offset())
                    }),
                };
                if !is_one {
                    return None;
                }
                let zoned = zone
                    .to_ambiguous_zoned_datetime(date.to_datetime(at))
                    .compatible();
                let instant = zoned.ok()?.timestamp().as_millisecond();
                (instant > after).then_some(instant)
            })
        }
    }
}

/// What to do when a routine that was to run at `scheduled` is looked at, now: whether it runs,
/// and when it runs next. Whatever was missed runs at most once.
pub(crate) fn overdue(
    when: &When,
    zone: &TimeZone,
    scheduled: i64,
    now: i64,
) -> (bool, Option<i64>) {
    if scheduled > now {
        return (false, Some(scheduled));
    }
    if let When::Every { minutes } = when {
        // Kept in step with the times before, so that being late never moves them.
        let interval = i64::from(*minutes).max(1) * MINUTE;
        let latest = now - (now - scheduled) % interval;
        return (now - latest < TOO_LATE, Some(latest + interval));
    }
    let recent = next(when, zone, (scheduled - 1).max(now - TOO_LATE));
    (recent.is_some_and(|at| at <= now), next(when, zone, now))
}

/// `HH:MM`, the hour with one digit or two.
pub(crate) fn time_of_day(at: &str) -> Option<Time> {
    let (hour, minute) = at.split_once(':')?;
    let digits = |text: &str| text.len() <= 2 && text.bytes().all(|byte| byte.is_ascii_digit());
    if !(digits(hour) && digits(minute) && minute.len() == 2) {
        return None;
    }
    Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use jiff::{ZonedDateTime, civil::DateTime};

    use super::*;

    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    const WEEKDAYS: [u8; 5] = [1, 2, 3, 4, 5];
    const ALL_DAYS: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
    /// Zones with summer time north and south, one with half an hour of it, and one without.
    const ZONES: [&str; 5] = [
        "America/New_York",
        "Europe/Lisbon",
        "Australia/Lord_Howe",
        "America/Santiago",
        "America/Sao_Paulo",
    ];

    fn zone(name: &str) -> Result<TimeZone> {
        Ok(TimeZone::get(name)?)
    }

    fn at(zone: &TimeZone, local: &str) -> Result<i64> {
        let local: DateTime = local.parse()?;
        Ok(local
            .to_zoned_datetime(zone.clone())?
            .timestamp()
            .as_millisecond())
    }

    fn local(zone: &TimeZone, instant: i64) -> Result<ZonedDateTime> {
        Ok(Timestamp::from_millisecond(instant)?.to_zoned_datetime(zone.clone()))
    }

    fn shown(zone: &TimeZone, instant: Option<i64>) -> Result<String> {
        let zoned = local(zone, instant.context("never")?)?;
        Ok(zoned.strftime("%Y-%m-%d %H:%M").to_string())
    }

    fn clock(days: &[u8], time: &str, month_day: Option<u8>) -> When {
        When::Clock {
            days: days.to_vec(),
            at: time.to_owned(),
            month_day,
            month: None,
        }
    }

    /// Every run of a routine from one moment to another.
    fn runs(when: &When, zone: &TimeZone, from: i64, to: i64) -> Vec<i64> {
        std::iter::successors(next(when, zone, from), |one| next(when, zone, *one))
            .take_while(|one| *one < to)
            .collect()
    }

    #[test]
    fn runs_on_the_chosen_days() -> Result<()> {
        let zone = zone("America/Sao_Paulo")?;
        // A Friday, after its time.
        let friday = at(&zone, "2027-01-01T07:00")?;

        let found = next(&clock(&WEEKDAYS, "7:00", None), &zone, friday);

        assert_eq!(shown(&zone, found)?, "2027-01-04 07:00");
        Ok(())
    }

    #[test]
    fn a_day_the_month_does_not_have_is_its_last() -> Result<()> {
        let zone = zone("Europe/Lisbon")?;
        let from = at(&zone, "2027-01-01T00:00")?;
        let to = at(&zone, "2027-05-02T00:00")?;

        let found = runs(&clock(&[], "08:00", Some(31)), &zone, from, to);

        let found = found
            .into_iter()
            .map(|one| shown(&zone, Some(one)))
            .collect::<Result<Vec<_>>>()?;
        assert_eq!(
            found,
            [
                "2027-01-31 08:00",
                "2027-02-28 08:00",
                "2027-03-31 08:00",
                "2027-04-30 08:00",
            ]
        );
        let leap = at(&zone, "2028-02-01T00:00")?;
        let found = next(&clock(&[], "08:00", Some(30)), &zone, leap);
        assert_eq!(shown(&zone, found)?, "2028-02-29 08:00");
        Ok(())
    }

    /// Ten years of anniversaries from every day of the month, in every zone.
    #[test]
    fn once_a_year_on_its_day_or_on_the_last_of_the_month() -> Result<()> {
        for name in ZONES {
            let zone = zone(name)?;
            for (month, day) in [(1, 1), (2, 28), (2, 29), (4, 30), (10, 4), (12, 31)] {
                let yearly = When::Clock {
                    days: Vec::new(),
                    at: "00:00".to_owned(),
                    month_day: Some(day),
                    month: Some(month),
                };
                let from = at(&zone, "2027-01-01T12:00")?;
                let to = at(&zone, "2037-01-01T12:00")?;
                let found = runs(&yearly, &zone, from, to);

                // The first of January 2027 had begun when it was asked.
                let expected = if (month, day) == (1, 1) { 9 } else { 10 };
                assert_eq!(found.len(), expected, "{name} {month}-{day}");
                for one in found {
                    let date = local(&zone, one)?.date();
                    assert_eq!(date.month(), i8::try_from(month)?);
                    let last = i8::try_from(day)?.min(date.days_in_month());
                    assert_eq!(date.day(), last, "{name} {date}");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_time_summer_skips_runs_later_and_one_it_repeats_runs_once() -> Result<()> {
        let zone = zone("America/New_York")?;
        let daily = clock(&ALL_DAYS, "02:30", None);
        let skipped = next(&daily, &zone, at(&zone, "2027-03-14T00:00")?);
        assert_eq!(shown(&zone, skipped)?, "2027-03-14 03:30");

        let twice = clock(&ALL_DAYS, "01:30", None);
        let from = at(&zone, "2027-11-07T00:00")?;
        let found = runs(&twice, &zone, from, from + 2 * DAY);

        assert_eq!(found.len(), 2);
        // The second time of the repeated hour is an hour after the first.
        assert_eq!(next(&twice, &zone, found[0] + HOUR - 1), Some(found[1]));
        Ok(())
    }

    #[test]
    fn once_a_day_every_day_through_every_change_of_the_clocks() -> Result<()> {
        for name in ZONES {
            let zone = zone(name)?;
            let from = at(&zone, "2027-01-01T12:00")?;
            let to = at(&zone, "2028-01-01T12:00")?;
            for time in [
                "00:00", "00:30", "01:30", "02:15", "02:30", "03:00", "23:45",
            ] {
                let daily = clock(&ALL_DAYS, time, None);
                let found = runs(&daily, &zone, from, to);
                let mut days: Vec<_> = found
                    .iter()
                    .map(|one| local(&zone, *one).map(|zoned| zoned.date()))
                    .collect::<Result<_>>()?;
                days.dedup();

                assert_eq!(days.len(), found.len(), "{name} {time}: a day ran twice");
                assert!(
                    (364..=366).contains(&days.len()),
                    "{name} {time}: {}",
                    days.len()
                );
            }
        }
        Ok(())
    }

    #[test]
    fn the_next_run_is_the_same_from_any_moment_before_it() -> Result<()> {
        let routines = [
            clock(&WEEKDAYS, "07:00", None),
            clock(&[7], "02:30", None),
            clock(&[], "23:59", Some(31)),
        ];
        for name in ZONES {
            let zone = zone(name)?;
            let mut from = at(&zone, "2027-02-20T00:00")?;
            // Steps of an odd length, to land everywhere in the day and the week.
            for _ in 0..300 {
                from += 29 * HOUR + 7 * MINUTE;
                for when in &routines {
                    let found = next(when, &zone, from).context("never")?;
                    assert!(found > from);
                    assert_eq!(next(when, &zone, found - 1), Some(found));
                    let halfway = from + (found - from) / 2;
                    assert_eq!(next(when, &zone, halfway), Some(found));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn what_was_missed_while_the_computer_slept_runs_once_if_recent() -> Result<()> {
        let zone = zone("America/Sao_Paulo")?;
        let daily = clock(&ALL_DAYS, "07:00", None);
        let scheduled = at(&zone, "2027-03-01T07:00")?;
        for (woke, runs, then) in [
            ("2027-03-01T07:00", true, "2027-03-02 07:00"),
            ("2027-03-01T12:59", true, "2027-03-02 07:00"),
            ("2027-03-01T13:00", false, "2027-03-02 07:00"),
            // Days asleep: only the one of this morning counts.
            ("2027-03-09T08:00", true, "2027-03-10 07:00"),
            ("2027-03-09T23:00", false, "2027-03-10 07:00"),
        ] {
            let (run, next) = overdue(&daily, &zone, scheduled, at(&zone, woke)?);
            assert_eq!((run, shown(&zone, next)?.as_str()), (runs, then), "{woke}");
        }
        let early = overdue(&daily, &zone, scheduled, scheduled - 1);
        assert_eq!(early, (false, Some(scheduled)));
        Ok(())
    }

    #[test]
    fn an_interval_keeps_its_step() {
        let every = When::Every { minutes: 240 };
        let zone = TimeZone::UTC;
        for late in [0, 1, HOUR, 4 * HOUR - 1, 4 * HOUR, 25 * HOUR, 400 * DAY + 3] {
            let (run, next) = overdue(&every, &zone, DAY, DAY + late);
            assert!(run);
            let next = next.unwrap_or_default();
            assert_eq!((next - DAY) % (4 * HOUR), 0);
            assert!(next > DAY + late && next - (DAY + late) <= 4 * HOUR);
        }
        let rare = When::Every { minutes: 24 * 60 };
        assert!(!overdue(&rare, &zone, DAY, DAY + 7 * HOUR).0);
    }

    #[test]
    fn a_time_of_day_is_read_strictly() {
        for wrong in ["", "7", "7:0", "24:00", "07:60", "007:00", "+7:00", "a:bc"] {
            assert!(time_of_day(wrong).is_none(), "{wrong}");
        }
        assert!(time_of_day("7:05").is_some() && time_of_day("23:59").is_some());
    }
}
