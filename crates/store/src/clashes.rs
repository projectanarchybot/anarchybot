//! What waits to be looked at for a clash in the agenda of each person, the pairs they were told
//! of, and the time they say the road takes.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{PersonId, Store, StoreError};

/// Something that entered or changed in the agenda of a person: `e` and the number of an event,
/// or `i` and the id of a thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClashLook {
    pub reference: String,
    pub person_id: PersonId,
}

impl Store {
    /// What may be looked at by `at`, at most `limit`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn clash_looks(&self, at: i64, limit: u32) -> Result<Vec<ClashLook>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT ref, person_id FROM clash_looks WHERE not_before <= ?1
                ORDER BY not_before, ref LIMIT ?2";
            Ok(connection
                .prepare_cached(sql)?
                .query_map(params![at, limit], |row| {
                    Ok(ClashLook {
                        reference: row.get(0)?,
                        person_id: row.get(1)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// When the next of them may be looked at.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_clash_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT min(not_before) FROM clash_looks";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// Ends one look: there is nothing more to tell of it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn drop_clash_look(&self, reference: String) -> Result<(), StoreError> {
        self.change_looks("DELETE FROM clash_looks WHERE ref = ?1", reference)
            .await
    }

    /// Forgets all that waits for a person, who is offered nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn drop_clash_looks_of(&self, person: PersonId) -> Result<(), StoreError> {
        self.change_looks("DELETE FROM clash_looks WHERE person_id = ?1", person)
            .await
    }

    /// Leaves all that waits for a person until `until`; zero is at once.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_off_clashes(&self, person: PersonId, until: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE clash_looks SET not_before = ?2 WHERE person_id = ?1";
            connection.execute(sql, params![person, until])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    async fn change_looks(
        &self,
        sql: &'static str,
        which: impl rusqlite::ToSql + Send + 'static,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute(sql, [which])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether the person was told of this pair.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_clash_told(&self, person: PersonId, pair: String) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM clashes_told
                WHERE person_id = ?1 AND pair = ?2)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![person, pair], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_clash_told(&self, person: PersonId, pair: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR IGNORE INTO clashes_told (person_id, pair) VALUES (?1, ?2)";
            connection.execute(sql, params![person, pair])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The minutes the road takes, as the person said.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn road_minutes(&self, person: PersonId) -> Result<Option<u32>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT road_minutes FROM people WHERE id = ?1";
            let kept: Option<Option<u32>> = connection
                .prepare_cached(sql)?
                .query_row([person], |row| row.get(0))
                .optional()?;
            Ok(kept.flatten())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_road_minutes(
        &self,
        person: PersonId,
        minutes: Option<u32>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET road_minutes = ?2 WHERE id = ?1";
            connection.execute(sql, params![person, minutes])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
