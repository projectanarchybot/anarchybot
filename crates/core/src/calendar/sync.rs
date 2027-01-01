//! Keeping the copy of each calendar current, on the one clock, and telling the automations of the
//! events that are new, changed or about to start.

use std::{
    collections::BTreeMap,
    sync::{Arc, PoisonError},
    time::Duration,
};

use anarchy_line::entry::Provider;
use anarchy_store::{
    BEFORE, CalendarId, CalendarKind, CalendarObject, CalendarSource, CalendarSync, PersonId,
    SourceError, StoreError, Tally,
};
use anarchy_tools::{Address, FetchError};
use jiff::tz::TimeZone;
use serde_json::{Map, Value};

use super::{
    CalendarEvent, address_id, events_of,
    ical::Component,
    password_id,
    source::{Delta, Feed, Known, Object, Server, Source, Window},
};
use crate::{CoreError, Event, Inner, items::schedule, log, now, triggers::told as fields};

/// How long a calendar is left before it is looked at again.
const EVERY: Duration = Duration::from_secs(10 * 60);
const DAY: i64 = 24 * 60 * 60 * 1000;
const MINUTE: i64 = 60_000;
/// Kept: a month back and a year ahead.
const BACK: i64 = 31 * DAY;
const AHEAD: i64 = 366 * DAY;
/// Minutes before the start at which an automation that does not say is told.
const SOON: i64 = 15;

/// A calendar ready to be asked.
pub(super) enum Linked {
    Feed(Feed),
    Server(Server),
}

impl Linked {
    async fn changes(&self, known: &Known, window: Window) -> Result<Delta, FetchError> {
        match self {
            Self::Feed(feed) => feed.changes(known, window).await,
            Self::Server(server) => server.changes(known, window).await,
        }
    }

    pub(super) async fn write(
        &self,
        href: &str,
        etag: Option<&str>,
        calendar: &Component,
    ) -> Result<String, FetchError> {
        match self {
            Self::Feed(feed) => feed.write(href, etag, calendar).await,
            Self::Server(server) => server.write(href, etag, calendar).await,
        }
    }

    pub(super) async fn remove(&self, href: &str, etag: &str) -> Result<(), FetchError> {
        match self {
            Self::Feed(feed) => feed.remove(href, etag).await,
            Self::Server(server) => server.remove(href, etag).await,
        }
    }
}

/// Days counted from the start of the one of `at`, so that the window moves once a day.
fn window(at: i64) -> Window {
    let today = at - at.rem_euclid(DAY);
    (today - BACK, today + AHEAD)
}

/// How long before it starts an automation is told of an event.
fn warned(with: &BTreeMap<String, String>) -> i64 {
    let before = with.get(BEFORE);
    let before = before
        .and_then(|before| before.parse().ok())
        .unwrap_or(SOON);
    before.saturating_mul(MINUTE).clamp(0, AHEAD)
}

/// What an automation is told of an object that changed, read in the zone of its person.
pub(super) fn news(
    source: &CalendarSource,
    object: &CalendarObject,
    change: &str,
    zone: &TimeZone,
) -> Option<Map<String, Value>> {
    let kept = anarchy_store::KeptObject {
        seq: 0,
        source_id: source.id.clone(),
        calendar: source.name.clone(),
        kind: source.kind,
        href: object.href.clone(),
        etag: object.etag.clone(),
        text: object.text.clone(),
    };
    // The next time it happens, or else the last.
    let events = events_of(&kept, zone, now() - BACK, now() + AHEAD);
    let event = events
        .iter()
        .filter(|event| event.start_at >= now())
        .min_by_key(|event| event.start_at)
        .or_else(|| events.iter().max_by_key(|event| event.start_at))?;
    let mut data = told(event, zone);
    data.insert("change".to_owned(), change.into());
    Some(data)
}

/// The fields of an event that an automation is told.
fn told(event: &CalendarEvent, zone: &TimeZone) -> Map<String, Value> {
    let start = event.day.clone().or_else(|| {
        let local = schedule::local(zone, event.start_at)?;
        Some(local.strftime("%Y-%m-%dT%H:%M").to_string())
    });
    fields([
        ("title", event.title.clone()),
        ("start", start.unwrap_or_default()),
        ("place", event.place.clone()),
        ("calendar", event.calendar.clone()),
    ])
}

