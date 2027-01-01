//! The one clock of the server: it sleeps until the nearest time a routine runs, a thing is told,
//! a message kept for later goes, an automation has something to do or a calendar or an inbox is
//! to be looked at, and does what is due.

use std::{sync::Arc, time::Duration};

use anarchy_store::{Advance, DueItem, Item, PersonId, Quiet};
use jiff::tz::TimeZone;
use serde_json::Value;
use tokio::{task::JoinSet, time::sleep};

use super::{
    change,
    kinds::{self, MEDICINE},
    schedule::{self, HOUR, MINUTE},
};
use crate::{
    Core, CoreError, Event, Inner, log, now,
    routines::away::{AWAY_FOR, PATIENCE},
    unkept::LEFT_FOR,
};

/// The clock of a computer that slept is not the one that counts while waiting, so the wait is cut
/// in pieces and the time of day looked at again.
const LONGEST_NAP: Duration = Duration::from_secs(60);
/// So that one that cannot be moved forward is not tried without rest.
const SHORTEST_NAP: Duration = Duration::from_secs(1);
/// Minutes until one that insists is told again: the last one goes on repeating.
const AGAIN: [i64; 3] = [10, 30, 60];
/// How long one insists.
const INSISTS_FOR: i64 = 12 * HOUR;

/// Never ends by itself.
pub(crate) async fn keep_time(inner: Arc<Inner>) {
    loop {
        // A yes given to messages wakes the clock, as does one given as the server stopped.
        if let Err(error) = inner.send_to_waiting().await {
            log("could not send to who waits", &error);
        }
        let next = next_time(&inner).await.unwrap_or_else(|error| {
            log("could not read when the clock has something to do", &error);
            None
        });
        let changed = inner.rescheduled.notified();
        let waiting = async {
            let Some(next) = next else {
                return std::future::pending().await;
            };
            loop {
                let left = u64::try_from(next.saturating_sub(now())).unwrap_or_default();
                if left == 0 {
                    return;
                }
                sleep(Duration::from_millis(left).min(LONGEST_NAP)).await;
            }
        };
        tokio::select! {
            () = changed => continue,
            () = waiting => {}
        }
        let mut looks = JoinSet::new();
        if let Err(error) = inner.run_due(now(), &mut looks).await {
            log("could not run the routines that were due", &error);
        }
        if let Err(error) = inner.run_waits(now(), &mut looks).await {
            log("could not keep what was left for later", &error);
        }
        inner.spawn(async move {
            looks.join_all().await;
        });
        if let Err(error) = inner.remind_due(now()).await {
            log("could not tell the things that were due", &error);
        }
        if let Err(error) = inner.send_scheduled(now()).await {
            log("could not send what was kept for later", &error);
        }
        if let Err(error) = inner.tell_held(now()).await {
            log("could not tell what the quiet hours held", &error);
        }
        if let Err(error) = inner.tell_unread(now()).await {
            log("could not remind of what was not read", &error);
        }
        if let Err(error) = inner.run_automations(now()).await {
            log("could not run the automations", &error);
        }
        if let Err(error) = inner.sync_due_calendars(now()).await {
            log("could not keep the calendars", &error);
        }
        if let Err(error) = inner.check_due_mail(now()).await {
            log("could not look at the e-mail", &error);
        }
        if let Err(error) = inner.announce_offers(now()).await {
            log("could not show what was left to offer", &error);
        }
        if let Err(error) = inner.look_for_clashes(now()).await {
            log("could not look for plans that clash", &error);
        }
        inner.end_idle_unkept().await;
        // What follows asks a model without anyone having asked: paused bots spend nothing.
        if inner.pause.on() {
            sleep(SHORTEST_NAP).await;
            continue;
        }
        inner.look_at_old(now()).await;
        match inner.take_quiet(now()).await {
            Ok(readings) if !readings.is_empty() => {
                let reader = Arc::clone(&inner);
                inner.spawn(async move { reader.notice(readings, now()).await });
            }
            Ok(_) => {}
            Err(error) => log("could not read the quiet conversations", &error),
        }
        match inner.take_due_tidying(now()).await {
            // It waits for a model, and the clock waits for nobody.
            Ok(due) if !due.is_empty() => {
                let inner_of_looks = Arc::clone(&inner);
                inner.spawn(async move { inner_of_looks.judge(due, now()).await });
            }
            Ok(_) => {}
            Err(error) => log("could not tidy the memory", &error),
        }
        sleep(SHORTEST_NAP).await;
    }
}

