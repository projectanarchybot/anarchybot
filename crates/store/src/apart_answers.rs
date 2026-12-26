//! What a bot told one person of a group and nobody else. It is kept apart from the messages, so
//! that nothing which reads the conversation can meet it.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    AgentId, ConversationId, MessageId, Named, PersonId, Store, StoreError, TurnId, access, asker,
};

/// One thing told to one person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApartAnswer {
    /// The id it takes as a message when the person shows it to all.
    pub id: MessageId,
    pub agent_id: AgentId,
    /// The message it came after. Absent once that one is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<MessageId>,
    pub at: i64,
    pub text: String,
}

/// What one person has apart in one conversation, after a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApartOf {
    pub person: PersonId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    pub answers: Vec<ApartAnswer>,
}

impl Store {
    /// Keeps what the bot of a running turn tells only who asked. Refused where there is nobody
    /// to keep it from, or where the turn answers more than the one person.
    ///
    /// # Errors
    ///
    /// Fails when refused, or when the database cannot be written.
    pub async fn tell_apart(
        &self,
        turn: TurnId,
        id: MessageId,
        text: String,
        at: i64,
    ) -> Result<ApartOf, StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let (conversation_id, agent_id) = asked_directly(connection, turn)?;
            let person = asker::now(connection, turn)?
                .parse::<PersonId>()
                .map_err(|_| refused("more than one person asked: answer them all"))?;
            if !others_read(connection, &conversation_id, &person)? {
                return Err(refused("nobody else reads this conversation: just answer"));
            }
            // After something that stays: an answer with no words yet may go when it ends, and
            // the card would go from the screen with it.
            let sql = "INSERT INTO apart_answers
                    (id, conversation_id, person_id, agent_id, turn, after_seq, at, text)
                SELECT ?1, ?2, ?3, ?4, ?5, ifnull(max(seq), 0), ?6, ?7
                    FROM messages WHERE conversation_id = ?2
                        AND (agent_id IS NULL OR text <> '')";
            connection.execute(
                sql,
                params![id, conversation_id, person, agent_id, turn.0, at, text],
            )?;
            let answers = of(connection, &conversation_id, &person)?;
            Ok(ApartOf {
                person,
                conversation_id,
                agent_id,
                answers,
            })
        };
        let mut told = self.writer.write(change).await?;
        hide_all(&mask, &mut told.answers);
        Ok(told)
    }

    /// Takes one away for good. Only who it was told to.
    ///
    /// # Errors
    ///
    /// Fails when this person has no such one.
    pub async fn drop_apart(&self, person: PersonId, id: MessageId) -> Result<ApartOf, StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let (conversation_id, agent_id, _) = taken(connection, &person, &id)?;
            let answers = of(connection, &conversation_id, &person)?;
            Ok(ApartOf {
                person,
                conversation_id,
                agent_id,
                answers,
            })
        };
        let mut left = self.writer.write(change).await?;
        hide_all(&mask, &mut left.answers);
        Ok(left)
    }

    /// Writes one into the conversation as a message of the bot, for all to read. Only who it was
    /// told to. Gives the words written along.
    ///
    /// # Errors
    ///
    /// Fails when this person has no such one.
    pub async fn show_apart(
        &self,
        person: PersonId,
        id: MessageId,
        at: i64,
    ) -> Result<(ApartOf, String), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let (conversation_id, agent_id, text) = taken(connection, &person, &id)?;
            let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.execute(sql, params![id, conversation_id, agent_id, at, text])?;
            let sql = "UPDATE conversations SET updated_at = ?2 WHERE id = ?1";
            connection.execute(sql, params![conversation_id, at])?;
            let answers = of(connection, &conversation_id, &person)?;
            let told = ApartOf {
                person,
                conversation_id,
                agent_id,
                answers,
            };
            Ok((told, text))
        };
        let (mut left, text) = self.writer.write(change).await?;
        hide_all(&mask, &mut left.answers);
        Ok((left, text))
    }
}

fn refused(why: &str) -> StoreError {
    StoreError::Refused(why.to_owned())
}

/// The conversation and the bot of a turn that answers what a person wrote there: not a
/// teammate's request, a step of a flow or a meeting, whose words go on to others.
fn asked_directly(
    connection: &Connection,
    turn: TurnId,
) -> Result<(ConversationId, AgentId), StoreError> {
    let sql = "SELECT conversation_id, agent_id FROM turns t
        WHERE id = ?1 AND state = 'running' AND run IS NULL AND meeting IS NULL
            AND NOT EXISTS (SELECT 1 FROM handoffs WHERE turn = t.id)";
    connection
        .query_row(sql, [turn.0], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or_else(|| refused("this is only for answering what a person wrote"))
}

/// Whether it is a group that somebody besides `person` reads.
fn others_read(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
) -> Result<bool, StoreError> {
    let sql = "SELECT count(*) > 1 FROM participants WHERE conversation_id = ?1";
    if !connection.query_row(sql, [conversation_id], |row| row.get::<_, bool>(0))? {
        return Ok(false);
    }
    let sql = "SELECT id FROM people WHERE removed_at IS NULL AND id <> ?1";
    let others = connection
        .prepare_cached(sql)?
        .query_map([person], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<PersonId>>>()?;
    let thing = Named::Conversation(conversation_id.clone());
    for other in others {
        if access::may(connection, &other, &thing)? != crate::May::Nothing {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Empties one of this person, and returns what it was.
fn taken(
    connection: &Connection,
    person: &PersonId,
    id: &MessageId,
) -> Result<(ConversationId, AgentId, String), StoreError> {
    let sql = "SELECT a.conversation_id, a.agent_id, a.text FROM apart_answers a
        JOIN conversations c ON c.id = a.conversation_id AND c.removed_at IS NULL
        WHERE a.id = ?1 AND a.person_id = ?2 AND a.text <> ''";
    let found: (ConversationId, AgentId, String) = connection
        .query_row(sql, params![id, person], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()?
        .ok_or(StoreError::NotFound("answer"))?;
    // Who no longer sees the conversation writes nothing into it either.
    let thing = Named::Conversation(found.0.clone());
    if access::may(connection, person, &thing)? == crate::May::Nothing {
        return Err(StoreError::NotFound("answer"));
    }
    let sql = "UPDATE apart_answers SET text = '' WHERE id = ?1";
    connection.execute(sql, [id])?;
    Ok(found)
}

/// What one person has apart in a conversation, the oldest first.
pub(crate) fn of(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
) -> rusqlite::Result<Vec<ApartAnswer>> {
    let sql = "SELECT a.id, a.agent_id,
            (SELECT id FROM messages m WHERE m.conversation_id = a.conversation_id
                AND m.seq <= a.after_seq ORDER BY m.seq DESC LIMIT 1),
            a.at, a.text
        FROM apart_answers a
        WHERE a.conversation_id = ?1 AND a.person_id = ?2 AND a.text <> ''
        ORDER BY a.at, a.id";
    let mut query = connection.prepare_cached(sql)?;
    let answers = query.query_map(params![conversation_id, person], |row| {
        Ok(ApartAnswer {
            id: row.get(0)?,
            agent_id: row.get(1)?,
            after: row.get(2)?,
            at: row.get(3)?,
            text: row.get(4)?,
        })
    })?;
    answers.collect()
}

pub(crate) fn hide_all(mask: &crate::Mask, answers: &mut [ApartAnswer]) {
    for answer in answers {
        mask.hide(&mut answer.text);
    }
}
