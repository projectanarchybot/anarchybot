//! What the app of the files reads and writes: the files of the conversations and the documents as
//! one list, the folders of a person over them, and every change to their content.
//!
//! Every read takes who is looking. A file of a conversation is of whoever reaches the
//! conversation; one that keeps nothing is listed to nobody, and a document is of its owner.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AgentId, AttachmentKind, ConversationId, FileId, FolderId, PersonId, Sight, Store, StoreError,
    access::{SEEN, seen},
    binned::{self, Gone},
    search,
};

/// What a list shows at most.
const MOST_LISTED: usize = 2_000;
/// Changes of one file shown and kept.
const MOST_CHANGES: u32 = 200;
/// Folders of one person.
const MOST_FOLDERS: u32 = 200;
/// Folders inside folders.
const DEEPEST_FOLDER: usize = 8;

/// A file as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfFile {
    pub id: FileId,
    /// As it was given, with its ending.
    pub name: String,
    pub extension: String,
    pub kind: AttachmentKind,
    pub bytes: i64,
    /// When it was last changed, or given.
    pub at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<u32>,
    /// The conversation it is in. Absent for a document.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    /// The bot that made or changed it, or the one of its conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    /// A bot made it.
    pub made: bool,
    /// Who changed it since it arrived.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_by: Option<ChangedBy>,
    /// The folder the person put it in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedBy {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfFolder {
    pub id: FolderId,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<FolderId>,
    /// The files directly in it.
    pub count: u32,
}

/// The folders of a person and the files they asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileList {
    pub folders: Vec<ShelfFolder>,
    /// All the files the person sees, whatever was asked.
    pub total: u32,
    pub files: Vec<ShelfFile>,
}

/// Which files of the list to give.
#[derive(Debug, Clone, Default)]
pub struct FilesAsked {
    pub folder: Option<FolderId>,
    /// Words of the name or of the text, in every folder.
    pub search: Option<String>,
}

/// One change to the content of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfChange {
    pub seq: i64,
    pub at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentId>,
    pub tab: u32,
    /// Absent for the whole text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell: Option<String>,
    pub before: String,
    pub after: String,
}

/// What a change says of itself as it is written.
#[derive(Debug, Clone)]
pub struct NewChange {
    pub file_id: FileId,
    pub person: Option<PersonId>,
    pub agent: Option<AgentId>,
    pub tab: u32,
    pub cell: Option<String>,
    pub before: String,
    pub after: String,
}

/// Where the bytes of a file are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub id: FileId,
    pub name: String,
    pub extension: String,
    pub kind: AttachmentKind,
    /// Absent for a document.
    pub conversation_id: Option<ConversationId>,
    /// A file a bot made keeps what is read of it beside it.
    pub made: bool,
}

/// The files of the conversations `?1` reaches that are kept, and of none that keeps nothing.
fn of_conversations() -> String {
    format!(
        "SELECT a.id, a.name, a.extension, a.kind, a.bytes, a.at, a.pages,
        a.conversation_id, a.made IS NOT NULL,
        coalesce(
            (SELECT m.agent_id FROM messages m WHERE m.id = a.made ->> 'message'),
            (SELECT m.agent_id FROM messages m WHERE m.conversation_id = a.conversation_id
                AND m.agent_id IS NOT NULL ORDER BY m.seq DESC LIMIT 1))
    FROM attachments a JOIN conversations c ON c.id = a.conversation_id
    WHERE c.removed_at IS NULL AND c.unkept_of IS NULL AND a.said_in IS NULL AND {}",
        seen("c", 1)
    )
}

/// The documents of the things `?1` sees that are not copies of a file still listed.
fn of_documents() -> String {
    format!(
        "SELECT d.item_id, d.name, d.extension, d.kind, d.bytes, d.at, NULL, NULL, 0, NULL
        FROM documents d JOIN items i ON i.id = d.item_id WHERE {SEEN}
        AND NOT EXISTS (SELECT 1 FROM shelf_copies s JOIN attachments a ON a.id = s.file_id
            JOIN conversations c ON c.id = a.conversation_id
            WHERE s.item_id = d.item_id AND c.removed_at IS NULL AND c.unkept_of IS NULL
                AND {})",
        seen("c", 2)
    )
}

