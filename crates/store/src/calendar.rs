//! The calendars of each person, the copy kept of what they hold, and the addresses that serve
//! what is kept here.
//!
//! Every read takes whose it is, and nothing of another person is found or named: a calendar of
//! theirs is one that does not exist.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::{Map, Value};

use crate::{
    CalendarId, CalendarKind, ConversationId, EVENT_CHANGED, Happening, PersonId, Sealed,
    SourceError, Store, StoreError, automations,
};

/// A calendar a person linked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarSource {
    pub id: CalendarId,
    pub person_id: PersonId,
    pub kind: CalendarKind,
    pub name: String,
    pub host: String,
    pub address: Sealed,
    /// Empty when nobody signs in.
    pub user: String,
    pub password: Option<Sealed>,
    /// It signs in with the person's Google login.
    pub google: bool,
    pub mark: Option<String>,
    pub through: Option<i64>,
    pub error: Option<SourceError>,
}

/// One event of a calendar with its exceptions, as iCalendar text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarObject {
    pub href: String,
    pub etag: String,
    pub text: String,
    pub first_at: i64,
    /// Absent when it repeats without end.
    pub last_at: Option<i64>,
}

/// A kept object with the calendar it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptObject {
    pub seq: i64,
    pub source_id: CalendarId,
    pub calendar: String,
    pub kind: CalendarKind,
    pub href: String,
    pub etag: String,
    pub text: String,
}

/// What a look at a calendar found different.
#[derive(Debug, Clone, Default)]
pub struct CalendarSync {
    /// With what an automation is told of each, when it is news.
    pub put: Vec<(CalendarObject, Option<Map<String, Value>>)>,
    pub remove: Vec<String>,
    pub mark: Option<String>,
    pub through: Option<i64>,
    /// Where what changed it was said, so that it never wakes what led to it.
    pub conversation: Option<ConversationId>,
}

const SOURCE: &str = "SELECT id, person_id, kind, name, host, address_nonce, address, user,
    password_nonce, password, mark, through, error, google FROM calendar_sources";

/// The events kept of the calendars of one person. A macro, so that [`BETWEEN`] is built of it.
macro_rules! kept_events {
    () => {
        "SELECT o.source_id, s.name, s.kind, o.href, o.etag, o.text, o.seq
            FROM calendar_sources s JOIN calendar_objects o ON o.source_id = s.id
            WHERE s.person_id = ?1"
    };
}

const KEPT: &str = kept_events!();