async fn next_time(inner: &Inner) -> Result<Option<i64>, CoreError> {
    let (mut routine, item) =
        tokio::try_join!(inner.store.next_routine_at(), inner.store.next_item_at())?;
    let mut automation = inner.next_automation_at().await?;
    let calendar = inner.next_calendar_at().await?;
    let mail = inner.next_mail_at().await?;
    let (wait, mut away, mut tidying, unkept, held, offer, clash) = tokio::try_join!(
        inner.store.next_wait_at(),
        inner.store.next_away_at(AWAY_FOR, PATIENCE),
        inner.store.next_tidying(),
        inner.store.oldest_unkept(),
        inner.store.next_held(),
        inner.store.next_offer_at(),
        inner.store.next_clash_at(),
    )?;
    let mut quiet = inner.store.next_quieted(now()).await?;
    let mut old = inner.next_old_at().await?;
    // What waits for the bots to be back would otherwise wake the clock without rest.
    if inner.pause.on() {
        (routine, automation, away, tidying, quiet, old) = (None, None, None, None, None, None);
    }
    let scheduled = inner.store.next_scheduled().await?;
    let unread = inner.store.next_unread_at().await?;
    let times = routine.into_iter().chain(item).chain(automation);
    Ok(times
        .chain(calendar)
        .chain(mail)
        .chain(wait)
        .chain(away)
        .chain(tidying)
        .chain(held)
        .chain(offer)
        .chain(clash)
        .chain(quiet)
        .chain(old)
        .chain(scheduled)
        .chain(unread)
        .chain(unkept.map(|last| last + LEFT_FOR))
        .min())
}

impl Core {
    /// Tells what is due at a time. The server does it by itself.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn remind_due(&self, at: i64) -> Result<(), CoreError> {
        self.inner.remind_due(at).await
    }
}

impl Inner {
    /// Moves each thing that is due in the same change that notes its notice as to be sent, then
    /// sends what is noted: a server stopped in between sends it when back, and only then.
    async fn remind_due(self: &Arc<Self>, at: i64) -> Result<(), CoreError> {
        let due = self.store.due_items(at).await?;
        let moved = !due.is_empty();
        for due in due {
            let Some(expected) = due.item.remind_at else {
                continue;
            };
            let person = due.item.owner.clone().unwrap_or_else(PersonId::owner);
            let quiet = self.store.person_time(person).await?.quiet;
            let id = due.item.id.clone();
            let to = advance(due, expected, quiet.as_ref(), at);
            self.store.advance_item(id, expected, to).await?;
        }
        for (item, time) in self.store.items_to_tell().await? {
            let inner = Arc::clone(self);
            // A stop of the server waits for this one: dropped between the send and the mark, the
            // notice would go a second time when it is back.
            let telling = self.tasks.spawn(async move {
                let rang = inner.ring_for_thing(&item, time).await;
                let rang = rang.unwrap_or_else(|error| {
                    log("could not call about a thing", &error);
                    false
                });
                if !rang && let Err(error) = inner.remind(&item, time, at).await {
                    log("could not send a reminder", &error);
                }
                inner.store.item_told(item.id, time).await
            });
            if let Ok(told) = telling.await {
                told?;
            }
        }
        if moved {
            self.tell(Event::Items);
        }
        Ok(())
    }
}

/// Told whatever hour it is.
pub(crate) fn insisting_medicine(item: &Item) -> bool {
    item.insist && item.kind == MEDICINE
}

