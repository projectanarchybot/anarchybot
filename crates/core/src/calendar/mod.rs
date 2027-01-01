//! The calendars of each person: linking them, and reading what they hold together with the things
//! that have a date. A calendar is a person's own, and nobody else reaches it.

mod event;
mod feed;
mod free_busy;
mod ical;
mod invite;
mod repeat;
mod source;
mod sync;
pub(crate) mod tools;
mod write;
mod zones;

pub use free_busy::{Busy, FreeBusyChoices};
pub use invite::Guest;
pub use write::EventInput;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use anarchy_store::{
    CalendarId, CalendarKind, CalendarSource, Item, ItemFilter, KeptObject, PersonId, Sight,
    SourceError, StoreError,
};
use anarchy_tools::{Address, Dav, FetchError, Fetcher, Login, calendar_addresses};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as Turn;

use crate::{
    Core, CoreError, Event, Inner,
    items::{masked, schedule},
    named,
    vault::Secret,
};

/// Days of one page at most: a month with the days around it.
const MOST_DAYS: i32 = 62;
/// Things on a page at most.
const MOST_THINGS: u32 = 500;
/// How far what is kept may be from its instant in the zone of whoever reads.
const MARGIN: i64 = 2 * 24 * 60 * 60 * 1000;
const LONGEST_USER: usize = 200;
const LONGEST_PASSWORD: usize = 500;

/// What the calendars need while the server runs.
#[derive(Debug)]
pub(crate) struct Calendars {
    pub(crate) fetcher: Fetcher,
    /// When each was last looked at. After a start every one is looked at again.
    checked: Mutex<HashMap<CalendarId, i64>>,
    /// One look or write at a time for each.
    turns: Mutex<HashMap<CalendarId, Arc<Turn<()>>>>,
}

impl Calendars {
    pub(crate) fn new(fetcher: Fetcher) -> Self {
        Self {
            fetcher,
            checked: Mutex::default(),
            turns: Mutex::default(),
        }
    }

    fn turn(&self, id: &CalendarId) -> Arc<Turn<()>> {
        // Nothing done under this lock can panic.
        let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(turns.entry(id.clone()).or_default())
    }
}

/// A calendar as the person sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSummary {
    pub id: CalendarId,
    pub kind: CalendarKind,
    pub name: String,
    /// Of its address, only where it is.
    pub host: String,
    /// Whom it is signed in as, where it is an account.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<SourceError>,
}

/// A calendar to link.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewCalendar {
    pub kind: CalendarKind,
    /// May carry a secret of its own.
    pub address: Secret,
    pub name: Option<String>,
    /// Of an account of a calendar server.
    pub user: Option<String>,
    pub password: Option<Secret>,
}

/// One time of an event, as it is shown.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub id: String,
    pub calendar_id: CalendarId,
    pub calendar: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    pub start_at: i64,
    pub end_at: i64,
    /// The first and last day of one of whole days.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    pub repeats: bool,
    /// Whether it may be changed here.
    pub editable: bool,
    /// Who was invited from here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub guests: Vec<Guest>,
}

/// What a page of a day, a week or a month shows.
#[derive(Debug, Clone, Serialize)]
pub struct Agenda {
    pub items: Vec<Item>,
    pub events: Vec<CalendarEvent>,
}

/// The events of a kept object between two instants, read in the zone of who asks.
pub(crate) fn events_of(
    kept: &KeptObject,
    zone: &TimeZone,
    from: i64,
    to: i64,
) -> Vec<CalendarEvent> {
    let Some(calendar) = ical::parse(&kept.text) else {
        return Vec::new();
    };
    event::occurrences(&calendar, zone, from, to)
        .into_iter()
        .map(|one| {
            let day = match one.start {
                event::Moment::Day(day) => Some(day.to_string()),
                event::Moment::At(_) => None,
            };
            let id = match one.slot {
                Some(slot) => format!("{}-{}", kept.seq, slot.key()),
                None => kept.seq.to_string(),
            };
            CalendarEvent {
                id,
                calendar_id: kept.source_id.clone(),
                calendar: kept.calendar.clone(),
                title: one.event.text("SUMMARY"),
                place: one.event.text("LOCATION"),
                notes: one.event.text("DESCRIPTION"),
                start_at: one.start_at,
                end_at: one.end_at,
                day,
                until: one.last_day.map(|day| day.to_string()),
                repeats: one.slot.is_some(),
                editable: kept.kind == CalendarKind::Caldav,
                guests: invite::guests(one.event),
            }
        })
        .collect()
}