fn read_file(row: &Row<'_>) -> rusqlite::Result<ShelfFile> {
    Ok(ShelfFile {
        id: row.get(0)?,
        name: row.get(1)?,
        extension: row.get(2)?,
        kind: row.get(3)?,
        bytes: row.get(4)?,
        at: row.get(5)?,
        pages: row.get(6)?,
        conversation_id: row.get(7)?,
        made: row.get(8)?,
        agent_id: row.get(9)?,
        changed_by: None,
        folder: None,
    })
}

/// Every file `sight` reaches, newest first, with the folder `person` put it in.
fn listed(
    connection: &Connection,
    person: &PersonId,
    sight: &Sight,
) -> Result<Vec<ShelfFile>, StoreError> {
    let mut files: Vec<ShelfFile> = connection
        .prepare_cached(&of_conversations())?
        .query_map([person], read_file)?
        .collect::<rusqlite::Result<_>>()?;
    let documents = connection
        .prepare_cached(&of_documents())?
        .query_map(params![sight, person], read_file)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    files.extend(documents);

    let mut places: HashMap<FileId, FolderId> = connection
        .prepare_cached("SELECT file_id, folder_id FROM shelf_places WHERE person_id = ?1")?
        .query_map([person], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    // The latest of each file, and the latest bot that changed it.
    let sql = "SELECT s.file_id, s.at, s.person_id,
            (SELECT agent_id FROM shelf_changes b WHERE b.file_id = s.file_id
                AND b.agent_id IS NOT NULL ORDER BY b.seq DESC LIMIT 1)
        FROM shelf_changes s
        WHERE s.seq IN (SELECT max(seq) FROM shelf_changes GROUP BY file_id)";
    let mut changes: HashMap<FileId, (i64, ChangedBy)> = connection
        .prepare_cached(sql)?
        .query_map([], |row| {
            let by = ChangedBy {
                person: row.get(2)?,
                agent: row.get(3)?,
            };
            Ok((row.get(0)?, (row.get(1)?, by)))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for file in &mut files {
        file.folder = places.remove(&file.id);
        if let Some((at, by)) = changes.remove(&file.id) {
            file.at = at;
            file.agent_id = by.agent.clone().or_else(|| file.agent_id.take());
            file.changed_by = Some(by);
        }
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.at));
    Ok(files)
}

/// The files with all the words of `text` in their name or text.
fn found(connection: &Connection, text: &str) -> Result<HashSet<FileId>, StoreError> {
    let Some(wanted) = search::query(text) else {
        return Ok(HashSet::new());
    };
    let sql = "SELECT file_id FROM shelf_words WHERE shelf_words MATCH ?1
        UNION SELECT d.item_id FROM document_words JOIN documents d ON d.seq = document_words.rowid
        WHERE document_words MATCH ?1";
    let found = connection
        .prepare_cached(sql)?
        .query_map([wanted], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(found)
}

fn folders(connection: &Connection, person: &PersonId) -> rusqlite::Result<Vec<ShelfFolder>> {
    connection
        .prepare_cached(
            "SELECT id, name, parent FROM shelf_folders WHERE person_id = ?1 ORDER BY at, rowid",
        )?
        .query_map([person], |row| {
            Ok(ShelfFolder {
                id: row.get(0)?,
                name: row.get(1)?,
                parent: row.get(2)?,
                count: 0,
            })
        })?
        .collect()
}

/// The folder and the ones above it, up to the top. A folder of another person is none.
fn above(folders: &[ShelfFolder], id: &FolderId) -> Vec<FolderId> {
    let mut path = Vec::new();
    let mut next = Some(id);
    while let Some(folder) = next.and_then(|id| folders.iter().find(|one| &one.id == id)) {
        if path.contains(&folder.id) {
            break;
        }
        path.push(folder.id.clone());
        next = folder.parent.as_ref();
    }
    path
}

fn missing() -> StoreError {
    StoreError::NotFound("folder")
}

/// Refuses a parent that is not the person's, that is the folder itself or inside it, or that
/// would nest too deep.
fn allowed_parent(
    folders: &[ShelfFolder],
    id: &FolderId,
    parent: &FolderId,
) -> Result<(), StoreError> {
    let path = above(folders, parent);
    if path.is_empty() {
        return Err(missing());
    }
    if path.contains(id) {
        return Err(StoreError::Refused(
            "a folder cannot go inside itself".to_owned(),
        ));
    }
    if path.len() >= DEEPEST_FOLDER {
        return Err(StoreError::NoRoom("folders inside folders"));
    }
    Ok(())
}

const CHANGE_COLUMNS: &str = "seq, at, person_id, agent_id, tab, cell, before, after";

fn read_change(row: &Row<'_>) -> rusqlite::Result<ShelfChange> {
    Ok(ShelfChange {
        seq: row.get(0)?,
        at: row.get(1)?,
        person: row.get(2)?,
        agent: row.get(3)?,
        tab: row.get(4)?,
        cell: row.get(5)?,
        before: row.get(6)?,
        after: row.get(7)?,
    })
}

impl Store {
    /// The folders of a person and the files asked for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn shelf(
        &self,
        person: PersonId,
        sight: Sight,
        asked: FilesAsked,
    ) -> Result<FileList, StoreError> {
        self.read(move |connection| {
            let mut files = listed(connection, &person, &sight)?;
            let total = u32::try_from(files.len()).unwrap_or(u32::MAX);
            let mut folders = folders(connection, &person)?;
            for folder in &mut folders {
                let inside = files
                    .iter()
                    .filter(|file| file.folder.as_ref() == Some(&folder.id));
                folder.count = u32::try_from(inside.count()).unwrap_or(u32::MAX);
            }
            if let Some(text) = asked.search.as_deref() {
                let found = found(connection, text)?;
                files.retain(|file| found.contains(&file.id));
            } else if let Some(folder) = &asked.folder {
                files.retain(|file| file.folder.as_ref() == Some(folder));
            }
            files.truncate(MOST_LISTED);
            Ok(FileList {
                folders,
                total,
                files,
            })
        })
        .await
    }

    /// Where a file the person sees is.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such file.
    pub async fn shelf_file(&self, sight: Sight, id: FileId) -> Result<Kept, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT a.name, a.extension, a.kind, a.conversation_id, a.made IS NOT NULL
                FROM attachments a WHERE a.id = ?1";
            let read = |row: &Row<'_>| {
                Ok(Kept {
                    id: id.clone(),
                    name: row.get(0)?,
                    extension: row.get(1)?,
                    kind: row.get(2)?,
                    conversation_id: row.get(3)?,
                    made: row.get(4)?,
                })
            };
            if let Some(kept) = connection
                .prepare_cached(sql)?
                .query_row([&id], read)
                .optional()?
            {
                return Ok(kept);
            }
            let sql = format!(
                "SELECT d.name, d.extension, d.kind, NULL, 0 FROM documents d
                JOIN items i ON i.id = d.item_id WHERE {SEEN} AND d.item_id = ?2"
            );
            connection
                .prepare_cached(&sql)?
                .query_row(params![sight, id], read)
                .optional()?
                .ok_or(StoreError::NotFound("file"))
        })
        .await
    }

    /// Makes a folder of a person, or renames and moves one.
    ///
    /// # Errors
    ///
    /// Fails when the folder or its parent is not the person's, or there are too many.
    pub async fn put_shelf_folder(
        &self,
        person: PersonId,
        id: FolderId,
        name: String,
        parent: Option<FolderId>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let all = folders(connection, &person)?;
            if let Some(parent) = &parent {
                allowed_parent(&all, &id, parent)?;
            }
            if all.iter().any(|one| one.id == id) {
                let sql = "UPDATE shelf_folders SET name = ?2, parent = ?3 WHERE id = ?1";
                connection.execute(sql, params![id, name, parent])?;
                return Ok(());
            }
            if all.len() >= MOST_FOLDERS as usize {
                return Err(StoreError::NoRoom("folders"));
            }
            let sql = "INSERT INTO shelf_folders (id, person_id, name, parent, at)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            // One of another person with this id is refused by the key.
            connection
                .execute(sql, params![id, person, name, parent, at])
                .map_err(|_| missing())?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Removes a folder of a person with the ones inside it. The files stay.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_shelf_folder(
        &self,
        person: PersonId,
        id: FolderId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            binned::keeping(connection, Gone::Folder(&id), &person, |connection| {
                let sql = "DELETE FROM shelf_folders WHERE id = ?1 AND person_id = ?2";
                connection.execute(sql, params![id, person])?;
                Ok(())
            })
        };
        self.writer.write(change).await
    }

    /// Puts a file in a folder of a person, or in none. The file itself does not move.
    ///
    /// # Errors
    ///
    /// Fails when the folder is not the person's.
    pub async fn place_file(
        &self,
        person: PersonId,
        file_id: FileId,
        folder: Option<FolderId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Some(folder) = folder else {
                let sql = "DELETE FROM shelf_places WHERE person_id = ?1 AND file_id = ?2";
                connection.execute(sql, params![person, file_id])?;
                return Ok(());
            };
            if !folders(connection, &person)?
                .iter()
                .any(|one| one.id == folder)
            {
                return Err(missing());
            }
            let sql = "INSERT OR REPLACE INTO shelf_places (person_id, file_id, folder_id)
                VALUES (?1, ?2, ?3)";
            connection.execute(sql, params![person, file_id, folder])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Writes a change to the content of a file, with its new size and, when its words are known,
    /// those.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn record_change(
        &self,
        change: NewChange,
        bytes: i64,
        words: Option<String>,
        at: i64,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let sql = "INSERT INTO shelf_changes
                (file_id, at, person_id, agent_id, tab, cell, before, after)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
            connection.prepare_cached(sql)?.execute(params![
                change.file_id,
                at,
                change.person,
                change.agent,
                change.tab,
                change.cell,
                change.before,
                change.after
            ])?;
            let sql = "DELETE FROM shelf_changes WHERE file_id = ?1 AND seq NOT IN
                (SELECT seq FROM shelf_changes WHERE file_id = ?1 ORDER BY seq DESC LIMIT ?2)";
            connection.execute(sql, params![change.file_id, MOST_CHANGES])?;
            resized(connection, &change.file_id, bytes, words.as_deref())
        };
        self.writer.write(write).await
    }

    /// Notes that the file of a change was put back: the change is no longer undone again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn record_undone(
        &self,
        file_id: FileId,
        seq: i64,
        bytes: i64,
        words: Option<String>,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let sql = "UPDATE shelf_changes SET undone = 1 WHERE seq = ?1 AND file_id = ?2";
            connection.execute(sql, params![seq, file_id])?;
            resized(connection, &file_id, bytes, words.as_deref())
        };
        self.writer.write(write).await
    }

    /// The changes to a file, newest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn shelf_changes(&self, file_id: FileId) -> Result<Vec<ShelfChange>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {CHANGE_COLUMNS} FROM shelf_changes WHERE file_id = ?1 AND undone = 0
                ORDER BY seq DESC"
            );
            let changes = connection
                .prepare_cached(&sql)?
                .query_map([file_id], read_change)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(changes)
        })
        .await
    }

    /// Keeps the words taken out of a file, so that it is found by them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn index_file(&self, file_id: FileId, text: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE shelf_words SET text = ?2 WHERE file_id = ?1";
            connection.execute(sql, params![file_id, text])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes that a document is a copy of a file of a conversation.
    pub fn record_copy(&self, item_id: String, file_id: String) {
        self.writer.write_later(move |connection| {
            let sql = "INSERT OR REPLACE INTO shelf_copies (item_id, file_id) VALUES (?1, ?2)";
            connection.execute(sql, params![item_id, file_id])?;
            Ok(())
        });
    }
}