impl Inner {
    /// The calendar with what was sealed opened.
    pub(super) async fn linked(&self, source: &CalendarSource) -> Result<Linked, CoreError> {
        let vault = self.accounts.vault()?;
        let address = vault.unseal(&address_id(&source.id), &source.address)?;
        let address = Address::parse(address.expose()).map_err(|_| CoreError::Crypto)?;
        let fetcher = self.calendars.fetcher.clone();
        Ok(match source.kind {
            CalendarKind::Ics => Linked::Feed(Feed { fetcher, address }),
            CalendarKind::Caldav => {
                let password = match source.google {
                    true => {
                        self.app_token(&source.person_id, Provider::Google, &source.user)
                            .await?
                    }
                    false => {
                        let password = source.password.as_ref().ok_or(CoreError::Crypto)?;
                        vault.unseal(&password_id(&source.id), password)?
                    }
                };
                Linked::Server(Server {
                    fetcher,
                    collection: address,
                    user: source.user.clone(),
                    password,
                    bearer: source.google,
                })
            }
        })
    }

    /// The calendar of a person as it is now.
    pub(super) async fn calendar(
        &self,
        person: PersonId,
        id: &CalendarId,
    ) -> Result<CalendarSource, CoreError> {
        let sources = self.store.calendars(Some(person)).await?;
        let found = sources.into_iter().find(|source| source.id == *id);
        Ok(found.ok_or(StoreError::NotFound("calendar"))?)
    }

    /// Brings the copy of a calendar up to date. The outer error is of this server, the inner one
    /// of the other side, which is also kept with the calendar.
    pub(crate) async fn sync_calendar(
        self: &Arc<Self>,
        person: PersonId,
        id: CalendarId,
    ) -> Result<Result<(), FetchError>, CoreError> {
        let turn = self.calendars.turn(&id);
        let _turn = turn.lock().await;
        let source = self.calendar(person.clone(), &id).await?;
        let at = now();
        self.looked_at(id.clone(), at);
        let window = window(at);
        let known = Known {
            etags: self.store.calendar_etags(id).await?,
            mark: source.mark.clone(),
            moved: source.through != Some(window.1),
        };
        // One moved from another machine has nothing sealed that opens here.
        let changes = match self.linked(&source).await {
            Ok(linked) => linked.changes(&known, window).await,
            Err(_) => Err(FetchError::Refused),
        };
        let delta = match changes {
            Ok(delta) => delta,
            Err(error) => {
                let kept = match error {
                    FetchError::Refused | FetchError::Forbidden => SourceError::Refused,
                    FetchError::Unreadable => SourceError::Unreadable,
                    FetchError::Unreachable | FetchError::Changed => SourceError::Offline,
                };
                if self.store.fail_calendar(&source, kept, now()).await? {
                    self.tell(Event::Calendar);
                }
                return Ok(Err(error));
            }
        };
        let (zone, _) = self.zone_of(Some(person)).await?;
        let mut sync = CalendarSync {
            remove: delta.gone,
            mark: delta.mark,
            through: Some(window.1),
            ..CalendarSync::default()
        };
        for Object {
            href,
            etag,
            calendar,
        } in delta.changed
        {
            let Some((first_at, last_at)) = super::event::span(&calendar) else {
                continue;
            };
            // Nothing is news at the first look, nor what only came into the window, nor what was
            // written from here and is now confirmed.
            let change = match (source.through, known.etags.get(&href)) {
                (None, _) => None,
                (_, Some(before)) => (!before.is_empty()).then_some("changed"),
                (Some(through), None) => (first_at < through).then_some("new"),
            };
            let object = CalendarObject {
                href,
                etag,
                text: calendar.written(),
                first_at,
                last_at,
            };
            let told = change.and_then(|change| news(&source, &object, change, &zone));
            sync.put.push((object, told));
        }
        if self.store.save_calendar_sync(&source, sync, at).await? {
            self.calendar_changed().await;
        }
        Ok(Ok(()))
    }

    /// Tells the pages, and lets the automations see what there is to fire.
    pub(super) async fn calendar_changed(&self) {
        if let Err(error) = self.note_events_soon(now()).await {
            log("could not note the events about to start", &error);
        }
        self.rescheduled.notify_one();
        self.tell(Event::Calendar);
    }