/// Whether an event leaves its person free: marked as free time, or declined by who signs in to
/// its calendar. A cancelled one has no times at all.
pub(crate) fn leaves_free(kept: &KeptObject, user: &str) -> bool {
    let Some(calendar) = ical::parse(&kept.text) else {
        return false;
    };
    let user = user.to_lowercase();
    // Of one that repeats, what is said of the whole of it: one time declined frees only itself,
    // and is not told apart here.
    let whole = calendar
        .events()
        .find(|event| event.value("RECURRENCE-ID").is_none())
        .or_else(|| calendar.events().next());
    whole.is_some_and(|event| {
        let free = event
            .value("TRANSP")
            .is_some_and(|transp| transp.eq_ignore_ascii_case("TRANSPARENT"));
        let declined = !user.is_empty()
            && event.properties.iter().any(|one| {
                one.name == "ATTENDEE"
                    && one.value.to_lowercase().ends_with(&format!(":{user}"))
                    && one
                        .parameter("PARTSTAT")
                        .is_some_and(|state| state.eq_ignore_ascii_case("DECLINED"))
            });
        free || declined
    })
}

/// The instant a day begins in the zone.
fn start_of(zone: &TimeZone, day: Date) -> Option<i64> {
    schedule::instant(zone, day.to_datetime(jiff::civil::Time::midnight()))
}

/// The first and the last day asked for, and the instants they cover.
fn days(zone: &TimeZone, from: &str, to: &str) -> Result<(i64, i64), CoreError> {
    let wrong = CoreError::Invalid("these days cannot be shown");
    let range = schedule::date(from).zip(schedule::date(to));
    let range = range.filter(|(from, to)| {
        let days = to.since(*from).map(|span| span.get_days());
        days.is_ok_and(|days| (0..MOST_DAYS).contains(&days))
    });
    range
        .and_then(|(from, to)| {
            let after = to.checked_add(1.day()).ok()?;
            start_of(zone, from).zip(start_of(zone, after))
        })
        .ok_or(wrong)
}

fn refused(error: FetchError) -> CoreError {
    match error {
        FetchError::Forbidden => CoreError::Invalid("this address cannot be used"),
        FetchError::Refused => CoreError::Invalid("the server did not accept the sign-in"),
        FetchError::Unreadable => CoreError::Invalid("what is there is not a calendar"),
        FetchError::Unreachable => CoreError::Offline,
        FetchError::Changed => CoreError::Store(StoreError::Changed),
    }
}

fn address_id(id: &CalendarId) -> String {
    format!("calendar:{id}:address")
}

fn password_id(id: &CalendarId) -> String {
    format!("calendar:{id}:password")
}

impl Inner {
    /// The events of a person between two instants, the earliest first.
    pub(crate) async fn events_between(
        &self,
        person: PersonId,
        zone: &TimeZone,
        from: i64,
        to: i64,
    ) -> Result<Vec<CalendarEvent>, CoreError> {
        let kept = self
            .store
            .calendar_objects(person, from - MARGIN, to + MARGIN)
            .await?;
        let mut events: Vec<_> = kept
            .iter()
            .flat_map(|kept| events_of(kept, zone, from, to))
            .collect();
        events.sort_by(|one, other| (one.start_at, &one.id).cmp(&(other.start_at, &other.id)));
        Ok(events)
    }