/// Where a thing stands once its time came at `at`.
fn advance(due: DueItem, expected: i64, quiet: Option<&Quiet>, at: i64) -> Advance {
    let DueItem {
        item,
        mut told,
        mut first_told,
    } = due;
    let zone = TimeZone::get(&item.zone).unwrap_or_else(|_| TimeZone::system());
    let warns = schedule::lead(kinds::of(&item.kind).ok().and_then(|kind| kind.warns));
    let (mut day, mut due_at) = (item.day.clone(), item.due_at);
    let next_of = |day: &Option<String>, due_at| {
        schedule::next_of(&zone, &item, day.as_deref()?, due_at, warns)
    };
    // The times that went by while nobody could be told are one.
    while let Some((next_day, next_due, when)) = next_of(&day, due_at) {
        if when > at {
            break;
        }
        (day, due_at, told, first_told) = (Some(next_day), next_due, 0, None);
    }
    let last_day_ends = item
        .data
        .get("until")
        .and_then(Value::as_str)
        .filter(|_| item.kind == MEDICINE)
        .and_then(|until| schedule::end_of(&zone, until));
    // After its last day a medicine is done, and nothing more of it is told.
    if last_day_ends.is_some_and(|end| at >= end) {
        return Advance {
            day,
            due_at,
            remind_at: None,
            told: 0,
            first_told: None,
            telling: None,
            done_at: Some(at),
        };
    }
    let following = next_of(&day, due_at)
        .map(|(.., when)| when)
        .or(last_day_ends);
    let insisting_medicine = insisting_medicine(&item);
    let held = quiet
        .filter(|_| !insisting_medicine)
        .and_then(|quiet| schedule::quiet_until(quiet, at));
    let (remind_at, telling) =
        if item.kind == MEDICINE && change::taken(&item, day.as_deref(), due_at) {
            // Marked before its hour: nothing to tell, and on to the next.
            (told, first_told) = (0, None);
            (following, None)
        } else if held.is_some() {
            (held, None)
        } else if item.insist && first_told.is_some_and(|first| at - first >= INSISTS_FOR) {
            (told, first_told) = (0, None);
            (following, None)
        } else {
            told += 1;
            first_told = first_told.or(Some(at));
            let index = usize::try_from(told - 1).unwrap_or(usize::MAX);
            let again = item
                .insist
                .then(|| at + AGAIN[index.min(AGAIN.len() - 1)] * MINUTE);
            (again.into_iter().chain(following).min(), Some(expected))
        };
    Advance {
        day,
        due_at,
        remind_at,
        told,
        first_told,
        telling,
        done_at: None,
    }
}

#[cfg(test)]
mod tests {
    use anarchy_store::{ItemId, Period, Priority, Repeat};
    use anyhow::{Context, Result};
    use serde_json::Map;

    use super::{super::change::Writing, *};

    fn at(text: &str) -> Result<i64> {
        let zone = TimeZone::get("America/Sao_Paulo")?;
        schedule::typed(&zone, text)
            .and_then(|(_, at)| at)
            .context("no hour")
    }

    /// Something due at this hour, and told at it.
    fn thing(kind: &str, when: &str) -> Result<Item> {
        let due_at = at(when)?;
        Ok(Item {
            id: ItemId::random(),
            kind: kind.to_owned(),
            owner: None,
            list: String::new(),
            title: "Remédio".to_owned(),
            text: String::new(),
            data: Map::new(),
            day: when.get(..10).map(str::to_owned),
            due_at: Some(due_at),
            zone: "America/Sao_Paulo".to_owned(),
            repeat: None,
            remind_at: Some(due_at),
            insist: false,
            done_at: None,
            version: 1,
            made_by: "Nina".to_owned(),
            conversation_id: None,
            created_at: 0,
            changed_at: 0,
            stage: None,
            agent_id: None,
            position: None,
            progress: None,
            reason: None,
            priority: Priority::default(),
            parent: None,
            waits_for: None,
            proposed: false,
            ring: None,
        })
    }

    /// Goes on from each telling to the next, and returns the minutes after the first at which each
    /// one happens.
    fn tellings(mut item: Item, quiet: Option<&Quiet>) -> Vec<i64> {
        let first = item.remind_at.unwrap_or_default();
        let (mut told, mut first_told) = (0, None);
        let mut minutes = Vec::new();
        while let Some(expected) = item.remind_at {
            let due = DueItem {
                item: item.clone(),
                told,
                first_told,
            };
            let to = advance(due, expected, quiet, expected);
            if to.telling.is_some() {
                minutes.push((expected - first) / MINUTE);
            }
            (told, first_told) = (to.told, to.first_told);
            (item.day, item.due_at, item.remind_at) = (to.day, to.due_at, to.remind_at);
        }
        minutes
    }

    #[test]
    fn one_is_told_once_and_one_that_insists_again_until_half_a_day_passed() -> Result<()> {
        let once = thing("reminder", "2027-03-01T08:00")?;
        let insisting = Item {
            insist: true,
            ..once.clone()
        };

        assert_eq!(tellings(once, None), [0]);
        let mut expected = vec![0, 10, 40];
        expected.extend((100..=700).step_by(60));
        assert_eq!(tellings(insisting, None), expected);
        Ok(())
    }

    #[test]
    fn quiet_hours_hold_all_but_a_medicine_that_insists() -> Result<()> {
        let quiet = Quiet {
            from: "22:00".to_owned(),
            to: "07:00".to_owned(),
            zone: "America/Sao_Paulo".to_owned(),
            days: vec![1, 2, 3, 4, 5, 6, 7],
        };
        let late = thing("medicine", "2027-03-01T23:00")?;
        let insisting = Item {
            insist: true,
            ..late.clone()
        };

        assert_eq!(tellings(late, Some(&quiet)), [8 * 60]);
        assert_eq!(tellings(insisting, Some(&quiet)).first(), Some(&0));
        Ok(())
    }

