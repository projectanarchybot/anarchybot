//! Old conversations that leave by themselves, for a person who turned that on: never one that
//! something still holds, never one of somebody else, and only after a warning.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{ConversationId, PersonId, Removed, Store, StoreError, conversations};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// How long before one leaves its person is told.
const WARNED: i64 = 7 * DAY;

/// What a person chose, and which of their conversations are about to leave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaving {
    /// After how many months with nobody writing; absent when off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub months: Option<u32>,
    /// The ones told about, the first to leave first.
    pub conversations: Vec<LeavingOne>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeavingOne {
    pub conversation_id: ConversationId,
    pub title: String,
    pub on: i64,
}

/// What a look at the old conversations did.
#[derive(Debug, Default)]
pub struct Swept {
    /// Who is to be told, and how many of theirs leave.
    pub told: Vec<(PersonId, u32)>,
    /// The ones that left, with what has to be ended outside the database.
    pub gone: Vec<(ConversationId, Removed)>,
}

/// The conversations of `?1` that nobody wrote in since `?2` and that nothing holds.
const FREE: &str = "SELECT c.id FROM conversations c
    WHERE c.removed_at IS NULL AND c.unkept_of IS NULL AND c.app_key IS NULL
        AND ifnull(c.owner, 'owner') = ?1
        AND max(c.updated_at, ifnull(c.kept_at, 0)) < ?2
        AND (c.owner IS NOT NULL OR NOT EXISTS
            (SELECT 1 FROM people WHERE role <> 'owner' AND removed_at IS NULL))
        AND NOT EXISTS (SELECT 1 FROM people WHERE guest_of = c.id AND removed_at IS NULL)
        AND NOT EXISTS (SELECT 1 FROM messages WHERE conversation_id = c.id
            AND agent_id IS NULL AND ifnull(person_id, 'owner') <> ?1)
        AND NOT EXISTS (SELECT 1 FROM arrangement
            WHERE kind = 'group' AND id = c.id AND pinned)
        AND NOT EXISTS (SELECT 1 FROM pins WHERE conversation_id = c.id)
        AND NOT EXISTS (SELECT 1 FROM items WHERE conversation_id = c.id AND done_at IS NULL
            AND kind IN ('appointment', 'task', 'reminder', 'bill'))
        AND NOT EXISTS (SELECT 1 FROM routines WHERE conversation_id = c.id)
        AND NOT EXISTS (SELECT 1 FROM routine_bots WHERE conversation_id = c.id)
        AND NOT EXISTS (SELECT 1 FROM automations WHERE conversation_id = c.id)
        AND NOT EXISTS (SELECT 1 FROM flow_runs
            WHERE conversation_id = c.id AND state = 'running')
        AND NOT EXISTS (SELECT 1 FROM meetings
            WHERE conversation_id = c.id AND state <> 'ended')
        AND NOT EXISTS (SELECT 1 FROM waits WHERE conversation_id = c.id)
        AND NOT EXISTS (SELECT 1 FROM approvals WHERE conversation_id = c.id AND answer IS NULL)
        AND NOT EXISTS (SELECT 1 FROM turns WHERE conversation_id = c.id
            AND state IN ('queued', 'running', 'waiting', 'limit', 'paused'))
        AND NOT EXISTS (SELECT 1 FROM pages WHERE conversation_id = c.id AND kept)";

/// How long `months` with nobody writing are.
fn idle(months: u32) -> i64 {
    let days = match months {
        6 => 183,
        12 => 365,
        24 => 730,
        months => i64::from(months) * 30,
    };
    days * DAY
}

