//! What was asked that a skill answered, kept to try a change of it before it is made.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{
    ConversationId, ExampleId, PersonId, Sight, SkillId, Store, StoreError,
    access::{SEEN, owner_of_new},
    unkept::is_unkept,
};

/// Examples one skill may have, of those a person sees.
pub const MOST_EXAMPLES: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillExample {
    pub id: ExampleId,
    pub title: String,
    pub request: String,
    /// Absent for one that was written and not taken from a conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    pub at: i64,
}

/// An example as it is kept.
#[derive(Debug, Clone)]
pub struct NewExample {
    /// Of whoever keeps it, so that sending it again after a lost answer is harmless.
    pub id: ExampleId,
    pub skill_id: SkillId,
    pub title: String,
    pub request: String,
    pub conversation_id: Option<ConversationId>,
}

impl Store {
    /// The examples of a skill the person sees, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skill_examples(
        &self,
        skill_id: SkillId,
        sight: Sight,
    ) -> Result<Vec<SkillExample>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT id, title, request, conversation_id, at FROM skill_examples
                WHERE skill_id = ?2 AND {SEEN} ORDER BY at, id"
            );
            let mut statement = connection.prepare_cached(&sql)?;
            let examples = statement.query_map(params![sight, skill_id], |row| {
                Ok(SkillExample {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    request: row.get(2)?,
                    conversation_id: row.get(3)?,
                    at: row.get(4)?,
                })
            })?;
            Ok(examples.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Keeps an example. It is seen by who sees the conversation it came from.
    ///
    /// # Errors
    ///
    /// Fails when there is no such skill, when the conversation keeps nothing, and with
    /// [`StoreError::NoRoom`] when the skill has as many as it may.
    pub async fn keep_skill_example(
        &self,
        example: NewExample,
        person: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let NewExample {
                id,
                skill_id,
                title,
                request,
                conversation_id,
            } = example;
            if let Some(conversation) = &conversation_id
                && is_unkept(connection, conversation)?
            {
                return Err(StoreError::Refused(
                    "nothing of a temporary conversation is kept".to_owned(),
                ));
            }
            let mine = owner_of_new(connection, &person)?;
            let sql = format!(
                "SELECT count(*) >= ?3 FROM skill_examples
                WHERE skill_id = ?2 AND id <> ?4 AND {SEEN}"
            );
            let full: bool =
                connection.query_row(&sql, params![mine, skill_id, MOST_EXAMPLES, id], |row| {
                    row.get(0)
                })?;
            if full {
                return Err(StoreError::NoRoom("examples"));
            }
            let sql = "INSERT OR IGNORE INTO skill_examples
                    (id, skill_id, owner, title, request, conversation_id, at)
                VALUES (?1, ?2, coalesce((SELECT owner FROM conversations WHERE id = ?5), ?6),
                    ?3, ?4, ?5, ?7)";
            connection.execute(
                sql,
                params![id, skill_id, title, request, conversation_id, mine, at],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Lets go of an example the person sees, if it is still there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_skill_example(
        &self,
        id: ExampleId,
        sight: Sight,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!("DELETE FROM skill_examples WHERE id = ?2 AND {SEEN}");
            connection.execute(&sql, params![sight, id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
