//! What a bot says on its own in the conversation a person has with it alone: a note from one
//! person of the house to another, and what it calls about.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConversationId, MessageId, PersonId, ProjectId, Store, StoreError,
    access::{owner_of_new, used},
    conversations::{insert, join},
};

/// A note to be left.
#[derive(Debug)]
pub struct FamilyNote {
    pub person: PersonId,
    pub agent_id: AgentId,
    /// The conversation it was asked in, whose project a new one is of.
    pub beside: ConversationId,
    pub message_id: MessageId,
    /// Of the conversation, when there is none yet.
    pub title: String,
    pub text: String,
    pub at: i64,
}

impl Store {
    /// Whom the bot may leave a note for, on behalf of `sender`: whoever else is in and uses it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn note_targets(
        &self,
        sender: PersonId,
        agent_id: AgentId,
    ) -> Result<Vec<(PersonId, String)>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT p.id, iif(p.name = '', 'owner', p.name) FROM people p, agents a
                    WHERE a.id = ?1 AND p.id <> ?2 AND p.removed_at IS NULL AND {}
                    ORDER BY p.joined_at, p.id",
                used("a", "p.id")
            );
            let mut query = connection.prepare_cached(&sql)?;
            let targets = query.query_map(params![agent_id, sender], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
            Ok(targets.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The latest conversation the person has with this bot alone in the project, or a new one of
    /// theirs, and whether it is new.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn conversation_with(
        &self,
        person: PersonId,
        agent_id: AgentId,
        project_id: ProjectId,
        title: String,
        at: i64,
    ) -> Result<(ConversationId, bool), StoreError> {
        let change = move |connection: &Connection| {
            let owner = owner_of_new(connection, &person)?;
            let id = ConversationId::random();
            let new_one = NewAlone {
                id,
                project_id,
                title,
                at,
            };
            Ok(alone_with(connection, owner.as_ref(), &agent_id, new_one)?)
        };
        self.writer.write(change).await
    }

    /// Writes what the bot says by itself in a conversation.
    ///
    /// # Errors
    ///
    /// Fails when the conversation is gone.
    pub async fn bot_says(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        message_id: MessageId,
        text: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            says(
                connection,
                &conversation_id,
                &agent_id,
                &message_id,
                &text,
                at,
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Writes the note, said by the bot, in the latest conversation the person keeps to themselves
    /// with it alone, or in a new one that only they see. Says which, and whether it is new.
    ///
    /// # Errors
    ///
    /// Fails when the conversation it was asked in is gone.
    pub async fn leave_note(&self, note: FamilyNote) -> Result<(ConversationId, bool), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT project_id FROM conversations WHERE id = ?1";
            let project_id = connection
                .query_row(sql, [&note.beside], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("conversation"))?;
            let owner = Some(&note.person);
            let id = ConversationId::random();
            let new_one = NewAlone {
                id,
                project_id,
                title: note.title,
                at: note.at,
            };
            let (id, new) = alone_with(connection, owner, &note.agent_id, new_one)?;
            says(
                connection,
                &id,
                &note.agent_id,
                &note.message_id,
                &note.text,
                note.at,
            )?;
            Ok((id, new))
        };
        self.writer.write(change).await
    }
}

/// A conversation to be, should there be none.
struct NewAlone {
    id: ConversationId,
    project_id: ProjectId,
    title: String,
    at: i64,
}

/// The latest conversation of this owner with this bot alone in the project, or the new one, and
/// whether it is new.
fn alone_with(
    connection: &Connection,
    owner: Option<&PersonId>,
    agent_id: &AgentId,
    new_one: NewAlone,
) -> rusqlite::Result<(ConversationId, bool)> {
    let sql = "SELECT c.id FROM conversations c
            JOIN participants mine ON mine.conversation_id = c.id AND mine.agent_id = ?2
        WHERE c.owner IS ?1 AND c.unkept_of IS NULL AND c.project_id = ?3
            AND NOT EXISTS (SELECT 1 FROM participants other
                WHERE other.conversation_id = c.id AND other.agent_id <> ?2)
        ORDER BY c.updated_at DESC LIMIT 1";
    let found = connection
        .query_row(sql, params![owner, agent_id, new_one.project_id], |row| {
            row.get(0)
        })
        .optional()?;
    if let Some(id) = found {
        return Ok((id, false));
    }
    let NewAlone {
        id,
        project_id,
        title,
        at,
    } = new_one;
    insert(connection, &id, &project_id, &title, at, owner)?;
    join(connection, &id, agent_id)?;
    Ok((id, true))
}

fn says(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    message_id: &MessageId,
    text: &str,
    at: i64,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    connection.execute(
        sql,
        params![message_id, conversation_id, agent_id, at, text],
    )?;
    let sql = "UPDATE conversations SET updated_at = ?2 WHERE id = ?1";
    connection.execute(sql, params![conversation_id, at])?;
    Ok(())
}