    /// Keeps a calendar and reads it for the first time, or keeps nothing.
    async fn link_calendar(
        self: &Arc<Self>,
        person: PersonId,
        kind: CalendarKind,
        name: &str,
        address: &Address,
        credentials: Credentials<'_>,
    ) -> Result<(), CoreError> {
        let (user, password, google) = match credentials {
            Credentials::None => (String::new(), None, false),
            Credentials::Password { user, password } => (user, Some(password), false),
            Credentials::Google(email) => (email, None, true),
        };
        let vault = self.accounts.vault()?;
        let id = CalendarId::random();
        let text = Secret::new(address.text());
        let password = password
            .map(|password| vault.seal(&password_id(&id), password))
            .transpose()?;
        let source = CalendarSource {
            id: id.clone(),
            person_id: person.clone(),
            kind,
            name: named(name)?,
            host: address.host().to_owned(),
            address: vault.seal(&address_id(&id), &text)?,
            user,
            password,
            google,
            mark: None,
            through: None,
            error: None,
        };
        self.store.add_calendar(source).await?;
        if let Err(error) = self.sync_calendar(person.clone(), id.clone()).await? {
            self.store.remove_calendar(person, id).await?;
            return Err(refused(error));
        }
        Ok(())
    }
}

impl Inner {
    /// Links the calendars of an account whose server nobody typed, looked for by its address.
    async fn find_calendar(
        self: &Arc<Self>,
        person: PersonId,
        new: NewCalendar,
    ) -> Result<(), CoreError> {
        let user = new.user.as_deref().map(str::trim).unwrap_or_default();
        let domain = user.rsplit_once('@').map_or("", |(_, domain)| domain);
        let fetcher = &self.calendars.fetcher;
        let found = match self.said_of_servers("calendar").await {
            Some(address) => vec![address],
            None => calendar_addresses(domain).await,
        };
        let addresses: Vec<_> = found
            .iter()
            .filter_map(|address| Address::parse(address).ok())
            .filter(|address| fetcher.allows(address))
            .collect();
        self.account_calendars(person, new, addresses).await
    }

    /// Links the calendars of the account at the first of `addresses` that has it.
    async fn account_calendars(
        self: &Arc<Self>,
        person: PersonId,
        new: NewCalendar,
        addresses: Vec<Address>,
    ) -> Result<(), CoreError> {
        let name = new.name.filter(|name| !name.trim().is_empty());
        let user = new.user.unwrap_or_default().trim().to_owned();
        let password = new.password.unwrap_or_else(|| Secret::new(String::new()));
        if !(1..=LONGEST_USER).contains(&user.len())
            || !(1..=LONGEST_PASSWORD).contains(&password.expose().len())
        {
            return Err(CoreError::Invalid("a name and a password are needed"));
        }
        let only = addresses.len() == 1;
        let mut failed = None;
        for address in addresses {
            let dav = Dav {
                fetcher: &self.calendars.fetcher,
                login: Login {
                    user: &user,
                    password: password.expose(),
                    home: &address,
                    bearer: false,
                },
            };
            let collections = match dav.discover(&address).await {
                Ok(collections) => collections,
                Err(error) => {
                    // A password that was not taken says more than a place with no calendar.
                    if only || matches!(error, FetchError::Refused) {
                        failed = Some(error);
                    }
                    continue;
                }
            };
            for found in collections {
                let name = match (&name, found.name.as_str()) {
                    (Some(name), "") => name,
                    (_, "") => address.host(),
                    (_, own) => own,
                };
                // Cut, as the server says what it likes.
                let name: String = name.chars().take(crate::LONGEST_NAME).collect();
                self.link_calendar(
                    person.clone(),
                    new.kind,
                    &name,
                    &found.address,
                    Credentials::Password {
                        user: user.clone(),
                        password: &password,
                    },
                )
                .await?;
            }
            self.tell(Event::Calendar);
            return Ok(());
        }
        Err(failed.map_or_else(|| StoreError::NotFound("calendar server").into(), refused))
    }
}

/// How a calendar is signed in to.
enum Credentials<'a> {
    /// An address that asks for nothing more.
    None,
    Password {
        user: String,
        password: &'a Secret,
    },
    /// The Google account of the person, by its address.
    Google(String),
}

