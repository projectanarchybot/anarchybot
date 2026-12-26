//! When the clock says a routine runs. Everything takes the time it is as an argument, in Unix
//! milliseconds, so that summer time, short months and a computer that slept are tested without
//! waiting for them.

use anarchy_store::{Missed, When};
use jiff::{
    Timestamp, ToSpan,
    civil::{Date, Time},
    tz::TimeZone,
};

/// A time missed by this much or more, because the server was not running, is let go, when the
/// routine says nothing else of it.
const TOO_LATE: i64 = 6 * 60 * 60 * 1000;
/// How late one that is made only if recent may be.
const RECENT: i64 = 2 * 60 * 60 * 1000;
/// How late a time is still the time: the clock looks at least this often.
const ON_TIME: i64 = 5 * MINUTE;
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
        When::Every {
            minutes,
            from,
            to,
            days,
        } => match (from, to) {
            (Some(from), Some(to)) => {
                let window = Window {
                    from: time_of_day(from)?,
                    to: time_of_day(to)?,
                    days,
                };
                window.next(i64::from(*minutes).max(1) * MINUTE, zone, after)
            }
            _ => Some(after + i64::from(*minutes) * MINUTE),
        },
        When::Clock {
            days,
            at,
            month_day,
            month,
            also,
        } => {
            let at = time_of_day(at)?;
            let times: Vec<Time> = std::iter::once(at)
                .chain(also.iter().filter_map(|one| time_of_day(one)))
                .collect();
            let today = date_of(zone, after)?;
            (0..=AHEAD).find_map(|ahead| {
                let date = today.checked_add(ahead.days()).ok()?;
                let is_one = match month_day {
                    // Past the end of the month means its last day.
                    Some(day) => {
                        i16::from(date.day()) == i16::from(*day).min(date.days_in_month().into())
                            && month.is_none_or(|month| i16::from(month) == i16::from(date.month()))
                    }
                    None => falls_on(days, date),
                };
                if !is_one {
                    return None;
                }
                // The earliest still ahead: one the clocks skip may come after a later one.
                times
                    .iter()
                    .filter_map(|at| instant(zone, date, *at))
                    .filter(|instant| *instant > after)
                    .min()
            })
        }
    }
}

/// The hours of the chosen days in which a routine runs every so long.
struct Window<'a> {
    from: Time,
    to: Time,
    /// The days it begins on. None: every day.
    days: &'a [u8],
}

impl Window<'_> {
    /// Counted from where each window begins, by the time that really passes, so that a change of
    /// the clocks neither repeats a run nor crowds two.
    fn next(&self, every: i64, zone: &TimeZone, after: i64) -> Option<i64> {
        // One that crosses midnight may still be on from yesterday.
        let first = date_of(zone, after)?.yesterday().ok()?;
        (0..=AHEAD).find_map(|ahead| {
            let date = first.checked_add(ahead.days()).ok()?;
            if !(self.days.is_empty() || falls_on(self.days, date)) {
                return None;
            }
            let last = match self.to <= self.from {
                true => date.tomorrow().ok()?,
                false => date,
            };
            let start = instant(zone, date, self.from)?;
            let end = instant(zone, last, self.to)?;
            let found = match after < start {
                true => start,
                false => start + ((after - start) / every + 1) * every,
            };
            (found <= end).then_some(found)
        })
    }
}

fn date_of(zone: &TimeZone, at: i64) -> Option<Date> {
    let at = Timestamp::from_millisecond(at).ok()?;
    Some(at.to_zoned_datetime(zone.clone()).date())
}

fn falls_on(days: &[u8], date: Date) -> bool {
    let weekday = i16::from(date.weekday().to_monday_one_offset());
    days.iter().any(|day| i16::from(*day) == weekday)
}

/// A time of day on a date. One the clocks skip is as much later as was skipped, and one that
/// happens twice is the first.
fn instant(zone: &TimeZone, date: Date, at: Time) -> Option<i64> {
    let zoned = zone.to_ambiguous_zoned_datetime(date.to_datetime(at));
    Some(zoned.compatible().ok()?.timestamp().as_millisecond())
}

/// What to do when a routine that was to run at `scheduled` is looked at, now: whether it runs,
/// and when it runs next. Whatever was missed runs at most once, and `missed` says how late.
pub(crate) fn overdue(
    when: &When,
    zone: &TimeZone,
    scheduled: i64,
    now: i64,
    missed: Option<Missed>,
) -> (bool, Option<i64>) {
    if scheduled > now {
        return (false, Some(scheduled));
    }
    let late = match missed {
        None => TOO_LATE,
        Some(Missed::Always) => i64::MAX,
        Some(Missed::Recent) => RECENT,
        Some(Missed::Skip) => ON_TIME,
    };
    if let Some(interval) = steady(when) {
        // Kept in step with the times before, so that being late never moves them.
        let latest = step_after(scheduled, interval, now) - interval;
        // Skipped, what counts is whether the time it was set for has just passed.
        let since = match missed {
            Some(Missed::Skip) => now - scheduled,
            _ => now - latest,
        };
        return (since < late, Some(latest + interval));
    }
    let recent = next(when, zone, (scheduled - 1).max(now.saturating_sub(late)));
    (recent.is_some_and(|at| at <= now), next(when, zone, now))
}

