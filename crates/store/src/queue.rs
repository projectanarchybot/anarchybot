//! What waits behind a bot that is working: the messages of a person that no turn has read yet,
//! which that person reorders, rewrites and takes out until one begins.

use rusqlite::{Connection, params};
use serde::Deserialize;

use crate::{
    AgentId, ConversationId, MessageId, PersonId, Store, StoreError,
    conversations::{self, listed},
    group_pages,
    turns::enqueue,
};

/// What a person does with what waits.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum QueueChange {
    /// The order to read theirs in.
    Order {
        ids: Vec<MessageId>,
    },
    Text {
        id: MessageId,
        text: String,
    },
    Drop {
        id: MessageId,
    },
}

/// The last message the turns going on in conversation `?1` know. What came after waits.
const KNOWN: &str = "(SELECT max(seen) FROM turns
    WHERE conversation_id = ?1 AND state IN ('running', 'waiting') AND asked = 0)";

struct Waiting {
    id: MessageId,
    seq: i64,
    /// Where it goes in line, which orders what the bot reads.
    place: i64,
    by: PersonId,
    lined: Vec<AgentId>,
}

/// Who a message put in line, as it is kept.
pub(crate) fn lined(agents: &[AgentId]) -> rusqlite::Result<String> {
    serde_json::to_string(agents)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))
}

/// What waits in a conversation, in the order it will be read.
fn waiting(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Vec<Waiting>> {
    let sql = format!(
        "SELECT m.id, m.seq, ifnull(m.place, m.seq), ifnull(m.person_id, 'owner'), m.lined
        FROM messages m
        WHERE m.conversation_id = ?1
            AND EXISTS (SELECT 1 FROM turns WHERE conversation_id = ?1 AND state = 'queued')
            AND m.seq > {KNOWN}
            AND m.agent_id IS NULL AND m.lined IS NOT NULL AND m.read_by IS NULL
            AND m.routine IS NULL AND m.automation IS NULL AND m.app IS NULL
            AND NOT EXISTS (SELECT 1 FROM steers WHERE message = m.seq)
        ORDER BY 3"
    );
    connection
        .prepare_cached(&sql)?
        .query_map([conversation_id], |row| {
            Ok(Waiting {
                id: row.get(0)?,
                seq: row.get(1)?,
                place: row.get(2)?,
                by: row.get(3)?,
                lined: listed(row, 4)?,
            })
        })?
        .collect()
}

/// The one of this person that still waits.
fn own(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
    id: &MessageId,
) -> Result<Waiting, StoreError> {
    waiting(connection, conversation_id)?
        .into_iter()
        .find(|one| one.id == *id && one.by == *person)
        .ok_or_else(|| StoreError::Refused("that message was already taken up".to_owned()))
}

/// Takes a bot out of the line when nothing that waits asks it any more. A turn that began once,
/// or that something else asked for, stays.
fn unline(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<()> {
    let sql = format!(
        "DELETE FROM turns WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued'
            AND attempts = 0 AND asked = 0 AND run IS NULL AND meeting IS NULL
            AND NOT EXISTS (SELECT 1 FROM messages m, json_each(m.lined) j
                WHERE m.conversation_id = ?1 AND m.seq > ifnull({KNOWN}, 0) AND j.value = ?2)"
    );
    connection
        .prepare_cached(&sql)?
        .execute(params![conversation_id, agent_id])?;
    Ok(())
}

impl Store {
    /// The messages that wait in a conversation, in the order they will be read.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<MessageId>, StoreError> {
        self.read(move |connection| {
            let waiting = waiting(connection, &conversation_id)?;
            Ok(waiting.into_iter().map(|one| one.id).collect())
        })
        .await
    }

    /// Reads what waits of this person in another order, in the places their messages held. What
    /// is named and no longer waits is left alone, and what is not named comes after.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn reorder_waiting(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        order: Vec<MessageId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let mut mine: Vec<Waiting> = waiting(connection, &conversation_id)?
                .into_iter()
                .filter(|one| one.by == person)
                .collect();
            let places: Vec<i64> = mine.iter().map(|one| one.place).collect();
            let mut next = Vec::with_capacity(mine.len());
            for id in &order {
                if let Some(at) = mine.iter().position(|one| one.id == *id) {
                    next.push(mine.remove(at));
                }
            }
            next.append(&mut mine);
            let sql = "UPDATE messages SET place = ?2 WHERE seq = ?1";
            for (one, place) in next.iter().zip(places) {
                connection
                    .prepare_cached(sql)?
                    .execute(params![one.seq, place])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Says something else in a message that waits. One that now calls other bots puts them in
    /// line instead. Returns those it brought into the conversation.
    ///
    /// # Errors
    ///
    /// Fails when it no longer waits.
    pub async fn reword_waiting(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        message_id: MessageId,
        text: String,
        called: Vec<AgentId>,
    ) -> Result<Vec<AgentId>, StoreError> {
        let change = move |connection: &Connection| {
            let one = own(connection, &conversation_id, &person, &message_id)?;
            group_pages::may_write(connection, &conversation_id, person.as_str())?;
            let sql = "UPDATE messages SET text = ?2 WHERE seq = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![one.seq, text])?;
            let mut joined = Vec::new();
            if called.is_empty() {
                return Ok(joined);
            }
            let sql = "UPDATE messages SET lined = ?2 WHERE seq = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![one.seq, lined(&called)?])?;
            for agent_id in &called {
                if conversations::join(connection, &conversation_id, agent_id)? {
                    joined.push(agent_id.clone());
                }
                enqueue(connection, &conversation_id, agent_id, person.as_str())?;
            }
            for agent_id in one.lined.iter().filter(|one| !called.contains(one)) {
                unline(connection, &conversation_id, agent_id)?;
            }
            Ok(joined)
        };
        self.writer.write(change).await
    }

    /// Takes a message that waits out of the conversation, with the recording of one spoken.
    ///
    /// # Errors
    ///
    /// Fails when it no longer waits.
    pub async fn drop_waiting(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        message_id: MessageId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let one = own(connection, &conversation_id, &person, &message_id)?;
            let sql = "DELETE FROM attachments WHERE conversation_id = ?1 AND said_in = ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![conversation_id, message_id])?;
            let sql = "DELETE FROM messages WHERE seq = ?1";
            connection.prepare_cached(sql)?.execute([one.seq])?;
            for agent_id in &one.lined {
                unline(connection, &conversation_id, agent_id)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}
