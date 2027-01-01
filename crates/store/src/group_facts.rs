//! What a group knows: sentences its people keep for its bots, told in it and nowhere else.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{ConversationId, NoteId, PersonId, Store, StoreError, group_pages::group};

/// Sentences a group may keep. They are told in every turn of it.
const MOST: u32 = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupFact {
    pub id: NoteId,
    pub text: String,
    /// Another asked to change it, and who wrote it has not said.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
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

    /// Keeps a sentence of a group, or changes the one of the id. A change of another person waits
    /// for who wrote it.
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
                if !held(connection, &person, &id, Some(&text))? {
                    let sql = "UPDATE group_facts
                        SET text = ?2, changed_by = NULL, changed_to = NULL WHERE id = ?1";
                    connection.execute(sql, params![id, text])?;
                }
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

    /// Takes a sentence away. Asked by another than who wrote it, it waits for them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_group_fact(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        id: NoteId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if read(connection, &conversation_id)?
                .iter()
                .any(|fact| fact.id == id)
                && !held(connection, &person, &id, None)?
            {
                connection.execute("DELETE FROM group_facts WHERE id = ?1", [&id])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Answers a change that waits for `person`, who wrote the sentence, and gives its group.
    /// `None` when none waits for them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_group_change(
        &self,
        person: PersonId,
        id: NoteId,
        accept: bool,
    ) -> Result<Option<ConversationId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT conversation_id, changed_to FROM group_facts
                WHERE id = ?1 AND person_id = ?2 AND changed_by IS NOT NULL";
            let waiting: Option<(ConversationId, Option<String>)> = connection
                .query_row(sql, params![id, person], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?;
            let Some((conversation_id, to)) = waiting else {
                return Ok(None);
            };
            if accept && to.is_none() {
                connection.execute("DELETE FROM group_facts WHERE id = ?1", [&id])?;
            } else {
                let sql = "UPDATE group_facts SET text = coalesce(?2, text), changed_by = NULL,
                    changed_to = NULL WHERE id = ?1";
                connection.execute(sql, params![id, to.filter(|_| accept)])?;
            }
            Ok(Some(conversation_id))
        };
        self.writer.write(change).await
    }
}

/// Keeps a change for who wrote the sentence to say, when it is another who makes it. Says
/// whether it was kept to wait. A writer who left has nobody to ask.
fn held(
    connection: &Connection,
    person: &PersonId,
    id: &NoteId,
    to: Option<&str>,
) -> rusqlite::Result<bool> {
    let sql = "UPDATE group_facts SET changed_by = ?2, changed_to = ?3
        WHERE id = ?1 AND person_id <> ?2 AND EXISTS
            (SELECT 1 FROM people p WHERE p.id = group_facts.person_id AND p.removed_at IS NULL)";
    Ok(connection.execute(sql, params![id, person, to])? > 0)
}

/// What a group knows, the oldest first.
pub(crate) fn read(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Vec<GroupFact>> {
    let sql = "SELECT id, text, changed_by IS NOT NULL FROM group_facts
        WHERE conversation_id = ?1 ORDER BY at, id";
    connection
        .prepare_cached(sql)?
        .query_map([conversation_id], |row| {
            Ok(GroupFact {
                id: row.get(0)?,
                text: row.get(1)?,
                waiting: row.get(2)?,
            })
        })?
        .collect()
}