impl Inner {
    /// The calendar of the Google account a person signed in to, when they have none yet.
    pub(crate) async fn add_google_calendar(
        self: &Arc<Self>,
        person: &PersonId,
        email: &str,
    ) -> Result<(), CoreError> {
        let calendars = self.store.calendars(Some(person.clone())).await?;
        if calendars.iter().any(|one| one.google) {
            return Ok(());
        }
        let address = format!("{}/{email}/events/", self.google.places.caldav);
        let address =
            Address::parse(&address).map_err(|_| CoreError::Invalid("no calendar there"))?;
        let person = person.clone();
        let kind = CalendarKind::Caldav;
        let credentials = Credentials::Google(email.to_owned());
        self.link_calendar(person, kind, "Google Agenda", &address, credentials)
            .await?;
        self.tell(Event::Calendar);
        Ok(())
    }
}

impl Core {
    /// Who has a calendar linked.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calendar_people(&self) -> Result<Vec<PersonId>, CoreError> {
        Ok(self.inner.store.calendar_people().await?)
    }

    /// The calendars of a person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calendars(&self, person: PersonId) -> Result<Vec<CalendarSummary>, CoreError> {
        let sources = self.inner.store.calendars(Some(person)).await?;
        Ok(sources
            .into_iter()
            .map(|source| CalendarSummary {
                id: source.id,
                kind: source.kind,
                name: source.name,
                host: source.host,
                account: Some(source.user).filter(|user| !user.is_empty()),
                error: source.error,
            })
            .collect())
    }

    /// Links a calendar of a person, or every calendar of an account, and reads them.
    ///
    /// # Errors
    ///
    /// Fails when the address may not be used, does not answer, refuses the sign-in or holds no
    /// calendar, or there is no vault to keep it.
    pub async fn add_calendar(&self, person: PersonId, new: NewCalendar) -> Result<(), CoreError> {
        let inner = &self.inner;
        let typed = new.address.expose().trim();
        // The scheme phones subscribe with is the encrypted web under another name.
        let typed = match typed.strip_prefix("webcal://") {
            Some(rest) => format!("https://{rest}"),
            None => typed.to_owned(),
        };
        if new.kind == CalendarKind::Caldav && typed.is_empty() {
            return inner.find_calendar(person, new).await;
        }
        let address = Address::parse(&typed)
            .ok()
            .filter(|address| address.may_carry_a_key() && inner.calendars.fetcher.allows(address))
            .ok_or(CoreError::Invalid("this address cannot be used"))?;
        if new.kind == CalendarKind::Ics {
            let name = new.name.filter(|name| !name.trim().is_empty());
            let name = name.as_deref().unwrap_or(address.host());
            inner
                .link_calendar(person, new.kind, name, &address, Credentials::None)
                .await?;
            // The pages learn that there is a calendar, even one that holds nothing yet.
            inner.tell(Event::Calendar);
            return Ok(());
        }
        inner.account_calendars(person, new, vec![address]).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such calendar.
    pub async fn remove_calendar(&self, person: PersonId, id: CalendarId) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.remove_calendar(person.clone(), id).await?;
        self.inner.app_logins_left(&person).await?;
        self.inner.tell(Event::Calendar);
        Ok(())
    }

    /// Looks at every calendar of a person now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written. A calendar that does not answer is
    /// told of with it, not here.
    pub async fn refresh_calendars(&self, person: PersonId) -> Result<(), CoreError> {
        let sources = self.inner.store.calendars(Some(person.clone())).await?;
        for source in sources {
            let _ = self.inner.sync_calendar(person.clone(), source.id).await?;
        }
        Ok(())
    }

    /// The things with a date and the events of the days from `from` to `to`, both included, as
    /// `YYYY-MM-DD`. Whoever only reads sees no calendar.
    ///
    /// # Errors
    ///
    /// Fails when the days cannot be shown or the database cannot be read.
    pub async fn agenda(&self, sight: Sight, from: &str, to: &str) -> Result<Agenda, CoreError> {
        let (zone, _) = self.inner.zone_of(sight.clone()).await?;
        let (start, end) = days(&zone, from, to)?;
        let filter = ItemFilter {
            from: Some(from.to_owned()),
            to: Some(to.to_owned()),
            limit: MOST_THINGS,
            ..ItemFilter::default()
        };
        let items = self.inner.store.items(sight.clone(), filter).await?;
        let items = items.into_iter().map(masked).collect();
        let events = match sight {
            Some(person) => self.inner.events_between(person, &zone, start, end).await?,
            None => Vec::new(),
        };
        Ok(Agenda { items, events })
    }
}