/// The first time from `from` on of a routine that next runs at `due`, as the clock will run it:
/// those of one that runs every so long all the time are counted from `due`.
pub(crate) fn from_then(when: &When, zone: &TimeZone, due: i64, from: i64) -> Option<i64> {
    if due >= from {
        return Some(due);
    }
    match steady(when) {
        Some(interval) => Some(step_after(due, interval, from - 1)),
        None => next(when, zone, from - 1),
    }
}

/// How often one runs that runs every so long all the time.
fn steady(when: &When) -> Option<i64> {
    match when {
        When::Every {
            minutes,
            from: None,
            ..
        } => Some(i64::from(*minutes).max(1) * MINUTE),
        _ => None,
    }
}

/// The first step of `interval` counted from `due` that is after `now`, which is not before `due`.
fn step_after(due: i64, interval: i64, now: i64) -> i64 {
    now - (now - due) % interval + interval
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
            also: Vec::new(),
        }
    }

    fn every(minutes: u32, between: Option<(&str, &str)>, days: &[u8]) -> When {
        When::Every {
            minutes,
            from: between.map(|(from, _)| from.to_owned()),
            to: between.map(|(_, to)| to.to_owned()),
            days: days.to_vec(),
        }
    }

    /// Every run of a routine from one moment to another.
    fn runs(when: &When, zone: &TimeZone, from: i64, to: i64) -> Vec<i64> {
        std::iter::successors(next(when, zone, from), |one| next(when, zone, *one))
            .take_while(|one| *one < to)
            .collect()
    }

    /// [`runs`], each as it is read.
    fn shown_runs(when: &When, zone: &TimeZone, from: i64, to: i64) -> Result<Vec<String>> {
        let found = runs(when, zone, from, to).into_iter();
        found.map(|one| shown(zone, Some(one))).collect()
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

        let found = shown_runs(&clock(&[], "08:00", Some(31)), &zone, from, to)?;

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
                    also: Vec::new(),
                };
                let from = at(&zone, "2027-01-01T12:00")?;
                let to = at(&zone, "2037-01-01T12:00")?;
                let found = runs(&yearly, &zone, from, to);

                // One a year, the first of January 2027 having passed and that of 2037 not.
                assert_eq!(found.len(), 10, "{name} {month}-{day}");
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
            let (run, next) = overdue(&daily, &zone, scheduled, at(&zone, woke)?, None);
            assert_eq!((run, shown(&zone, next)?.as_str()), (runs, then), "{woke}");
        }
        let early = overdue(&daily, &zone, scheduled, scheduled - 1, None);
        assert_eq!(early, (false, Some(scheduled)));
        Ok(())
    }

    #[test]
    fn an_interval_keeps_its_step() {
        let every = every(240, None, &[]);
        let zone = TimeZone::UTC;
        for late in [0, 1, HOUR, 4 * HOUR - 1, 4 * HOUR, 25 * HOUR, 400 * DAY + 3] {
            let (run, next) = overdue(&every, &zone, DAY, DAY + late, None);
            assert!(run);
            let next = next.unwrap_or_default();
            assert_eq!((next - DAY) % (4 * HOUR), 0);
            assert!(next > DAY + late && next - (DAY + late) <= 4 * HOUR);
        }
        let rare = self::every(24 * 60, None, &[]);
        assert!(!overdue(&rare, &zone, DAY, DAY + 7 * HOUR, None).0);
    }

    #[test]
    fn what_was_missed_is_made_skipped_or_made_if_recent_as_the_routine_says() -> Result<()> {
        let zone = zone("America/Sao_Paulo")?;
        let daily = clock(&ALL_DAYS, "07:00", None);
        let scheduled = at(&zone, "2027-03-01T07:00")?;
        for (woke, always, recent, skip) in [
            ("2027-03-01T07:01", true, true, true),
            ("2027-03-01T08:59", true, true, false),
            ("2027-03-01T09:00", true, false, false),
            // Three days off: one run for all of them, or none.
            ("2027-03-04T23:00", true, false, false),
        ] {
            let now = at(&zone, woke)?;
            let made = |missed| overdue(&daily, &zone, scheduled, now, Some(missed)).0;
            assert_eq!(
                (
                    made(Missed::Always),
                    made(Missed::Recent),
                    made(Missed::Skip)
                ),
                (always, recent, skip),
                "{woke}"
            );
        }
        Ok(())
    }

    /// Every two hours from 8:00 to 18:00 on weekdays.
    #[test]
    fn between_two_hours_runs_only_there_and_on_the_chosen_days() -> Result<()> {
        let zone = zone("America/Sao_Paulo")?;
        let when = every(120, Some(("8:00", "18:00")), &WEEKDAYS);
        // A Friday afternoon.
        let from = at(&zone, "2027-01-01T15:30")?;

        let found = shown_runs(&when, &zone, from, at(&zone, "2027-01-04T11:00")?)?;

        assert_eq!(
            found,
            [
                "2027-01-01 16:00",
                "2027-01-01 18:00",
                "2027-01-04 08:00",
                "2027-01-04 10:00",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_window_across_midnight_belongs_to_the_day_it_begins() -> Result<()> {
        let zone = zone("Europe/Lisbon")?;
        // Fridays only, from ten at night to two in the morning.
        let when = every(120, Some(("22:00", "02:00")), &[5]);
        let from = at(&zone, "2027-01-01T23:00")?;

        let found = shown_runs(&when, &zone, from, at(&zone, "2027-01-09T00:00")?)?;

        assert_eq!(
            found,
            ["2027-01-02 00:00", "2027-01-02 02:00", "2027-01-08 22:00"]
        );
        Ok(())
    }

    /// A whole year in every zone, across both changes of the clocks: never two runs closer than
    /// asked, and every window begins at its hour.
    #[test]
    fn a_window_keeps_its_step_through_the_changes_of_the_clocks() -> Result<()> {
        for name in ZONES {
            let zone = zone(name)?;
            let from = at(&zone, "2027-01-01T12:00")?;
            let to = at(&zone, "2028-01-01T12:00")?;
            for (start, end) in [("00:00", "04:00"), ("23:00", "03:00"), ("08:00", "18:00")] {
                let when = every(60, Some((start, end)), &[]);
                let found = runs(&when, &zone, from, to);

                for pair in found.windows(2) {
                    assert!(pair[1] - pair[0] >= HOUR, "{name} {start}: {pair:?}");
                }
                let begins = found
                    .iter()
                    .map(|one| local(&zone, *one))
                    .collect::<Result<Vec<_>>>()?;
                let begins = begins
                    .iter()
                    .filter(|one| one.strftime("%H:%M").to_string() == start)
                    .count();
                // The year, give or take the night the clocks skip the hour.
                assert!((363..=367).contains(&begins), "{name} {start}: {begins}");
            }
        }
        Ok(())
    }

    #[test]
    fn each_of_several_times_runs_once_on_its_day() -> Result<()> {
        let zone = zone("America/New_York")?;
        let when = When::Clock {
            days: ALL_DAYS.to_vec(),
            at: "08:00".to_owned(),
            month_day: None,
            month: None,
            also: vec!["13:00".to_owned(), "20:30".to_owned()],
        };
        let from = at(&zone, "2027-03-13T12:00")?;

        let found = shown_runs(&when, &zone, from, at(&zone, "2027-03-14T21:00")?)?;

        assert_eq!(
            found,
            [
                "2027-03-13 13:00",
                "2027-03-13 20:30",
                "2027-03-14 08:00",
                "2027-03-14 13:00",
                "2027-03-14 20:30",
            ]
        );
        Ok(())
    }

    /// The hour the clocks skip lands on one that is asked for too: it runs once there.
    #[test]
    fn two_times_the_clocks_bring_together_run_once() -> Result<()> {
        let zone = zone("America/New_York")?;
        let when = When::Clock {
            days: ALL_DAYS.to_vec(),
            at: "02:30".to_owned(),
            month_day: None,
            month: None,
            also: vec!["03:30".to_owned()],
        };
        let from = at(&zone, "2027-03-14T00:00")?;

        let found = shown_runs(&when, &zone, from, from + 20 * HOUR)?;

        assert_eq!(found, ["2027-03-14 03:30"]);
        Ok(())
    }

    #[test]
    fn what_is_asked_from_any_moment_is_what_the_clock_runs() -> Result<()> {
        let zone = zone("Europe/Lisbon")?;
        let due = at(&zone, "2027-01-01T08:10")?;
        for when in [
            clock(&ALL_DAYS, "08:10", None),
            every(95, None, &[]),
            every(60, Some(("08:10", "18:00")), &[]),
        ] {
            let ran = std::iter::successors(Some(due), |one| next(&when, &zone, *one));
            let ran: Vec<i64> = ran.take_while(|one| *one < due + 40 * DAY).collect();
            let mut from = due;
            while from < due + 39 * DAY {
                let found = from_then(&when, &zone, due, from);
                assert_eq!(
                    found,
                    ran.iter().copied().find(|one| *one >= from),
                    "{when:?}"
                );
                from += 17 * HOUR + 1;
            }
        }
        Ok(())
    }

    #[test]
    fn a_time_of_day_is_read_strictly() {
        for wrong in ["", "7", "7:0", "24:00", "07:60", "007:00", "+7:00", "a:bc"] {
            assert!(time_of_day(wrong).is_none(), "{wrong}");
        }
        assert!(time_of_day("7:05").is_some() && time_of_day("23:59").is_some());
    }
}
