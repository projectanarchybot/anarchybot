//! Whether anybody is still there to read what the routines write. Someone not seen for long is
//! asked once whether to keep them on; with no answer they pause, until the person says yes.
//! Reminders are things of the person, and never pause.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{ConversationId, PersonId, ProjectId, RoutineId, Store, StoreError};

/// Whoever has a routine on and was not asked, with when they will have been away for ?1.
/// A routine just made counts as the person being there.
const ABSENT: &str = "SELECT r.person_id AS person, min(r.project_id) AS project,
        max(p.seen_at, max(r.created_at)) + ?1 AS due
    FROM routines r JOIN people p ON p.id = r.person_id AND p.removed_at IS NULL
    WHERE r.enabled AND NOT EXISTS (SELECT 1 FROM away a WHERE a.person_id = r.person_id)
    GROUP BY r.person_id";

impl Store {
    /// The people to ask by `at`, each with a project of their routines.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn absent(
        &self,
        at: i64,
        away_for: i64,
    ) -> Result<Vec<(PersonId, ProjectId)>, StoreError> {
        self.read(move |connection| {
            let sql = format!("SELECT person, project FROM ({ABSENT}) WHERE due <= ?2");
            let mut query = connection.prepare_cached(&sql)?;
            let people = query.query_map([away_for, at], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(people.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Notes that a person was asked, and where.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn asked_away(
        &self,
        person: PersonId,
        conversation: Option<ConversationId>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO away (person_id, asked_at, rested, conversation_id)
                VALUES (?1, ?2, 0, ?3) ON CONFLICT DO NOTHING";
            connection.execute(sql, params![person, at, conversation])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Pauses the routines of who was asked at least `patience` before `at` and did not answer.
    /// Returns whether any was.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn rest_unanswered(&self, at: i64, patience: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT person_id FROM away WHERE NOT rested AND asked_at <= ?1";
            let silent = connection
                .prepare_cached(sql)?
                .query_map([at.saturating_sub(patience)], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<PersonId>>>()?;
            for person in &silent {
                rest(connection, person)?;
            }
            Ok(!silent.is_empty())
        };
        self.writer.write(change).await
    }

    /// When the next question or pause is due.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_away_at(
        &self,
        away_for: i64,
        patience: i64,
    ) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT min(due) FROM (SELECT due FROM ({ABSENT})
                UNION ALL SELECT asked_at + ?2 FROM away WHERE NOT rested)"
            );
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([away_for, patience], |row| row.get(0))?)
        })
        .await
    }

    /// Who was asked in a conversation and may still answer.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn asked_in(
        &self,
        conversation: ConversationId,
    ) -> Result<Option<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT person_id FROM away WHERE conversation_id = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([conversation], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// The question a person has not answered yet: when it was asked, and how many of their
    /// routines are still on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn unanswered(&self, person: PersonId) -> Result<Option<(i64, u32)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT a.asked_at, count(*) FROM away a
                JOIN routines r ON r.person_id = a.person_id AND r.enabled
                WHERE a.person_id = ?1 AND NOT a.rested GROUP BY a.person_id";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([person], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?)
        })
        .await
    }

    /// What the person said. With a yes, returns the routines that had paused, which are on
    /// again and still without a next time; with a no they pause.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_away(
        &self,
        person: PersonId,
        keep: bool,
        at: i64,
    ) -> Result<Vec<RoutineId>, StoreError> {
        let change = move |connection: &Connection| {
            appear(connection, &person, at)?;
            if !keep {
                rest(connection, &person)?;
                return Ok(Vec::new());
            }
            connection.execute("DELETE FROM away WHERE person_id = ?1", [&person])?;
            let sql = "UPDATE routines SET enabled = 1, rested = 0, failures = 0
                WHERE person_id = ?1 AND rested RETURNING id";
            let back = connection
                .prepare_cached(sql)?
                .query_map([&person], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(back)
        };
        self.writer.write(change).await
    }

    /// Notes that a person was there by a way that is not a browser.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn appeared(&self, person: PersonId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| Ok(appear(connection, &person, at)?);
        self.writer.write(change).await
    }
}

fn appear(connection: &Connection, person: &PersonId, at: i64) -> rusqlite::Result<()> {
    let sql = "UPDATE people SET seen_at = max(seen_at, ?2) WHERE id = ?1";
    connection.execute(sql, params![person, at])?;
    Ok(())
}

/// The question stays noted, as answered by silence: it is not asked again until a yes.
fn rest(connection: &Connection, person: &PersonId) -> rusqlite::Result<()> {
    let sql = "UPDATE routines SET enabled = 0, rested = 1, next_at = NULL
        WHERE person_id = ?1 AND enabled";
    connection.execute(sql, [person])?;
    let sql = "UPDATE away SET rested = 1 WHERE person_id = ?1";
    connection.execute(sql, [person])?;
    Ok(())
}
