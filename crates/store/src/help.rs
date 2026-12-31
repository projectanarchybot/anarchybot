//! The first steps of a person, the numbers of their month and the models they keep out of
//! their lists.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{AgentId, PersonId, Store, StoreError};

/// How long the card of the first steps stays with who does not close it.
const FIRST_WEEKS: i64 = 21 * 24 * 60 * 60 * 1000;
/// Models a person may keep out: far more than there are, so that no one fills the database.
const HIDDEN_ROOM: i64 = 200;
const LONGEST_MODEL: usize = 200;

/// What a person has done, by what really happened, whoever did it and wherever. Whether there
/// is a bot is for the screen to say, which knows the ones they see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstSteps {
    /// The bot they first asked something that was answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<AgentId>,
    pub photo: bool,
    pub routine: bool,
    pub called: bool,
}

/// What happened in one month for one person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnMonth {
    /// The bots that answered them.
    pub bots: u32,
    /// What bots answered them.
    pub answers: u32,
    /// Tasks and reminders of theirs marked done.
    pub tasks: u32,
    /// Times a routine of theirs ran.
    pub routines: u32,
    /// Things kept for them: notes, expenses, dates and the rest.
    pub noted: u32,
}

impl Store {
    /// `None` once the person closed the card, or after their first three weeks.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn first_steps(
        &self,
        person: PersonId,
        at: i64,
    ) -> Result<Option<FirstSteps>, StoreError> {
        self.read(move |connection| {
            // The owner is there since before anything: theirs begin with the first bot.
            let sql = "SELECT EXISTS (SELECT 1 FROM first_steps_closed WHERE person = ?1),
                (SELECT CASE role WHEN 'owner'
                        THEN (SELECT min(created_at) FROM agents)
                        ELSE joined_at END
                    FROM people WHERE id = ?1)";
            let (closed, since): (bool, Option<i64>) =
                connection.query_row(sql, [&person], |row| Ok((row.get(0)?, row.get(1)?)))?;
            if closed || since.is_some_and(|since| at.saturating_sub(since) > FIRST_WEEKS) {
                return Ok(None);
            }
            Ok(Some(done(connection, &person)?))
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn close_first_steps(&self, person: PersonId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO first_steps_closed (person) VALUES (?1) ON CONFLICT DO NOTHING";
            connection.execute(sql, [&person])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What happened from `from` up to, not including, `to`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn month(
        &self,
        person: PersonId,
        from: i64,
        to: i64,
    ) -> Result<OwnMonth, StoreError> {
        self.read(move |connection| {
            let count = |sql: &str| -> rusqlite::Result<u32> {
                connection.query_row(sql, params![person, from, to], |row| row.get(0))
            };
            const ANSWERED: &str = "FROM turns
                WHERE asker = ?1 AND state = 'done' AND ended_at >= ?2 AND ended_at < ?3";
            Ok(OwnMonth {
                bots: count(&format!("SELECT count(DISTINCT agent_id) {ANSWERED}"))?,
                answers: count(&format!("SELECT count(*) {ANSWERED}"))?,
                tasks: count(
                    "SELECT count(*) FROM items WHERE owner = ?1
                        AND kind IN ('task', 'reminder') AND done_at >= ?2 AND done_at < ?3",
                )?,
                routines: count(
                    "SELECT count(*) FROM routine_runs
                        WHERE asker = ?1 AND at >= ?2 AND at < ?3",
                )?,
                noted: count(
                    "SELECT count(*) FROM items
                        WHERE owner = ?1 AND created_at >= ?2 AND created_at < ?3",
                )?,
            })
        })
        .await
    }

    /// Keeps a model out of the lists of a person, or puts it back.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hide_model(
        &self,
        person: PersonId,
        model: String,
        hidden: bool,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let changed = if !hidden {
                let sql = "DELETE FROM hidden_models WHERE person = ?1 AND model = ?2";
                connection.execute(sql, params![person, model])?
            } else if model.len() <= LONGEST_MODEL {
                let sql = "INSERT INTO hidden_models (person, model)
                    SELECT ?1, ?2 WHERE (SELECT count(*) FROM hidden_models WHERE person = ?1) < ?3
                    ON CONFLICT DO NOTHING";
                connection.execute(sql, params![person, model, HIDDEN_ROOM])?
            } else {
                0
            };
            Ok(changed > 0)
        };
        self.writer.write(change).await
    }
}

/// The person who wrote a message of a person, `''` standing for none: they are the owner.
const AUTHOR: &str = "ifnull(m.person_id, 'owner')";

fn done(connection: &Connection, person: &PersonId) -> rusqlite::Result<FirstSteps> {
    let exists = |sql: &str| -> rusqlite::Result<bool> {
        connection.query_row(sql, [person], |row| row.get(0))
    };
    let sql = format!(
        "SELECT t.agent_id FROM turns t WHERE t.asker = ?1 AND t.state = 'done'
            AND EXISTS (SELECT 1 FROM messages m WHERE m.conversation_id = t.conversation_id
                AND m.agent_id IS NULL AND m.routine IS NULL AND m.automation IS NULL
                AND {AUTHOR} = ?1)
        ORDER BY t.id LIMIT 1"
    );
    let asked = connection
        .prepare_cached(&sql)?
        .query_row([person], |row| row.get(0))
        .map(Some)
        .or_else(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })?;
    // A picture goes with the first message of a person written after it was given.
    let photo = exists(&format!(
        "SELECT EXISTS (SELECT 1 FROM attachments a
            WHERE a.kind = 'image' AND a.made IS NULL AND a.said_in IS NULL
                AND (SELECT {AUTHOR} FROM messages m WHERE m.conversation_id = a.conversation_id
                    AND m.agent_id IS NULL AND m.routine IS NULL AND m.at >= a.at
                    ORDER BY m.seq LIMIT 1) = ?1)"
    ))?;
    Ok(FirstSteps {
        asked,
        photo,
        routine: exists("SELECT EXISTS (SELECT 1 FROM routines WHERE person_id = ?1)")?,
        called: exists(
            "SELECT EXISTS (SELECT 1 FROM calls WHERE ifnull(person_id, 'owner') = ?1)",
        )?,
    })
}
