//! Silence until a day, and routines that skip until one: what the holidays need.

use std::sync::Arc;

use anarchy_store::{PersonId, RoutineId, When};
use jiff::{civil::Date, tz::TimeZone};

use super::{Of, Setting, apply::Current};
use crate::{
    CoreError, Event, Inner,
    items::schedule::{date, instant},
    now,
    routines::calendar,
};

const UNTIL: &str = "until:";
const OFF: &str = "off";

/// `until:YYYY-MM-DD` when the day is still ahead of the one of `at`, or `off`.
pub(super) fn wanted_until(asked: &str, today: Date) -> Result<String, CoreError> {
    let asked = asked.trim().to_lowercase();
    if asked == OFF {
        return Ok(asked);
    }
    let day = asked.strip_prefix(UNTIL).unwrap_or(&asked);
    date(day)
        .filter(|day| *day >= today)
        .map(|day| format!("{UNTIL}{day}"))
        .ok_or(CoreError::Invalid(
            "say a day still ahead, as until:YYYY-MM-DD",
        ))
}

/// When the day of a value ends: the first moment of the next one.
fn end_of(zone: &TimeZone, value: &str) -> Option<i64> {
    let day = date(value.strip_prefix(UNTIL)?)?.tomorrow().ok()?;
    instant(zone, day.at(0, 0, 0, 0))
}

/// The value a moment is shown as: the last day that is all of it.
fn shown_as(zone: &TimeZone, until: Option<i64>) -> String {
    let day = until
        .filter(|until| *until > now())
        .and_then(|until| jiff::Timestamp::from_millisecond(until - 1).ok())
        .map(|last| last.to_zoned_datetime(zone.clone()).date());
    day.map_or_else(|| OFF.to_owned(), |day| format!("{UNTIL}{day}"))
}

impl Inner {
    /// The zone of a person, and the day it is there.
    pub(crate) async fn zone_and_today(
        &self,
        person: &PersonId,
    ) -> Result<(TimeZone, Date), CoreError> {
        let zone = self.zone_of(Some(person.clone())).await?.0;
        let today = jiff::Timestamp::now()
            .to_zoned_datetime(zone.clone())
            .date();
        Ok((zone, today))
    }

    pub(super) async fn quiet_now(
        &self,
        setting: Setting,
        of: &Of,
        target: Option<&str>,
    ) -> Result<Current, CoreError> {
        let zone = self.zone_of(Some(of.person.clone())).await?.0;
        if setting == Setting::Silence {
            let time = self.store.person_time(of.person.clone()).await?;
            return Ok(Current {
                value: shown_as(&zone, time.silent_until),
                name: None,
                kept: None,
            });
        }
        let routine = self
            .routine_of(of, target)
            .await?
            .ok_or(CoreError::Invalid("there is no such one"))?;
        let until = self.store.routine_skip(routine.plan.id).await?;
        Ok(Current {
            value: shown_as(&zone, until),
            name: Some(routine.plan.name),
            kept: None,
        })
    }

    pub(super) async fn set_quiet_until(
        self: &Arc<Self>,
        setting: Setting,
        of: &Of,
        target: Option<&str>,
        value: &str,
    ) -> Result<(), CoreError> {
        let zone = self.zone_of(Some(of.person.clone())).await?.0;
        let until = end_of(&zone, value);
        if setting == Setting::Silence {
            self.store
                .set_silent_until(of.person.clone(), until)
                .await?;
            // What was held for later is looked at again.
            self.store.release_held(of.person.clone(), now()).await?;
        } else {
            let id: RoutineId = target
                .and_then(|target| target.parse().ok())
                .ok_or(CoreError::Invalid("say which one"))?;
            let routine = self
                .routine_of(of, target)
                .await?
                .ok_or(CoreError::Invalid("there is no such one"))?;
            let plan = routine.plan;
            let zone = TimeZone::get(&plan.zone).map_err(|_| CoreError::Invalid("no such zone"))?;
            if matches!(plan.when, When::Call) {
                return Err(CoreError::Invalid("this routine has no hour to skip"));
            }
            // The run at midnight itself is not skipped.
            let after = until.map_or_else(now, |until| until - 1);
            let next = calendar::next(&plan.when, &zone, after);
            self.store.skip_routine(id, until, next).await?;
            self.tell(Event::Routines);
        }
        self.rescheduled.notify_one();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn a_day_ahead_is_taken_and_one_gone_is_not() -> Result<()> {
        let today: Date = "2026-12-24".parse()?;

        assert_eq!(wanted_until("2027-01-05", today)?, "until:2027-01-05");
        assert_eq!(wanted_until("until:2026-12-24", today)?, "until:2026-12-24");
        assert_eq!(wanted_until("off", today)?, "off");
        assert!(wanted_until("2026-12-23", today).is_err());
        assert!(wanted_until("friday", today).is_err());
        Ok(())
    }

    #[test]
    fn a_silence_is_shown_as_its_last_day() -> Result<()> {
        let zone = TimeZone::get("America/Sao_Paulo")?;
        let until = end_of(&zone, "until:2999-01-05");

        assert_eq!(shown_as(&zone, until), "until:2999-01-05");
        assert_eq!(shown_as(&zone, Some(1)), "off");
        Ok(())
    }
}