fn resized(
    connection: &Connection,
    file_id: &FileId,
    bytes: i64,
    words: Option<&str>,
) -> Result<(), StoreError> {
    for sql in [
        "UPDATE attachments SET bytes = ?2 WHERE id = ?1",
        "UPDATE documents SET bytes = ?2 WHERE item_id = ?1",
    ] {
        connection
            .prepare_cached(sql)?
            .execute(params![file_id, bytes])?;
    }
    if let Some(words) = words {
        let sql = "UPDATE shelf_words SET text = ?2 WHERE file_id = ?1";
        let known = connection.execute(sql, params![file_id, words])?;
        if known == 0 {
            // A document has no line of its own until it is changed.
            let sql = "INSERT INTO shelf_words (file_id, name, text)
                SELECT item_id, name, ?2 FROM documents WHERE item_id = ?1";
            connection.execute(sql, params![file_id, words])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn folder(id: &str, parent: Option<&str>) -> Result<ShelfFolder> {
        Ok(ShelfFolder {
            id: id.parse()?,
            name: id.to_owned(),
            parent: parent.map(str::parse).transpose()?,
            count: 0,
        })
    }

    #[test]
    fn a_folder_never_goes_inside_itself() -> Result<()> {
        let all = [
            folder("a", None)?,
            folder("b", Some("a"))?,
            folder("c", Some("b"))?,
        ];
        let id = |text: &str| text.parse::<FolderId>().context("id");

        for parent in ["a", "b", "c"] {
            assert!(allowed_parent(&all, &id("a")?, &id(parent)?).is_err());
        }
        assert!(allowed_parent(&all, &id("c")?, &id("a")?).is_ok());
        assert!(allowed_parent(&all, &id("c")?, &id("other")?).is_err());
        Ok(())
    }
}
