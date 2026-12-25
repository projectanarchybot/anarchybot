//! Making, changing and removing an event of a calendar server. What will be written is worked out
//! first and shown to the person; only what was shown is written.

use std::sync::Arc;

use anarchy_store::{
    CalendarId, CalendarKind, CalendarObject, CalendarSource, CalendarSync, ConversationId,
    KeptObject, PersonId, StoreError,
};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use serde::Deserialize;

use super::{
    event::{self, Moment, moment, moment_like, utc},
    ical::{self, Component, Property},
    refused,
    sync::{Linked, news},
};
use crate::{Core, CoreError, Inner, items::schedule, now};

const HOUR: i64 = 60 * 60 * 1000;
const LONGEST_TEXT: usize = 4_000;

/// An event as it is to be written: what is left out stays as it was.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EventInput {
    /// Of one there is.
    pub id: Option<String>,
    /// The name of the calendar of a new one.
    pub calendar: Option<String>,
    pub title: Option<String>,
    /// `YYYY-MM-DD` for a whole day, or `YYYY-MM-DDTHH:MM`.
    pub start: Option<String>,
    /// The last day, or the hour it ends.
    pub end: Option<String>,
    pub place: Option<String>,
    pub notes: Option<String>,
    pub remove: bool,
    /// Every time of one that repeats, and not only the one of the id.
    pub all: bool,
}

/// A write worked out and not yet done.
#[derive(Debug)]
pub(super) struct Planned {
    source: CalendarSource,
    pub(super) href: String,
    /// Of what is there; absent for a new one.
    etag: Option<String>,
    /// As it was written; absent for a new one.
    pub(super) before: Option<String>,
    /// Absent to remove the whole of it.
    calendar: Option<Component>,
    /// What the person is shown.
    pub(super) shown: String,
}

impl Planned {
    /// A write that puts a calendar in the place of what was there, with nothing to show.
    pub(super) fn replacing(
        source: CalendarSource,
        href: String,
        etag: String,
        calendar: Component,
    ) -> Self {
        Self {
            source,
            href,
            etag: Some(etag),
            before: None,
            calendar: Some(calendar),
            shown: String::new(),
        }
    }

    pub(super) fn source_id(&self) -> CalendarId {
        self.source.id.clone()
    }
}

fn no(why: &str) -> CoreError {
    StoreError::Refused(why.to_owned()).into()
}

/// When an event begins and what comes right after it ends, as typed.
fn typed(
    zone: &TimeZone,
    input: &EventInput,
    before: Option<(Moment, Moment)>,
) -> Result<(Moment, Moment), CoreError> {
    let read = |text: &str| {
        let (day, at) = schedule::typed(zone, text)
            .ok_or_else(|| no("times are YYYY-MM-DD or YYYY-MM-DDTHH:MM"))?;
        Ok::<_, CoreError>(at.map_or(Moment::Day(day), Moment::At))
    };
    let after = |day: Date| {
        day.checked_add(1.day())
            .map_err(|_| no("that day is too far"))
    };
    let start = match &input.start {
        Some(start) => read(start)?,
        None => before.ok_or_else(|| no("a new event needs a start"))?.0,
    };
    let end = match (&input.end, start, before) {
        (Some(end), ..) => match read(end)? {
            Moment::Day(last) => Moment::Day(after(last)?),
            at => at,
        },
        // Moved, it lasts as long as before.
        (None, Moment::Day(day), Some((Moment::Day(from), Moment::Day(to)))) => {
            let lasts = to.since(from).map_err(|_| no("that day is too far"))?;
            Moment::Day(
                day.checked_add(lasts)
                    .map_err(|_| no("that day is too far"))?,
            )
        }
        (None, Moment::At(at), Some((Moment::At(from), Moment::At(to)))) => {
            Moment::At(at + (to - from))
        }
        (None, Moment::Day(day), _) => Moment::Day(after(day)?),
        (None, Moment::At(at), _) => Moment::At(at + HOUR),
    };
    let ordered = match (start, end) {
        (Moment::Day(start), Moment::Day(end)) => start < end,
        (Moment::At(start), Moment::At(end)) => start <= end,
        _ => return Err(no("start and end are both days or both hours")),
    };
    if !ordered {
        return Err(no("it ends before it starts"));
    }
    Ok((start, end))
}

