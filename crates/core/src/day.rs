//! What a turn is told of the day, which the model cannot know: the time where its person is, what
//! comes next and what is still open. It goes after all else in the message, never in what the
//! session is told it is, so that the beginning stays the same.

use anarchy_store::{Around, Item, StartedTurn};
use jiff::{ToSpan, tz::TimeZone};

use crate::{
    Inner,
    calendar::events_of,
    items::schedule,
    log, now,
    prompt::{cut_line, marked},
};

/// Appointments and open things told at most.
const APPOINTMENTS: usize = 3;
const OPEN: usize = 5;
/// Characters of each title.
const TITLE: usize = 60;
/// How far ahead an appointment is told.
const AHEAD: i64 = 48 * 60 * 60 * 1000;
/// How far back something still open is told.
const OVERDUE_DAYS: i64 = 30;

/// The zone of a person, or the one of this computer.
pub(crate) fn zone_named(kept: Option<String>) -> (TimeZone, String) {
    let known = kept.and_then(|name| Some((TimeZone::get(&name).ok()?, name)));
    known.unwrap_or_else(|| {
        let zone = TimeZone::system();
        let name = zone.iana_name().unwrap_or("UTC").to_owned();
        (zone, name)
    })
}

impl Inner {
    /// What goes at the end of the message of a turn, for whoever it answers and nobody else.
    pub(crate) async fn day_line(&self, turn: &StartedTurn) -> String {
        let at = now();
        // Wider than any zone: the days are picked again in the zone of the person.
        let day_of = |days: i64| {
            let date = schedule::local(&TimeZone::UTC, at).map(|now| now.date());
            date.and_then(|date| date.checked_add(days.days()).ok())
                .map(|date| date.to_string())
                .unwrap_or_default()
        };
        let around = Around {
            first_day: day_of(-OVERDUE_DAYS),
            last_day: day_of(3),
            from: at,
            to: at + AHEAD,
        };
        let agent = &turn.agent;
        let calendar = agent.persona.is_some() || agent.profile.tools.calendar;
        let kept = match self.store.day(turn.id, around, calendar).await {
            Ok(kept) => kept,
            Err(error) => {
                log("could not read the day of the person", &error);
                return String::new();
            }
        };
        let (zone, name) = zone_named(kept.zone);
        let Some(here) = schedule::local(&zone, at) else {
            return String::new();
        };
        let time = here.strftime("%A %Y-%m-%d %H:%M");
        let events = kept
            .events
            .iter()
            .flat_map(|one| events_of(one, &zone, at, at + AHEAD))
            .map(|event| {
                let day = event.day.clone();
                (
                    day,
                    event.day.is_none().then_some(event.start_at),
                    event.title,
                )
            });
        let told = told(
            &zone,
            at,
            &here.date().to_string(),
            kept.items,
            events.collect(),
        );
        let told = if told.is_empty() {
            told
        } else {
            format!(". Coming up and still open:\n{}", marked(&told))
        };
        format!("\n\n[Now for the person: {time}, {name}{told}]")
    }
}

/// A dated thing: its day when it has no hour, its instant when it has, and its title.
type Dated = (Option<String>, Option<i64>, String);

/// The lines of what comes next and what is open. Empty when there is neither.
fn told(zone: &TimeZone, at: i64, today: &str, items: Vec<Item>, events: Vec<Dated>) -> String {
    let soon = schedule::local(zone, at + AHEAD)
        .map(|end| end.date().to_string())
        .unwrap_or_default();
    let (appointments, open): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|item| item.kind == "appointment");
    // The day of an instant in the zone of the person, and how each is written.
    let written = |(day, instant, title): Dated| {
        let when = match instant.and_then(|instant| schedule::local(zone, instant)) {
            Some(local) => local.strftime("%m-%d %H:%M").to_string(),
            None => day?.get(5..)?.to_owned(),
        };
        Some(format!("- {when} {}", cut_line(&title, TITLE)))
    };
    let dated = |item: Item| (item.day, item.due_at, item.title);
    let mut next: Vec<Dated> = appointments
        .into_iter()
        .filter(|item| {
            let day = item.day.as_deref().unwrap_or_default();
            item.due_at
                .map_or(day >= today && day <= soon.as_str(), |due| {
                    due >= at && due <= at + AHEAD
                })
        })
        .map(dated)
        .chain(events)
        .collect();
    next.sort_by_key(|(day, instant, _)| {
        let on = instant.and_then(|instant| schedule::local(zone, instant));
        let day = on.map(|on| on.date().to_string()).or_else(|| day.clone());
        (day, *instant)
    });
    let next: Vec<_> = next
        .into_iter()
        .filter_map(written)
        .take(APPOINTMENTS)
        .collect();
    let open: Vec<_> = open
        .into_iter()
        .filter(|item| item.day.as_deref().is_some_and(|day| day <= today))
        .map(dated)
        .filter_map(written)
        .take(OPEN)
        .collect();
    [("Next", next), ("Open", open)]
        .into_iter()
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(heading, lines)| format!("{heading}:\n{}", lines.join("\n")))
        .collect::<Vec<_>>()
        .join("\n")
}