impl Store {
    /// What `person` chose, and what is about to leave at `now`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn leaving(&self, person: PersonId, now: i64) -> Result<Leaving, StoreError> {
        self.read(move |connection| {
            let months = months_of(connection, &person)?;
            let mut conversations = Vec::new();
            if let Some(months) = months {
                // One written in since it was told of is not listed.
                let sql = format!(
                    "SELECT id, title, leaves_at FROM conversations
                    WHERE leaves_at IS NOT NULL AND id IN ({FREE}) ORDER BY leaves_at, id"
                );
                conversations = connection
                    .prepare_cached(&sql)?
                    .query_map(params![person, now - (idle(months) - WARNED)], |row| {
                        Ok(LeavingOne {
                            conversation_id: row.get(0)?,
                            title: row.get(1)?,
                            on: row.get(2)?,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
            }
            Ok(Leaving {
                months,
                conversations,
            })
        })
        .await
    }

    /// When the first told of leaves, or far ahead when none was; `None` when nobody turned it on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_old_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT ifnull((SELECT min(leaves_at) FROM conversations
                    WHERE leaves_at IS NOT NULL), 9223372036854775807)
                WHERE EXISTS (SELECT 1 FROM old_conversations)";
            let next = connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))
                .optional()?;
            Ok(next)
        })
        .await
    }

    /// Turns it on for `person` after `months`, or off.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn leave_old(&self, person: PersonId, months: Option<u32>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            match months {
                Some(months) => {
                    let sql = "INSERT INTO old_conversations (person, months) VALUES (?1, ?2)
                        ON CONFLICT DO UPDATE SET months = excluded.months";
                    connection.execute(sql, params![person, months])?;
                }
                None => {
                    let sql = "DELETE FROM old_conversations WHERE person = ?1";
                    connection.execute(sql, [&person])?;
                }
            }
            // Told again by the next look, with the time now chosen.
            let sql = "UPDATE conversations SET leaves_at = NULL
                WHERE leaves_at IS NOT NULL AND ifnull(owner, 'owner') = ?1";
            connection.execute(sql, [&person])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The person wants to keep it: it counts as written in at `now`.
    ///
    /// # Errors
    ///
    /// Fails when it is not theirs.
    pub async fn keep_old(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        now: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE conversations SET kept_at = ?3, leaves_at = NULL
                WHERE id = ?2 AND ifnull(owner, 'owner') = ?1 AND removed_at IS NULL";
            if connection.execute(sql, params![person, conversation_id, now])? == 0 {
                return Err(StoreError::NotFound("conversation"));
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Looks at the old conversations of who turned it on: tells of the ones about to leave, and
    /// takes away the ones whose time came.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn sweep_old(&self, now: i64) -> Result<Swept, StoreError> {
        let change = move |connection: &Connection| {
            let chosen: Vec<(PersonId, u32)> = connection
                .prepare_cached("SELECT person, months FROM old_conversations")?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut swept = Swept::default();
            for (person, months) in chosen {
                let idle = idle(months);
                let soon = now - (idle - WARNED);
                // One that something came to hold, or was written in, is told of anew later.
                let sql = format!(
                    "UPDATE conversations SET leaves_at = NULL WHERE leaves_at IS NOT NULL
                    AND ifnull(owner, 'owner') = ?1 AND id NOT IN ({FREE})"
                );
                connection
                    .prepare_cached(&sql)?
                    .execute(params![person, soon])?;
                let sql = format!(
                    "UPDATE conversations SET leaves_at =
                        max(?3, max(updated_at, ifnull(kept_at, 0)) + ?4)
                    WHERE leaves_at IS NULL AND id IN ({FREE})"
                );
                let told = connection.prepare_cached(&sql)?.execute(params![
                    person,
                    soon,
                    now + WARNED,
                    idle
                ])?;
                if told > 0 {
                    let count = u32::try_from(told).unwrap_or(u32::MAX);
                    swept.told.push((person.clone(), count));
                }
                let sql = format!(
                    "SELECT id FROM conversations WHERE leaves_at <= ?3 AND id IN ({FREE})"
                );
                let due: Vec<ConversationId> = connection
                    .prepare_cached(&sql)?
                    .query_map(params![person, now - idle, now], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                for id in due {
                    if let Some(removed) = conversations::remove(connection, &id, now)? {
                        swept.gone.push((id, removed));
                    }
                }
            }
            Ok(swept)
        };
        self.writer.write(change).await
    }
}

fn months_of(connection: &Connection, person: &PersonId) -> rusqlite::Result<Option<u32>> {
    let sql = "SELECT months FROM old_conversations WHERE person = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([person], |row| row.get(0))
        .optional()
}
