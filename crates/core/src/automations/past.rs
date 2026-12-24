//! "See with what already happened": the events of the last days passed through what a plan asks
//! for, without a bot and without doing anything.

use std::{collections::BTreeMap, sync::Arc};

use anarchy_store::{
    AutomationPlan, EVENT_SOON, ITEM_DUE, ITEM_LATE, MAIL_ARRIVED, Missing, PastVerdict, PersonId,
    Tally, item_data,
};

use super::{
    checked_event,
    missing::{came, deadlines, is_known},
    time_of,
};
use crate::{Core, CoreError, Inner, items::schedule, now};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// How far back the look goes.
const BACK: i64 = 30 * DAY;
/// The longest period, so that the first day looked at has all of its own.
const PERIOD: i64 = 35 * DAY;

impl Core {
    /// What a plan, saved or not, would have done with the events of the last 30 days of what that
    /// person may see.
    ///
    /// # Errors
    ///
    /// Fails when the plan is not valid, or what it listens to cannot be read.
    pub async fn automation_past(
        &self,
        by: PersonId,
        mut plan: AutomationPlan,
    ) -> Result<Tally, CoreError> {
        checked_event(&mut plan)?;
        let at = now();
        match plan.missing {
            Some(missing) => self.inner.days_missed(by, plan, missing, at).await,
            None => {
                let events = self.inner.events_of_time(by, plan, at - BACK, at).await?;
                Ok(events.close())
            }
        }
    }
}

impl Inner {
    /// The days, of the last ones, by which nothing came.
    async fn days_missed(
        self: &Arc<Self>,
        person: PersonId,
        plan: AutomationPlan,
        missing: Missing,
        now: i64,
    ) -> Result<Tally, CoreError> {
        let (zone, _) = self.zone_of(Some(person.clone())).await?;
        let mut days = Tally::new(plan.clone());
        let events = self
            .events_of_time(person, plan, now - BACK - PERIOD, now)
            .await?;
        days.since = events.since;
        let mut at = now;
        while let Some((deadline, _)) = deadlines(missing, &zone, at) {
            if deadline.at <= now - BACK {
                break;
            }
            if is_known(&events, deadline) && !came(&events, deadline) {
                days.keep(deadline.at, String::new(), PastVerdict::Would);
            }
            at = deadline.at - 1;
        }
        Ok(days.close())
    }

    /// The events of a plan between two moments, wherever they are kept.
    pub(super) async fn events_of_time(
        self: &Arc<Self>,
        person: PersonId,
        plan: AutomationPlan,
        from: i64,
        to: i64,
    ) -> Result<Tally, CoreError> {
        let (event, with) = (plan.event.clone(), plan.with.clone());
        let mut events = self
            .store
            .past_events(person.clone(), plan, from, to)
            .await?;
        match event.as_str() {
            ITEM_DUE | ITEM_LATE => {
                self.times_past(person, &event, &with, (from, to), &mut events)
                    .await?;
            }
            EVENT_SOON => {
                self.soon_past(person, &with, (from, to), &mut events)
                    .await?;
            }
            MAIL_ARRIVED => self.mail_past(person, from, &mut events).await?,
            _ => {}
        }
        Ok(events)
    }

    /// The times of things that came, as the clock would have told them.
    async fn times_past(
        &self,
        person: PersonId,
        event: &str,
        with: &BTreeMap<String, String>,
        (from, to): (i64, i64),
        events: &mut Tally,
    ) -> Result<(), CoreError> {
        let (zone, _) = self.zone_of(Some(person.clone())).await?;
        let date = |at| schedule::local(&zone, at).map(|local| local.date().to_string());
        // A thing is told after its day, by a few of them at most.
        let (Some(first), Some(last)) = (date(from - 7 * DAY), date(to + DAY)) else {
            return Ok(());
        };
        for item in self.store.dated_items(person, first, last).await? {
            let Some(at) = time_of(event, with, &item) else {
                continue;
            };
            // One done before its time is told of by neither.
            if item.done_at.is_some_and(|done| done <= at) || !(from..=to).contains(&at) {
                continue;
            }
            events.add(at, &item_data(&item));
        }
        Ok(())
    }
}