/// When a component begins and ends, when it says.
pub(super) fn times_of(event: &Component, zone: &TimeZone) -> Option<(Moment, Moment)> {
    let (start, ..) = moment(event, "DTSTART", zone)?;
    let calendar = Component {
        inner: vec![Component {
            properties: event
                .properties
                .iter()
                .filter(|one| ["DTSTART", "DTEND", "DURATION"].contains(&one.name.as_str()))
                .cloned()
                .collect(),
            ..Component::new("VEVENT")
        }],
        ..Component::default()
    };
    let found = event::occurrences(&calendar, zone, i64::MIN, i64::MAX);
    let one = found.first()?;
    let end = match start {
        Moment::Day(_) => Moment::Day(one.last_day?.tomorrow().ok()?),
        Moment::At(_) => Moment::At(one.end_at),
    };
    Some((start, end))
}

/// Writes into a component what the input says of it.
fn apply(event: &mut Component, input: &EventInput, zone: &TimeZone) -> Result<(), CoreError> {
    for (name, value) in [
        ("SUMMARY", &input.title),
        ("LOCATION", &input.place),
        ("DESCRIPTION", &input.notes),
    ] {
        match value.as_deref().map(str::trim) {
            Some(value) if value.len() > LONGEST_TEXT => return Err(no("the text is too long")),
            Some("") => event.remove(name),
            Some(value) => event.set(Property::text(name, value)),
            None => {}
        }
    }
    if input.start.is_some() || input.end.is_some() {
        let (start, end) = typed(zone, input, times_of(event, zone))?;
        event.remove("DURATION");
        event.set(moment_like("DTSTART", None, start));
        event.set(moment_like("DTEND", None, end));
    }
    let number: u32 = event
        .value("SEQUENCE")
        .and_then(|number| number.parse().ok())
        .unwrap_or_default();
    event.set(Property::new(
        "SEQUENCE",
        number.saturating_add(1).to_string(),
    ));
    event.set(Property::new("DTSTAMP", utc(now())));
    Ok(())
}

