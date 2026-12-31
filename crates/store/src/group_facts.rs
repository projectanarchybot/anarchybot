//! What a group knows: sentences its people keep for its bots, told in it and nowhere else.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{ConversationId, NoteId, PersonId, Store, StoreError, group_pages::group};

/// Sentences a group may keep. They are told in every turn of it.
const MOST: u32 = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupFact {
    pub id: NoteId,
    pub text: String,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn group_facts(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<GroupFact>, StoreError> {
        let mask = self.mask();
        let mut facts = self
            .read(move |connection| Ok(read(connection, &conversation_id)?))
            .await?;
        for fact in &mut facts {
            mask.hide(&mut fact.text);
        }
        Ok(facts)
    }

    /// Keeps a sentence of a group, or changes the one of the id.
    ///
    /// # Errors
    ///
    /// Fails when there is no such group or sentence in it, or it has too many.
    pub async fn put_group_fact(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        id: Option<NoteId>,
        text: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            group(connection, &conversation_id)?;
            let kept = read(connection, &conversation_id)?;
            if let Some(id) = id {
                let before = kept
                    .iter()
                    .find(|fact| fact.id == id)
                    .ok_or(StoreError::NotFound("memory"))?;
                let text = mask.unmask(&[&before.text], text)?;
                let sql = "UPDATE group_facts SET text = ?2 WHERE id = ?1";
                connection.execute(sql, params![id, text])?;
                return Ok(());
            }
            if kept.len() >= MOST as usize {
                return Err(StoreError::NoRoom("things this group knows"));
            }
            let sql = "INSERT INTO group_facts (id, conversation_id, person_id, text, at)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            let text = mask.unmask(&[], text)?;
            connection.execute(
                sql,
                params![NoteId::random(), conversation_id, person, text, at],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_group_fact(
        &self,
        conversation_id: ConversationId,
        id: NoteId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM group_facts WHERE id = ?1 AND conversation_id = ?2";
            connection.execute(sql, params![id, conversation_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// What a group knows, the oldest first.
pub(crate) fn read(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Vec<GroupFact>> {
    let sql = "SELECT id, text FROM group_facts WHERE conversation_id = ?1 ORDER BY at, id";
    connection
        .prepare_cached(sql)?
        .query_map([conversation_id], |row| {
            Ok(GroupFact {
                id: row.get(0)?,
                text: row.get(1)?,
            })
        })?
        .collect()
}