    /// A medicine of two doses a day, until the end of `until`.
    fn two_a_day(until: &str) -> Result<Item> {
        let mut item = Item {
            repeat: Some(Repeat {
                every: Period::Day,
                weekdays: Vec::new(),
                month_day: None,
                month: None,
                times: vec!["08:00".to_owned(), "20:00".to_owned()],
                until: Some(until.to_owned()),
            }),
            ..thing("medicine", "2027-03-01T08:00")?
        };
        item.data.insert("until".to_owned(), until.into());
        Ok(item)
    }

    #[test]
    fn a_medicine_is_told_until_its_last_day_and_not_what_was_taken_before() -> Result<()> {
        for name in ["America/Sao_Paulo", "Pacific/Auckland"] {
            let zone = TimeZone::get(name)?;
            let due_at = schedule::typed(&zone, "2027-03-01T08:00").and_then(|(_, at)| at);
            let mut item = Item {
                zone: name.to_owned(),
                due_at,
                remind_at: due_at,
                ..two_a_day("2027-03-02")?
            };
            // The one of the last morning was taken the night before.
            item.data
                .insert("marks".to_owned(), serde_json::json!(["2027-03-02 08:00"]));
            let (mut told, mut first_told, mut done_at) = (0, None, None);
            let mut tellings = Vec::new();
            while let Some(expected) = item.remind_at {
                let due = DueItem {
                    item: item.clone(),
                    told,
                    first_told,
                };
                let to = advance(due, expected, None, expected);
                if to.telling.is_some() {
                    let local = schedule::local(&zone, expected).context("no time")?;
                    tellings.push(local.strftime("%d %H:%M").to_string());
                }
                (told, first_told, done_at) = (to.told, to.first_told, to.done_at);
                (item.day, item.due_at, item.remind_at) = (to.day, to.due_at, to.remind_at);
            }

            assert_eq!(tellings, ["01 08:00", "01 20:00", "02 20:00"], "{name}");
            assert_eq!(done_at, schedule::end_of(&zone, "2027-03-02"), "{name}");
        }
        Ok(())
    }

    #[test]
    fn a_dose_marked_before_its_hour_is_not_told_and_one_taken_back_is() -> Result<()> {
        let writing = Writing {
            sight: None,
            divides: None,
            zone: TimeZone::get("America/Sao_Paulo")?,
            zone_name: "America/Sao_Paulo".to_owned(),
            now: at("2027-03-01T07:00")?,
            by: "Ana".to_owned(),
            conversation_id: None,
        };
        let item = two_a_day("2027-03-01")?;
        let morning = item.remind_at.context("no time")?;
        // Minutes after the hour of the morning dose.
        let evening = 12 * 60;

        let taken = writing.mark(item, true, Some("08:00"))?;
        assert_eq!(tellings(taken.clone(), None), [0]);
        assert_eq!(taken.remind_at, Some(morning + evening * MINUTE));

        let back = writing.mark(taken, false, Some("08:00"))?;
        assert_eq!(back.remind_at, Some(morning));
        assert_eq!(tellings(back.clone(), None), [0, evening]);

        // The one still to come is left where it is, and not told while it is marked.
        let ahead = writing.mark(back, true, Some("20:00"))?;
        assert_eq!(tellings(ahead.clone(), None), [0]);
        let back = writing.mark(ahead, false, Some("20:00"))?;
        assert_eq!(tellings(back, None), [0, evening]);
        Ok(())
    }

    #[test]
    fn what_repeats_goes_on_and_times_that_went_by_are_told_once() -> Result<()> {
        let item = Item {
            repeat: Some(Repeat {
                every: Period::Day,
                weekdays: Vec::new(),
                month_day: None,
                month: None,
                times: vec!["08:00".to_owned()],
                until: None,
            }),
            ..thing("reminder", "2027-03-01T08:00")?
        };
        let expected = item.remind_at.context("no time")?;
        let due = DueItem {
            item,
            told: 0,
            first_told: None,
        };

        // The server was off for days.
        let to = advance(due, expected, None, at("2027-03-04T12:00")?);

        assert_eq!(to.day.as_deref(), Some("2027-03-04"));
        assert_eq!(to.remind_at, Some(at("2027-03-05T08:00")?));
        assert_eq!(to.telling, Some(expected));
        Ok(())
    }
}