/// What the person reads of an event.
fn shown(what: &str, calendar: &str, event: &Component, zone: &TimeZone) -> String {
    let write = |moment: Moment| match moment {
        Moment::Day(day) => day.to_string(),
        Moment::At(at) => schedule::local(zone, at)
            .map(|at| at.strftime("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default(),
    };
    let when = times_of(event, zone).map(|(start, end)| {
        let end = match end {
            Moment::Day(after) => Moment::Day(after.yesterday().unwrap_or(after)),
            at => at,
        };
        format!("{} to {}", write(start), write(end))
    });
    let lines = [
        format!("{what}: {calendar}"),
        event.text("SUMMARY"),
        when.unwrap_or_default(),
        event.text("LOCATION"),
        event.text("DESCRIPTION"),
    ];
    let lines: Vec<_> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    lines.join("\n")
}

/// The id of an event shown: the number of its object and, for one of a repeating one, the moment
/// it was to happen.
pub(super) fn parse_id(id: &str, zone: &TimeZone) -> Option<(i64, Option<Moment>)> {
    let (number, slot) = match id.split_once('-') {
        Some((number, slot)) => (number, Some(slot)),
        None => (id, None),
    };
    let slot = match slot {
        Some(slot) => {
            let property = Property::new("RECURRENCE-ID", slot);
            let event = Component {
                properties: vec![property],
                ..Component::new("VEVENT")
            };
            Some(moment(&event, "RECURRENCE-ID", zone)?.0)
        }
        None => None,
    };
    Some((number.parse().ok()?, slot))
}

impl Inner {
    /// Works out what a write would do, without doing it.
    pub(super) async fn plan_event(
        &self,
        person: PersonId,
        input: &EventInput,
    ) -> Result<Planned, CoreError> {
        let (zone, _) = self.zone_of(Some(person.clone())).await?;
        let Some(id) = &input.id else {
            return self.plan_new(person, input, &zone).await;
        };
        let (number, slot) = parse_id(id, &zone).ok_or(StoreError::NotFound("event"))?;
        let KeptObject {
            source_id,
            href,
            etag,
            text,
            ..
        } = self.store.calendar_object(person.clone(), number).await?;
        let source = self.calendar(person, &source_id).await?;
        if source.kind != CalendarKind::Caldav {
            return Err(no("that calendar is only read"));
        }
        let mut calendar = ical::parse(&text).ok_or_else(|| no("it cannot be read"))?;
        let repeats = event::master(&calendar).is_some_and(|one| one.value("RRULE").is_some());
        let one_time = slot.filter(|_| !input.all && repeats);
        let what = match (input.remove, one_time, repeats) {
            (true, Some(_), _) => "Remove this time from",
            (true, None, true) => "Remove every time from",
            (true, None, false) => "Remove from",
            (false, Some(_), _) => "Change this time in",
            (false, None, true) => "Change every time in",
            (false, None, false) => "Change in",
        };
        let shown_event = match one_time {
            Some(slot) => Some(change_one(&mut calendar, slot, input, &zone)?),
            None => {
                if repeats && (input.start.is_some() || input.end.is_some()) {
                    return Err(no(
                        "the hour of every time is not changed here: change one time, by its id",
                    ));
                }
                let first = event::master(&calendar)
                    .or_else(|| calendar.events().next())
                    .cloned();
                if input.remove {
                    first
                } else {
                    for one in &mut calendar.inner {
                        if one.name == "VEVENT" {
                            apply(one, input, &zone)?;
                        }
                    }
                    event::master(&calendar)
                        .or_else(|| calendar.events().next())
                        .cloned()
                }
            }
        };
        let shown_event = shown_event.ok_or_else(|| no("it cannot be read"))?;
        let shown = shown(what, &source.name, &shown_event, &zone);
        let keeps = !input.remove || one_time.is_some();
        Ok(Planned {
            source,
            href,
            etag: Some(etag),
            before: Some(text),
            calendar: keeps.then_some(calendar),
            shown,
        })
    }

    async fn plan_new(
        &self,
        person: PersonId,
        input: &EventInput,
        zone: &TimeZone,
    ) -> Result<Planned, CoreError> {
        if input.remove {
            return Err(no("say which to remove by its id"));
        }
        if input
            .title
            .as_deref()
            .is_none_or(|one| one.trim().is_empty())
        {
            return Err(no("a new event needs a title"));
        }
        let mut writable = self.store.calendars(Some(person)).await?;
        writable.retain(|source| {
            source.kind == CalendarKind::Caldav
                && input
                    .calendar
                    .as_deref()
                    .is_none_or(|name| source.name.eq_ignore_ascii_case(name.trim()))
        });
        let source = match writable.len() {
            0 => {
                return Err(no(
                    "there is no calendar by that name that can be written to",
                ));
            }
            1 => writable.remove(0),
            _ => {
                let names: Vec<_> = writable.iter().map(|one| one.name.as_str()).collect();
                return Err(no(&format!("say which calendar: {}", names.join(", "))));
            }
        };
        let Linked::Server(server) = self.linked(&source).await? else {
            return Err(no("that calendar is only read"));
        };
        let identifier = uuid::Uuid::new_v4().simple().to_string();
        let object = server.collection.resolve(&format!("{identifier}.ics"));
        let object = object.ok_or_else(|| no("it cannot be written there"))?;
        let mut event = Component::new("VEVENT");
        event.set(Property::new("UID", identifier));
        apply(&mut event, input, zone)?;
        event.remove("SEQUENCE");
        let shown = shown("Add to", &source.name, &event, zone);
        let mut calendar = Component::new("VCALENDAR");
        calendar.set(Property::new("VERSION", "2.0"));
        calendar.set(Property::new("PRODID", "-//anarchy-bot//EN"));
        calendar.inner.push(event);
        Ok(Planned {
            source,
            href: object.path().to_owned(),
            etag: None,
            before: None,
            calendar: Some(calendar),
            shown,
        })
    }

    /// Writes what was planned, on the server first and then in the copy, and returns the mark
    /// of what is there afterwards. `conversation` is where an agent wrote it, absent when the
    /// person did. With `tell`, the automations hear of it.
    pub(super) async fn write_event(
        self: &Arc<Self>,
        planned: Planned,
        conversation: Option<ConversationId>,
        tell: bool,
    ) -> Result<Option<String>, CoreError> {
        let Planned {
            source,
            href,
            etag,
            calendar,
            ..
        } = planned;
        let turn = self.calendars.turn(&source.id);
        let _turn = turn.lock().await;
        let source = self.calendar(source.person_id, &source.id).await?;
        let linked = self.linked(&source).await?;
        let (zone, _) = self.zone_of(Some(source.person_id.clone())).await?;
        let mut sync = CalendarSync {
            mark: source.mark.clone(),
            through: source.through,
            conversation,
            ..CalendarSync::default()
        };
        let mut left = None;
        match calendar {
            Some(calendar) => {
                let new = etag.is_none();
                let written = linked.write(&href, etag.as_deref(), &calendar).await;
                let etag = written.map_err(refused)?;
                left = Some(etag.clone());
                let (first_at, last_at) =
                    event::span(&calendar).ok_or_else(|| no("it has no time"))?;
                let object = CalendarObject {
                    href,
                    etag,
                    text: calendar.written(),
                    first_at,
                    last_at,
                };
                let change = if new { "new" } else { "changed" };
                let told = tell
                    .then(|| news(&source, &object, change, &zone))
                    .flatten();
                sync.put.push((object, told));
            }
            None => {
                let etag = etag.unwrap_or_default();
                linked.remove(&href, &etag).await.map_err(refused)?;
                sync.remove.push(href);
            }
        }
        self.store.save_calendar_sync(&source, sync, now()).await?;
        self.calendar_changed().await;
        Ok(left)
    }

    /// Writes back what was there before an agent wrote, unless it was changed since.
    pub(crate) async fn take_back_event(
        self: &Arc<Self>,
        person: PersonId,
        source_id: CalendarId,
        href: String,
        before: Option<String>,
        after: Option<String>,
        tell: bool,
    ) -> Result<(), CoreError> {
        let source = self.calendar(person, &source_id).await?;
        let calendar = match before {
            Some(text) => Some(ical::parse(&text).ok_or_else(|| no("it cannot be read"))?),
            None => None,
        };
        let planned = Planned {
            source,
            href,
            etag: after,
            before: None,
            calendar,
            shown: String::new(),
        };
        self.write_event(planned, None, tell).await.map(drop)
    }
}

impl Core {
    /// Makes, changes or removes an event as the person asked on the screen, which needs no
    /// other yes.
    ///
    /// # Errors
    ///
    /// Fails when the calendar is only read, the event or its times cannot be written, or the
    /// server does not take it.
    pub async fn put_event(&self, person: PersonId, event: EventInput) -> Result<(), CoreError> {
        let planned = self.inner.plan_event(person, &event).await?;
        self.inner.write_event(planned, None, true).await.map(drop)
    }
}

/// Removes or changes one time of a repeating event, and returns it as it is shown.
fn change_one(
    calendar: &mut Component,
    slot: Moment,
    input: &EventInput,
    zone: &TimeZone,
) -> Result<Component, CoreError> {
    let gone = || CoreError::from(StoreError::NotFound("event"));
    let far = slot.instant(zone).saturating_add(400 * 24 * HOUR);
    let exists = event::occurrences(calendar, zone, i64::MIN, far)
        .iter()
        .any(|one| one.slot == Some(slot));
    if !exists {
        return Err(gone());
    }
    let master = event::master(calendar).cloned().ok_or_else(gone)?;
    let is_slot = |one: &Component| {
        moment(one, "RECURRENCE-ID", zone).is_some_and(|(found, ..)| found == slot)
    };
    let changed = calendar.inner.iter().position(is_slot);
    let mut one = match changed {
        Some(at) => calendar.inner.remove(at),
        None => {
            let mut one = master.clone();
            let lasts = times_of(&master, zone);
            for name in ["RRULE", "EXDATE", "RDATE", "DTSTART", "DTEND", "DURATION"] {
                one.remove(name);
            }
            let like = master.property("DTSTART");
            one.set(moment_like("RECURRENCE-ID", like, slot));
            one.set(moment_like("DTSTART", like, slot));
            let end = match (lasts, slot) {
                (Some((Moment::Day(from), Moment::Day(to))), Moment::Day(day)) => {
                    let lasts = to.since(from).map_err(|_| gone())?;
                    Moment::Day(day.checked_add(lasts).map_err(|_| gone())?)
                }
                (Some((Moment::At(from), Moment::At(to))), Moment::At(at)) => {
                    Moment::At(at + (to - from))
                }
                _ => return Err(gone()),
            };
            one.set(moment_like("DTEND", like, end));
            one
        }
    };
    if input.remove {
        let like = master.property("DTSTART");
        let excluded = moment_like("EXDATE", like, slot);
        let kept = calendar
            .inner
            .iter_mut()
            .find(|one| one.name == "VEVENT" && one.property("RECURRENCE-ID").is_none());
        kept.ok_or_else(gone)?.properties.push(excluded);
    } else {
        apply(&mut one, input, zone)?;
        calendar.inner.push(one.clone());
    }
    Ok(one)
}