/// The events of a person that may happen between two instants.
pub(crate) const BETWEEN: &str = concat!(
    kept_events!(),
    " AND o.first_at < ?3 AND (o.last_at IS NULL OR o.last_at >= ?2)"
);

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_calendar(&self, source: CalendarSource) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO calendar_sources (id, person_id, kind, name, host,
                    address_nonce, address, user, password_nonce, password, google)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)";
            let password = source.password.as_ref();
            connection.execute(
                sql,
                params![
                    source.id,
                    source.person_id,
                    source.kind,
                    source.name,
                    source.host,
                    source.address.nonce,
                    source.address.value,
                    source.user,
                    password.map(|sealed| &sealed.nonce),
                    password.map(|sealed| &sealed.value),
                    source.google,
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Who has a calendar.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calendar_people(&self) -> Result<Vec<PersonId>, StoreError> {
        self.people_of("SELECT DISTINCT person_id FROM calendar_sources ORDER BY 1")
            .await
    }

    /// The calendars of a person, or of everybody when none is named, which is for the clock.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calendars(
        &self,
        person: Option<PersonId>,
    ) -> Result<Vec<CalendarSource>, StoreError> {
        self.read(move |connection| {
            let sql = format!("{SOURCE} WHERE ?1 IS NULL OR person_id = ?1 ORDER BY name, id");
            Ok(connection
                .prepare_cached(&sql)?
                .query_map([person], source_of)?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Removes a calendar of a person, with the copy of it.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such calendar.
    pub async fn remove_calendar(
        &self,
        person: PersonId,
        id: CalendarId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM calendar_sources WHERE id = ?2 AND person_id = ?1";
            match connection.execute(sql, params![person, id])? {
                0 => Err(StoreError::NotFound("calendar")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// The etag of each object kept of a calendar.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calendar_etags(
        &self,
        id: CalendarId,
    ) -> Result<HashMap<String, String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT href, etag FROM calendar_objects WHERE source_id = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// What the calendars of a person hold that may happen between two instants.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calendar_objects(
        &self,
        person: PersonId,
        from: i64,
        to: i64,
    ) -> Result<Vec<KeptObject>, StoreError> {
        self.read(move |connection| {
            Ok(connection
                .prepare_cached(BETWEEN)?
                .query_map(params![person, from, to], kept_of)?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the person has no such object.
    pub async fn calendar_object(
        &self,
        person: PersonId,
        seq: i64,
    ) -> Result<KeptObject, StoreError> {
        self.read(move |connection| {
            let sql = format!("{KEPT} AND o.seq = ?2");
            connection
                .prepare_cached(&sql)?
                .query_row(params![person, seq], kept_of)
                .optional()?
                .ok_or(StoreError::NotFound("event"))
        })
        .await
    }

    /// The object of this name in a calendar of the person.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such object.
    pub async fn calendar_object_at(
        &self,
        person: PersonId,
        source: CalendarId,
        href: String,
    ) -> Result<KeptObject, StoreError> {
        self.read(move |connection| {
            let sql = format!("{KEPT} AND o.source_id = ?2 AND o.href = ?3");
            connection
                .prepare_cached(&sql)?
                .query_row(params![person, source, href], kept_of)
                .optional()?
                .ok_or(StoreError::NotFound("event"))
        })
        .await
    }

    /// Writes what changed in a calendar, noting what is news for the automations. A look that
    /// found nothing different writes nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn save_calendar_sync(
        &self,
        source: &CalendarSource,
        sync: CalendarSync,
        at: i64,
    ) -> Result<bool, StoreError> {
        let same = sync.put.is_empty()
            && sync.remove.is_empty()
            && sync.mark == source.mark
            && sync.through == source.through
            && source.error.is_none();
        if same {
            return Ok(false);
        }
        let (id, person) = (source.id.clone(), source.person_id.clone());
        let change = move |connection: &Connection| {
            let sql = "UPDATE calendar_sources SET mark = ?2, through = ?3, error = NULL
                WHERE id = ?1";
            // Removed meanwhile: nothing is kept of it.
            if connection.execute(sql, params![id, sync.mark, sync.through])? == 0 {
                return Ok(false);
            }
            let changed = !sync.put.is_empty() || !sync.remove.is_empty();
            for href in &sync.remove {
                let sql = "DELETE FROM calendar_objects WHERE source_id = ?1 AND href = ?2";
                connection.prepare_cached(sql)?.execute(params![id, href])?;
            }
            for (object, news) in sync.put {
                let sql = "INSERT INTO calendar_objects
                        (source_id, href, etag, text, first_at, last_at)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                    ON CONFLICT (source_id, href)
                    DO UPDATE SET etag = ?3, text = ?4, first_at = ?5, last_at = ?6";
                connection.prepare_cached(sql)?.execute(params![
                    id,
                    object.href,
                    object.etag,
                    object.text,
                    object.first_at,
                    object.last_at
                ])?;
                let Some(data) = news else {
                    continue;
                };
                let key = format!("{id}:{}:{}", object.href, object.etag);
                let happening = Happening {
                    event: EVENT_CHANGED,
                    owner: Some(person.as_str()),
                    conversation: sync.conversation.as_ref(),
                    key: Some(&key),
                };
                automations::note(connection, &happening, at, |_| Ok(Some(data)))?;
            }
            Ok(changed)
        };
        self.writer.write(change).await
    }

    /// Notes why a calendar could not be read. Writes only when that is news.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn fail_calendar(
        &self,
        source: &CalendarSource,
        error: SourceError,
        at: i64,
    ) -> Result<bool, StoreError> {
        if source.error == Some(error) {
            return Ok(false);
        }
        let id = source.id.clone();
        let change = move |connection: &Connection| {
            let sql = "UPDATE calendar_sources SET error = ?2, error_at = ?3 WHERE id = ?1";
            connection.execute(sql, params![id, error, at])?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Keeps the hash of the secret of the address of a person, in the place of the one before.
    /// Without one, the address ends.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_calendar_feed(
        &self,
        person: PersonId,
        hash: Option<Vec<u8>>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM calendar_feeds WHERE person_id = ?1", [&person])?;
            if let Some(hash) = hash {
                let sql = "INSERT INTO calendar_feeds (person_id, hash) VALUES (?1, ?2)";
                connection.execute(sql, params![person, hash])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whose address has a secret with this hash.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calendar_feed(&self, hash: Vec<u8>) -> Result<Option<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT person_id FROM calendar_feeds WHERE hash = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([hash], |row| row.get(0))
                .optional()?)
        })
        .await
    }
}

fn source_of(row: &Row<'_>) -> rusqlite::Result<CalendarSource> {
    let sealed = |nonce, value| Sealed {
        nonce,
        value,
        tail: String::new(),
    };
    let password: (Option<Vec<u8>>, Option<Vec<u8>>) = (row.get(8)?, row.get(9)?);
    Ok(CalendarSource {
        id: row.get(0)?,
        person_id: row.get(1)?,
        kind: row.get(2)?,
        name: row.get(3)?,
        host: row.get(4)?,
        address: sealed(row.get(5)?, row.get(6)?),
        user: row.get(7)?,
        password: password
            .0
            .zip(password.1)
            .map(|(nonce, value)| sealed(nonce, value)),
        mark: row.get(10)?,
        through: row.get(11)?,
        error: row.get(12)?,
        google: row.get(13)?,
    })
}

pub(crate) fn kept_of(row: &Row<'_>) -> rusqlite::Result<KeptObject> {
    Ok(KeptObject {
        source_id: row.get(0)?,
        calendar: row.get(1)?,
        kind: row.get(2)?,
        href: row.get(3)?,
        etag: row.get(4)?,
        text: row.get(5)?,
        seq: row.get(6)?,
    })
}
