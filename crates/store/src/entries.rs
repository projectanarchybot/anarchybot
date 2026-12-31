//! Who entered, from where, and what was refused. No address of the network is kept, nothing is
//! asked of another service, and a row goes after [`KEPT_DAYS`].

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{BrowserId, EntryKind, PersonId, Store, StoreError};

/// For how long a row is kept.
const KEPT_DAYS: i64 = 90;
const KEPT_MS: i64 = KEPT_DAYS * 24 * 60 * 60 * 1000;
/// Wrong tries this close together are one row that counts them, so that guessing fills nothing.
const TOGETHER_MS: i64 = 60 * 60 * 1000;
/// Rows kept at most, the newest, whatever happens.
const MOST: u32 = 1000;
/// Rows the screen is given.
const SHOWN: u32 = 100;

/// One line of the record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: i64,
    pub at: i64,
    pub person_id: PersonId,
    /// Who did it, when it was done to another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<PersonId>,
    pub kind: EntryKind,
    /// The browser and system, empty when there is none to say.
    pub device: String,
    /// `here`, `home`, `away` or empty.
    pub place: String,
    /// How many times, for what is counted together.
    pub times: u32,
    /// Whether the browser that entered is still in, and who reads may send it away.
    pub open: bool,
}

/// One to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    pub person_id: PersonId,
    pub by: Option<PersonId>,
    pub kind: EntryKind,
    pub device: String,
    pub place: &'static str,
    pub browser_id: Option<BrowserId>,
}

impl NewEntry {
    /// One of `kind` about `person`, that says no more.
    #[must_use]
    pub fn of(person: PersonId, kind: EntryKind) -> Self {
        Self {
            person_id: person,
            by: None,
            kind,
            device: String::new(),
            place: "",
            browser_id: None,
        }
    }
}

impl Store {
    /// Keeps a line, and forgets what is past its time.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_entry(&self, entry: NewEntry, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            forget(connection, at)?;
            let counted = matches!(entry.kind, EntryKind::WrongCode | EntryKind::Refused);
            if counted {
                let sql = "UPDATE entries SET times = times + 1, at = ?1
                    WHERE seq = (SELECT max(seq) FROM entries)
                        AND kind = ?2 AND person_id = ?3 AND place = ?4 AND at > ?1 - ?5";
                let values = params![at, entry.kind, entry.person_id, entry.place, TOGETHER_MS];
                if connection.prepare_cached(sql)?.execute(values)? > 0 {
                    return Ok(());
                }
            }
            let sql = "INSERT INTO entries
                    (at, person_id, done_by, kind, device, place, browser_id)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
            connection.prepare_cached(sql)?.execute(params![
                at,
                entry.person_id,
                entry.by,
                entry.kind,
                entry.device,
                entry.place,
                entry.browser_id
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Forgets the lines past their time, for a house where nothing new is kept.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_entries(&self, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| Ok(forget(connection, at).map(drop)?);
        self.writer.write(change).await
    }

    /// The newest lines: everybody's for who `manages` the house, and one's own for anybody.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn entries(
        &self,
        person: PersonId,
        manages: bool,
        at: i64,
    ) -> Result<Vec<Entry>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT e.seq, e.at, e.person_id, e.done_by, e.kind, e.device, e.place,
                    e.times, b.id IS NOT NULL AND (e.person_id = ?2 OR ?2 = ?5)
                FROM entries e LEFT JOIN browsers b ON b.id = e.browser_id
                WHERE (?1 OR e.person_id = ?2) AND e.at > ?3
                ORDER BY e.at DESC, e.seq DESC LIMIT ?4";
            let mut query = connection.prepare_cached(sql)?;
            let values = params![manages, person, at - KEPT_MS, SHOWN, PersonId::owner()];
            let lines = query.query_map(values, read)?;
            Ok(lines.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The browser a line let in and whose it is, when the line is one `person` may send away: one
    /// of their own, or any for the owner of the server. Who only manages the house reads the
    /// others and ends none of them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn entry_browser(
        &self,
        id: i64,
        person: PersonId,
    ) -> Result<Option<(PersonId, BrowserId)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT b.person_id, b.id FROM entries e
                JOIN browsers b ON b.id = e.browser_id
                WHERE e.seq = ?1 AND (e.person_id = ?2 OR ?2 = ?3)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![id, person, PersonId::owner()], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?)
        })
        .await
    }
}

/// Forgets the lines past their time.
fn forget(connection: &Connection, at: i64) -> rusqlite::Result<()> {
    let sql = "DELETE FROM entries WHERE at <= ?1
        OR seq <= (SELECT max(seq) FROM entries) - ?2";
    connection
        .prepare_cached(sql)?
        .execute(params![at - KEPT_MS, MOST])?;
    Ok(())
}

fn read(row: &Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        at: row.get(1)?,
        person_id: row.get(2)?,
        by: row.get(3)?,
        kind: row.get(4)?,
        device: row.get(5)?,
        place: row.get(6)?,
        times: row.get(7)?,
        open: row.get(8)?,
    })
}
