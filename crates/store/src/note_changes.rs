//! A change that one person made to a memory another wrote, which everybody has: it waits for the
//! yes of who wrote it.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{NoteId, PersonId, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteChange {
    pub id: NoteId,
    /// What it says now.
    pub before: String,
    /// What it would say. Absent when it would be taken away.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Who asked for the change.
    pub by: PersonId,
}

impl Store {
    /// The changes waiting for `person`, and those they asked of others, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn note_changes(&self, person: PersonId) -> Result<Vec<NoteChange>, StoreError> {
        let mask = self.mask();
        let mut changes = self
            .read(move |connection| {
                // Of a memory everybody has, and of what a group knows.
                let sql = "SELECT c.note_id, n.text, c.text, c.by_person, c.at
                    FROM note_changes c JOIN memory_notes n ON n.id = c.note_id
                    WHERE n.owner IS NULL AND ?1 IN (n.by_person, c.by_person)
                    UNION ALL
                    SELECT id, text, changed_to, changed_by, at FROM group_facts
                    WHERE changed_by IS NOT NULL AND ?1 IN (person_id, changed_by)
                    ORDER BY 5";
                let changes = connection
                    .prepare_cached(sql)?
                    .query_map([person], |row| {
                        Ok(NoteChange {
                            id: row.get(0)?,
                            before: row.get(1)?,
                            after: row.get(2)?,
                            by: row.get(3)?,
                        })
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(changes)
            })
            .await?;
        for change in &mut changes {
            mask.hide(&mut change.before);
            if let Some(after) = &mut change.after {
                mask.hide(after);
            }
        }
        Ok(changes)
    }

    /// Takes a waiting change to be answered, which only who wrote the memory may: what it would
    /// say, or `None` inside to take the memory away. `None` when nothing waits for them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_note_change(
        &self,
        person: PersonId,
        id: NoteId,
    ) -> Result<Option<Option<String>>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM note_changes WHERE note_id = ?1 AND EXISTS
                (SELECT 1 FROM memory_notes WHERE id = ?1 AND by_person = ?2)
                RETURNING text";
            Ok(connection
                .query_row(sql, params![id, person], |row| row.get(0))
                .optional()?)
        };
        self.writer.write(change).await
    }
}

/// Keeps a change for who wrote the memory to say, when everybody has it and it is another who
/// makes it. Says whether it was kept to wait.
pub(crate) fn held(
    connection: &Connection,
    sight: Option<&PersonId>,
    id: &NoteId,
    text: Option<&str>,
) -> rusqlite::Result<bool> {
    let Some(person) = sight else {
        return Ok(false);
    };
    // A writer who left has nobody to ask.
    let sql = "INSERT INTO note_changes (note_id, by_person, text, at)
        SELECT n.id, ?2, ?3, CAST(unixepoch('subsec') * 1000 AS INTEGER) FROM memory_notes n
        JOIN people p ON p.id = n.by_person AND p.removed_at IS NULL
        WHERE n.id = ?1 AND n.owner IS NULL AND n.by_person <> ?2
        ON CONFLICT (note_id) DO UPDATE SET by_person = ?2, text = ?3, at = excluded.at";
    Ok(connection.execute(sql, params![id, person, text])? > 0)
}
