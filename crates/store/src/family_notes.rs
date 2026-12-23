//! A note from one person of the house to another, which a bot leaves in the conversation the
//! other has with it alone.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConversationId, MessageId, PersonId, Store, StoreError,
    access::used,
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
            let sql = "SELECT c.id FROM conversations c
                    JOIN participants mine ON mine.conversation_id = c.id AND mine.agent_id = ?2
                WHERE c.owner = ?1 AND c.unkept_of IS NULL AND c.project_id = ?3
                    AND NOT EXISTS (SELECT 1 FROM participants other
                        WHERE other.conversation_id = c.id AND other.agent_id <> ?2)
                ORDER BY c.updated_at DESC LIMIT 1";
            let found: Option<ConversationId> = connection
                .query_row(
                    sql,
                    params![note.person, note.agent_id, project_id],
                    |row| row.get(0),
                )
                .optional()?;
            let new = found.is_none();
            let id = match found {
                Some(id) => id,
                None => {
                    let id = ConversationId::random();
                    let owner = Some(&note.person);
                    insert(connection, &id, &project_id, &note.title, note.at, owner)?;
                    join(connection, &id, &note.agent_id)?;
                    id
                }
            };
            let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            let said = params![note.message_id, id, note.agent_id, note.at, note.text];
            connection.execute(sql, said)?;
            let sql = "UPDATE conversations SET updated_at = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, note.at])?;
            Ok((id, new))
        };
        self.writer.write(change).await
    }
}
