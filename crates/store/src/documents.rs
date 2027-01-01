//! The files the person keeps: each tied to its thing of kind `document`, whose removal takes the
//! file and the text with it, once it can no longer be undone.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AttachmentKind, ItemId, PersonId, Sight, Store, StoreError,
    access::{SEEN, lent},
    fuzzy::{self, Vocabulary},
    search::{AROUND, END, MOST, START, parts},
};

/// What the document of a removed thing is tied to while the removal can still be undone.
const ASIDE: &str = "removed:";

/// A document somebody handed in for a task that `?1` reads: handing it in is showing it to them.
const HANDED_IN: &str = "EXISTS (SELECT 1 FROM deliveries v JOIN items t ON t.id = v.item,
        json_each(v.files) f
    WHERE json_extract(f.value, '$.id') = d.item_id AND NOT json_extract(f.value, '$.attachment')
        AND (t.owner IS NULL OR t.owner = ?1 OR EXISTS (
            SELECT 1 FROM item_people p WHERE p.item = t.id AND p.who = ?1)))";

/// A file kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub item_id: ItemId,
    /// As the person typed it. It is shown, and never used as a path.
    pub name: String,
    /// The extension of the copy kept.
    pub extension: String,
    pub kind: AttachmentKind,
    pub bytes: i64,
}

impl Document {
    /// What its bytes are called in the folder of documents.
    #[must_use]
    pub fn file_name(item_id: &ItemId, extension: &str) -> String {
        format!("{item_id}.{extension}")
    }
}

/// A document found by a search, with the piece of its text that matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentFound {
    pub item_id: ItemId,
    pub title: String,
    pub at: i64,
    pub piece: String,
}

impl Store {
    /// Keeps a document of a thing that exists.
    ///
    /// # Errors
    ///
    /// Fails when the thing already has one.
    pub async fn keep_document(
        &self,
        document: Document,
        text: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO documents (item_id, name, extension, kind, bytes, text, at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
            connection.execute(
                sql,
                params![
                    document.item_id,
                    document.name,
                    document.extension,
                    document.kind,
                    document.bytes,
                    text,
                    at
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The document of a thing the person sees.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no document with this id.
    pub async fn document(&self, sight: Sight, item_id: ItemId) -> Result<Document, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT d.item_id, d.name, d.extension, d.kind, d.bytes FROM documents d
                JOIN items i ON i.id = d.item_id WHERE d.item_id = ?2 AND ({SEEN} OR {HANDED_IN})"
            );
            connection
                .prepare_cached(&sql)?
                .query_row(params![sight, item_id], read_document)
                .optional()?
                .ok_or(StoreError::NotFound("document"))
        })
        .await
    }

    /// A document shared with a person, of a thing they do not see.
    ///
    /// # Errors
    ///
    /// Fails when nobody shared a document with this id with them.
    pub async fn lent_document(
        &self,
        person: PersonId,
        item_id: ItemId,
    ) -> Result<Document, StoreError> {
        self.read(move |connection| {
            let shared = lent(connection, &person)?
                .keys()
                .any(|file| file.as_str() == item_id.as_str());
            if !shared {
                return Err(StoreError::NotFound("document"));
            }
            let sql = "SELECT d.item_id, d.name, d.extension, d.kind, d.bytes FROM documents d
                WHERE d.item_id = ?1";
            connection
                .prepare_cached(sql)?
                .query_row([&item_id], read_document)
                .optional()?
                .ok_or(StoreError::NotFound("document"))
        })
        .await
    }

