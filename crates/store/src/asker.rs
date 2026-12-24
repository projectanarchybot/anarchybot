//! Whom each answer acts for. An agent reaches the things of that person and everybody's, and of
//! nobody's own when the answer mixes what different people said.
//!
//! `turns.asker` holds who opened the turn, set when it is put in line, and settled when it
//! begins. What arrives after it began can only narrow it.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{ConversationId, PersonId, Sight, Store, StoreError, TurnId};

/// Nobody in particular.
pub(crate) const NOBODY: &str = "";

/// Who wrote message `m`: a routine writes for whom it says.
pub(crate) const AUTHOR: &str = "coalesce((SELECT asker FROM routine_runs WHERE message = m.seq),
    m.person_id, 'owner')";

impl Store {
    /// Whose conversation this is for now: who wrote its latest message, or had it written.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversation_asker(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Option<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {AUTHOR} FROM messages m WHERE m.conversation_id = ?1
                    AND m.agent_id IS NULL ORDER BY m.seq DESC LIMIT 1"
            );
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([&conversation_id], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// Whom the answer of a turn acts for right now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn turn_asker(&self, turn: TurnId) -> Result<Sight, StoreError> {
        self.read(move |connection| {
            let asker = now(connection, turn)?;
            Ok(asker.parse::<PersonId>().ok())
        })
        .await
    }
}

/// The asker of a turn as it stands: narrowed by who spoke to it since it began, by the turn it
/// answers a teammate for, and by whether the person is still in.
pub(crate) fn now(connection: &Connection, turn: TurnId) -> rusqlite::Result<String> {
    let sql = "SELECT asker FROM turns WHERE id = ?1";
    let asker: Option<String> = connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| row.get(0))
        .optional()?;
    let Some(asker) = asker.filter(|asker| asker != NOBODY) else {
        return Ok(NOBODY.to_owned());
    };
    let sql = "SELECT EXISTS (SELECT 1 FROM steers s JOIN messages m ON m.seq = s.message
            WHERE s.turn = ?1 AND s.handed AND ifnull(m.person_id, 'owner') <> ?2)
        OR NOT EXISTS (SELECT 1 FROM people WHERE id = ?2 AND removed_at IS NULL)";
    let narrowed: bool = connection
        .prepare_cached(sql)?
        .query_row(params![turn.0, asker], |row| row.get(0))?;
    let narrowed = narrowed
        || match parent(connection, turn)? {
            Some(parent) => now(connection, parent)? != asker,
            None => false,
        };
    Ok(if narrowed { NOBODY.to_owned() } else { asker })
}

/// Where a turn that waited for two people stops reading, and who the rest is from.
pub(crate) struct Parted {
    pub until: i64,
    pub rest: String,
}

/// Two people are never answered as one request: a turn that both put in line reads up to where
/// the second begins to speak, as the first one's, and the rest is put in line apart. Only where
/// one bot answers: with more, whom each message was for is not kept.
pub(crate) fn part(
    connection: &Connection,
    turn: TurnId,
    latest: i64,
) -> rusqlite::Result<Option<Parted>> {
    let sql = format!(
        "SELECT m.seq, {AUTHOR} FROM turns t
            JOIN messages m ON m.conversation_id = t.conversation_id
        WHERE t.id = ?1 AND t.asker = ?3 AND t.asked = 0 AND t.aside = 0 AND t.run IS NULL
            AND t.meeting IS NULL AND m.agent_id IS NULL AND NOT m.heard AND m.seq <= ?2
            AND (SELECT count(*) FROM participants p
                WHERE p.conversation_id = t.conversation_id) = 1
            AND m.seq > (SELECT ifnull(max(seen), 0) FROM turns
                WHERE conversation_id = t.conversation_id AND id <> t.id)
        ORDER BY m.seq"
    );
    let unread = connection
        .prepare_cached(&sql)?
        .query_map(params![turn.0, latest, NOBODY], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let Some((_, first)) = unread.first() else {
        return Ok(None);
    };
    let Some(at) = unread.iter().position(|(_, author)| author != first) else {
        return Ok(None);
    };
    let others = &unread[at..];
    let (seq, second) = &others[0];
    let alone = others.iter().all(|(_, author)| author == second);
    let sql = "UPDATE turns SET asker = ?2 WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![turn.0, first])?;
    Ok(Some(Parted {
        until: seq - 1,
        rest: if alone {
            second.clone()
        } else {
            NOBODY.to_owned()
        },
    }))
}

/// Settles whom a turn acts for as it begins, having read the conversation up to `latest`.
pub(crate) fn begin(
    connection: &Connection,
    turn: TurnId,
    conversation_id: &ConversationId,
    latest: i64,
) -> rusqlite::Result<String> {
    let step = format!(
        "SELECT CASE WHEN EXISTS (SELECT 1 FROM approvals a JOIN turns x ON x.id = a.turn
                WHERE x.run = t.run AND a.kind = 'step' AND a.answer IS NOT NULL
                    AND ifnull(a.person_id, 'owner') <> {AUTHOR}) THEN ?2 ELSE {AUTHOR} END
        FROM turns t JOIN flow_runs f ON f.id = t.run JOIN messages m ON m.seq = f.request
        WHERE t.id = ?1"
    );
    let of_step: Option<String> = connection
        .prepare_cached(&step)?
        .query_row(params![turn.0, NOBODY], |row| row.get(0))
        .optional()?;
    let asker = match (of_step, parent(connection, turn)?) {
        (Some(asker), _) => asker,
        (None, Some(parent)) => now(connection, parent)?,
        (None, None) => {
            // What nobody had read yet, when others said it, is read by this one too. In a
            // meeting what was said since it began goes on being told.
            let sql = format!(
                "SELECT CASE WHEN EXISTS (SELECT 1 FROM messages m
                        WHERE m.conversation_id = ?2 AND m.agent_id IS NULL AND NOT m.heard
                            AND m.seq <= ?3 AND {AUTHOR} <> t.asker
                            AND m.seq > ifnull(
                                (SELECT first_message FROM meetings WHERE id = t.meeting),
                                (SELECT ifnull(max(seen), 0) FROM turns
                                    WHERE conversation_id = ?2 AND id <> ?1)))
                    THEN ?4 ELSE t.asker END
                FROM turns t WHERE t.id = ?1"
            );
            connection
                .prepare_cached(&sql)?
                .query_row(params![turn.0, conversation_id, latest, NOBODY], |row| {
                    row.get(0)
                })?
        }
    };
    let sql = "UPDATE turns SET asker = ?2 WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![turn.0, asker])?;
    Ok(asker)
}

/// The turn that asked a teammate for this one.
fn parent(connection: &Connection, turn: TurnId) -> rusqlite::Result<Option<TurnId>> {
    let sql = "SELECT from_turn FROM handoffs WHERE turn = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| row.get(0).map(TurnId))
        .optional()
}
