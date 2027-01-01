//! When a new version may be taken by itself: at any hour nobody uses the server, or only between
//! 2:00 and 5:00 of the house, on the clock of its zone, so that a change of summer time only
//! makes a night shorter or longer.

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

const FROM: i8 = 2;
const TO: i8 = 5;
/// After this many nights of somebody using it, the owner is told.
const WAITS: u8 = 7;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Nights {
    count: u8,
    /// The last night that was counted, by its date.
    last: Option<String>,
    told: bool,
}

/// What to do about a version that waits to be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    Update,
    /// The owner is to be told that it has waited for long.
    Tell,
    Wait,
}

/// The night `now` is in, when it is one.
pub(crate) fn night(now: i64, zone: &TimeZone) -> Option<Date> {
    let local = Timestamp::from_millisecond(now)
        .ok()?
        .to_zoned_datetime(zone.clone());
    (FROM..TO).contains(&local.hour()).then(|| local.date())
}

/// What a server that wants to take a version does at `now`, somebody using it or not.
pub(crate) fn turn(
    nights: &mut Nights,
    at_night: bool,
    unused: bool,
    now: i64,
    zone: &TimeZone,
) -> Turn {
    let tonight = night(now, zone);
    if unused && (!at_night || tonight.is_some()) {
        return Turn::Update;
    }
    match tonight.map(|date| date.to_string()) {
        Some(date) if at_night && nights.last.as_ref() != Some(&date) => {
            nights.last = Some(date);
            nights.count = nights.count.saturating_add(1);
        }
        // Only once the seventh night is over: it may still have a quiet hour.
        None if at_night && !nights.told && nights.count >= WAITS => {
            nights.told = true;
            return Turn::Tell;
        }
        _ => {}
    }
    Turn::Wait
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use jiff::ZonedDateTime;

    use super::*;

    /// The moment the clocks of `zone` show `local`.
    fn at(zone: &str, local: &str) -> Result<i64> {
        let shown: ZonedDateTime = format!("{local}[{zone}]").parse()?;
        Ok(shown.timestamp().as_millisecond())
    }

    #[test]
    fn the_night_is_from_two_to_five_across_both_changes_of_summer_time() -> Result<()> {
        // The nights the clocks spring ahead and fall back, north of the line and south of it.
        for (name, spring, autumn) in [
            ("America/New_York", "2027-03-14", "2027-11-07"),
            ("Europe/Lisbon", "2027-03-28", "2027-10-31"),
            ("America/Santiago", "2027-09-05", "2027-04-04"),
        ] {
            let zone = TimeZone::get(name)?;
            for day in [spring, autumn] {
                let from = at(name, &format!("{day}T00:00"))?;
                // Each quarter of an hour of the first hours, counted as the clock shows them.
                let in_the_night = (0..32)
                    .map(|quarter| from + quarter * 15 * 60 * 1000)
                    .filter(|&now| night(now, &zone).is_some())
                    .count();
                // Two to five as the clock shows them, however long the night was.
                assert!((8..=16).contains(&in_the_night), "{zone:?} {day}");
                assert!(night(at(name, &format!("{day}T03:30"))?, &zone).is_some());
                assert!(night(at(name, &format!("{day}T05:00"))?, &zone).is_none());
                // An hour the clocks never skip to the night.
                assert!(night(at(name, &format!("{day}T00:30"))?, &zone).is_none());
            }
        }
        Ok(())
    }

    #[test]
    fn any_hour_takes_it_as_soon_as_nobody_uses_the_server() -> Result<()> {
        let zone = TimeZone::UTC;
        let noon = at("UTC", "2027-01-01T12:00")?;

        let mut nights = Nights::default();
        assert_eq!(turn(&mut nights, false, true, noon, &zone), Turn::Update);
        assert_eq!(turn(&mut nights, false, false, noon, &zone), Turn::Wait);
        assert_eq!(nights, Nights::default());
        Ok(())
    }

    #[test]
    fn at_night_only_it_waits_and_tells_once_after_seven_nights_of_use() -> Result<()> {
        let zone = TimeZone::UTC;
        let mut nights = Nights::default();
        assert_eq!(
            turn(
                &mut nights,
                true,
                true,
                at("UTC", "2027-01-01T12:00")?,
                &zone
            ),
            Turn::Wait
        );

        for day in 1..=7 {
            // Two looks of one night count once.
            for hour in ["02:10", "04:10"] {
                let now = at("UTC", &format!("2027-01-0{day}T{hour}"))?;
                assert_eq!(turn(&mut nights, true, false, now, &zone), Turn::Wait);
            }
            let after = at("UTC", &format!("2027-01-0{day}T06:00"))?;
            let told = turn(&mut nights, true, false, after, &zone);
            assert_eq!(told == Turn::Tell, day == 7, "night {day}");
        }
        let later = at("UTC", "2027-01-08T06:00")?;
        assert_eq!(turn(&mut nights, true, false, later, &zone), Turn::Wait);
        let quiet = at("UTC", "2027-01-09T02:30")?;
        assert_eq!(turn(&mut nights, true, true, quiet, &zone), Turn::Update);
        Ok(())
    }
}