    /// The text taken from the document of a thing the person sees, empty when none was.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn document_text(&self, sight: Sight, item_id: ItemId) -> Result<String, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT d.text FROM documents d JOIN items i ON i.id = d.item_id
                WHERE {SEEN} AND d.item_id = ?2"
            );
            let text = connection
                .prepare_cached(&sql)?
                .query_row(params![sight, item_id], |row| row.get(0))
                .optional()?;
            Ok(text.unwrap_or_default())
        })
        .await
    }

    /// The documents of the things the person sees.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn documents(&self, sight: Sight) -> Result<Vec<Document>, StoreError> {
        self.read(move |connection| {
            let documents = connection
                .prepare_cached(&listed())?
                .query_map(params![sight], read_document)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(documents)
        })
        .await
    }

    /// The documents the person sees with all the words of `text` in their name or text.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_documents(
        &self,
        sight: Sight,
        text: &str,
    ) -> Result<Vec<DocumentFound>, StoreError> {
        let text = text.to_owned();
        self.read(move |connection| {
            let sql = format!(
                "SELECT d.item_id, i.title, d.at,
                    snippet(document_words, -1, ?3, ?4, '…', ?5)
                FROM document_words CROSS JOIN documents d ON d.seq = document_words.rowid
                CROSS JOIN items i ON i.id = d.item_id
                WHERE document_words MATCH ?2 AND {SEEN}
                ORDER BY document_words.rowid DESC LIMIT ?6"
            );
            let mut statement = connection.prepare_cached(&sql)?;
            let run = |wanted: &str| {
                let parameters = params![
                    sight,
                    wanted,
                    START.to_string(),
                    END.to_string(),
                    AROUND,
                    MOST
                ];
                statement
                    .query_map(parameters, |row| {
                        let (before, matched, after) = parts(&row.get::<_, String>(3)?);
                        Ok(DocumentFound {
                            item_id: row.get(0)?,
                            title: row.get(1)?,
                            at: row.get(2)?,
                            piece: format!("{before}{matched}{after}"),
                        })
                    })?
                    .collect()
            };
            fuzzy::tolerant(
                connection,
                Vocabulary::Documents,
                &text,
                run,
                |one, other| one.item_id == other.item_id,
            )
        })
        .await
    }

    /// The names of the files of documents removed, which are still to be deleted.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn documents_gone(&self) -> Result<Vec<(ItemId, String)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT item_id, extension FROM documents_gone";
            let gone = connection
                .prepare_cached(sql)?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(gone)
        })
        .await
    }

    /// Notes that these files were deleted.
    pub fn documents_deleted(&self, ids: Vec<ItemId>) {
        self.writer.write_later(move |connection| {
            for id in ids {
                connection.execute("DELETE FROM documents_gone WHERE item_id = ?1", [id])?;
            }
            Ok(())
        });
    }
}

/// The documents of the things `?1` sees.
fn listed() -> String {
    format!(
        "SELECT d.item_id, d.name, d.extension, d.kind, d.bytes FROM documents d
        JOIN items i ON i.id = d.item_id WHERE {SEEN}"
    )
}

fn read_document(row: &Row<'_>) -> rusqlite::Result<Document> {
    Ok(Document {
        item_id: row.get(0)?,
        name: row.get(1)?,
        extension: row.get(2)?,
        kind: row.get(3)?,
        bytes: row.get(4)?,
    })
}

/// Keeps the document of a thing about to be removed out of the way of its removal.
pub(crate) fn set_aside(connection: &Connection, id: &ItemId) -> rusqlite::Result<()> {
    let sql = "UPDATE documents SET item_id = ?2 || item_id WHERE item_id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![id, ASIDE])?;
    Ok(())
}

/// Ties a document set aside to its thing again.
pub(crate) fn take_back(connection: &Connection, id: &ItemId) -> rusqlite::Result<()> {
    let sql = "UPDATE documents SET item_id = ?1 WHERE item_id = ?2 || ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![id, ASIDE])?;
    Ok(())
}

/// Lets go of the documents set aside whose removal can no longer be undone.
pub(crate) fn drop_forgotten(connection: &Connection) -> rusqlite::Result<()> {
    // A range of the unique index, which holds nothing most of the time. `;` follows `:`.
    let sql = "SELECT substr(item_id, length(?1) + 1) FROM documents
        WHERE item_id >= ?1 AND item_id < 'removed;' AND NOT EXISTS (
            SELECT 1 FROM item_changes WHERE item = substr(documents.item_id, length(?1) + 1))";
    let forgotten = connection
        .prepare_cached(sql)?
        .query_map([ASIDE], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<ItemId>>>()?;
    for id in forgotten {
        take_back(connection, &id)?;
        // Which notes the file, for it to be deleted.
        connection
            .prepare_cached("DELETE FROM documents WHERE item_id = ?1")?
            .execute([&id])?;
    }
    Ok(())
}
