//! The events with guests, found by the name their answers carry, and who may be told whether a
//! person is free.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{CalendarId, PersonId, Store, StoreError};

impl Store {
    /// Keeps where the event of this name is, in the place of what was kept of it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_invite(
        &self,
        person: PersonId,
        uid: String,
        source: CalendarId,
        href: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO calendar_invites (person_id, uid, source_id, href)
                SELECT ?1, ?2, ?3, ?4
                WHERE EXISTS (SELECT 1 FROM calendar_sources WHERE id = ?3 AND person_id = ?1)";
            connection.execute(sql, params![person, uid, source, href])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Where the event a person invited to is, by its name. Absent when they invited to none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn invite(
        &self,
        person: PersonId,
        uid: String,
    ) -> Result<Option<(CalendarId, String)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT source_id, href FROM calendar_invites
                WHERE person_id = ?1 AND uid = ?2";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![person, uid], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?)
        })
        .await
    }

    /// Whether a person ever invited anyone: without it no answer is looked for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn invites_any(&self, person: PersonId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM calendar_invites WHERE person_id = ?1)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([person], |row| row.get(0))?)
        })
        .await
    }

    /// Who a person lets be told whether they are free.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn free_busy_viewers(&self, owner: PersonId) -> Result<Vec<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT viewer_id FROM free_busy WHERE owner_id = ?1 ORDER BY 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([owner], |row| row.get(0))?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Who lets this person be told whether they are free.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn free_busy_owners(&self, viewer: PersonId) -> Result<Vec<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT f.owner_id FROM free_busy f
                JOIN people p ON p.id = f.owner_id AND p.removed_at IS NULL
                WHERE f.viewer_id = ?1 ORDER BY 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([viewer], |row| row.get(0))?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Lets one person of the house be told whether `owner` is free, or stops.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person.
    pub async fn set_free_busy(
        &self,
        owner: PersonId,
        viewer: PersonId,
        on: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if !on {
                let sql = "DELETE FROM free_busy WHERE owner_id = ?1 AND viewer_id = ?2";
                connection.execute(sql, params![owner, viewer])?;
                return Ok(());
            }
            let sql = "INSERT OR IGNORE INTO free_busy (owner_id, viewer_id)
                SELECT ?1, ?2 WHERE ?1 <> ?2
                    AND EXISTS (SELECT 1 FROM people WHERE id = ?2 AND removed_at IS NULL)";
            connection.execute(sql, params![owner, viewer])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