    fn looked_at(&self, id: CalendarId, at: i64) {
        let checked = self.calendars.checked.lock();
        // Nothing done under this lock can panic.
        checked
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, at);
    }

    /// The calendars to look at by `at`, and when the next one is due.
    async fn calendars_due(&self) -> Result<Vec<(i64, CalendarSource)>, CoreError> {
        let sources = self.store.calendars(None).await?;
        let checked = self.calendars.checked.lock();
        // Nothing done under this lock can panic.
        let checked = checked.unwrap_or_else(PoisonError::into_inner);
        let every = i64::try_from(EVERY.as_millis()).unwrap_or(i64::MAX);
        Ok(sources
            .into_iter()
            .map(|source| {
                let due = checked.get(&source.id).map_or(0, |at| at + every);
                (due, source)
            })
            .collect())
    }

    pub(crate) async fn next_calendar_at(&self) -> Result<Option<i64>, CoreError> {
        let due = self.calendars_due().await?;
        Ok(due.into_iter().map(|(at, _)| at).min())
    }

    /// Starts a look at each calendar that is due, without holding the clock for any.
    pub(crate) async fn sync_due_calendars(self: &Arc<Self>, at: i64) -> Result<(), CoreError> {
        for (due, source) in self.calendars_due().await? {
            if due > at {
                continue;
            }
            self.looked_at(source.id.clone(), at);
            let inner = Arc::clone(self);
            self.spawn(async move {
                let looked = inner.sync_calendar(source.person_id, source.id).await;
                if let Err(error) = looked {
                    log("could not keep a calendar", &error);
                }
            });
        }
        Ok(())
    }

    /// Passes through a tally the events that would have been told of between two moments.
    pub(crate) async fn soon_past(
        &self,
        person: PersonId,
        with: &BTreeMap<String, String>,
        (from, to): (i64, i64),
        tally: &mut Tally,
    ) -> Result<(), CoreError> {
        let before = warned(with);
        let (zone, _) = self.zone_of(Some(person.clone())).await?;
        let events = self
            .events_between(person, &zone, from, to + before)
            .await?;
        for event in events.iter().filter(|event| event.day.is_none()) {
            let at = event.start_at - before;
            if (from..=to).contains(&at) {
                tally.add(at, &told(event, &zone));
            }
        }
        Ok(())
    }

    /// What each automation that waits for an event is to be told between two instants: the
    /// moment, the event and its zone.
    async fn events_awaited(
        &self,
        after: i64,
        until: i64,
    ) -> Result<Vec<(i64, anarchy_store::AutomationId, CalendarEvent, TimeZone)>, CoreError> {
        let mut awaited = Vec::new();
        for listening in self.store.awaiting_events().await? {
            let before = warned(&listening.with);
            let (zone, _) = self.zone_of(Some(listening.person_id.clone())).await?;
            let events = self
                .events_between(listening.person_id, &zone, after, until + before)
                .await?;
            let events = events.into_iter().filter(|event| {
                event.day.is_none() && event.start_at > after && event.start_at >= listening.since
            });
            awaited.extend(events.map(|event| {
                let at = event.start_at - before;
                (at, listening.id.clone(), event, zone.clone())
            }));
        }
        Ok(awaited)
    }

    /// Notes the events that are about to start, once each.
    pub(crate) async fn note_events_soon(&self, at: i64) -> Result<(), CoreError> {
        for (due, automation, event, zone) in self.events_awaited(at, at).await? {
            if due > at {
                continue;
            }
            let key = format!("{}:{}", event.id, event.start_at);
            let data = told(&event, &zone);
            self.store
                .note_for(automation, None, Some(key), data, at)
                .await?;
        }
        Ok(())
    }

    /// When the clock has to look at the events again for the automations that wait for them:
    /// the next moment after `through`, or a day after it.
    pub(crate) async fn next_event_soon(&self, through: i64) -> Result<Option<i64>, CoreError> {
        if self.store.awaiting_events().await?.is_empty() {
            return Ok(None);
        }
        let through = through.max(now() - DAY);
        let awaited = self.events_awaited(through, through + DAY).await?;
        let next = awaited.into_iter().map(|(at, ..)| at);
        Ok(Some(
            next.filter(|at| *at > through)
                .min()
                .unwrap_or(through + DAY),
        ))
    }
}
