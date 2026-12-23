//! The files the person keeps: each tied to its thing of kind `document`, whose removal takes the
//! file and the text with it.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AttachmentKind, ItemId, Sight, Store, StoreError,
    fuzzy::{self, Vocabulary},
    items::SEEN,
    search::{AROUND, END, MOST, START, parts},
};

/// A file kept.
#[derive(Debug, Clone, PartialEq, Eq)]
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
                "SELECT d.name, d.extension, d.kind, d.bytes FROM documents d
                JOIN items i ON i.id = d.item_id WHERE d.item_id = ?2 AND {SEEN}"
            );
            connection
                .prepare_cached(&sql)?
                .query_row(params![sight, item_id], |row| {
                    Ok(Document {
                        item_id: item_id.clone(),
                        name: row.get(0)?,
                        extension: row.get(1)?,
                        kind: row.get(2)?,
                        bytes: row.get(3)?,
                    })
                })
                .optional()?
                .ok_or(StoreError::NotFound("document"))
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
