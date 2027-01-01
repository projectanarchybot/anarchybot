//! What the app of the files reads and writes: the files of the conversations and the documents as
//! one list, the folders of a person over them, and every change to their content.
//!
//! Every read takes who is looking. A file of a conversation is of whoever reaches the
//! conversation; one that keeps nothing is listed to nobody, and a document is of its owner.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AgentId, AttachmentKind, ConversationId, FileId, FolderId, May, PersonId, ProjectId, Sight,
    Store, StoreError,
    access::{self, SEEN, seen},
    binned::{self, Gone},
    people::guest_of,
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
    /// The shared and common folders it is in, as others keep it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<FolderId>,
    #[serde(flatten)]
    pub marks: Marks,
}

/// What a person keeps of a file or of a folder for themself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Marks {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub favourite: bool,
    /// When they last opened it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<i64>,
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
    /// Whose it is, when another shares it with the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<PersonId>,
    /// The project whose bots all put and take in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub common: Option<ProjectId>,
    #[serde(flatten)]
    pub marks: Marks,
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

/// The files of the conversations `?1` reaches, or lent to them (`?2`, a list of ids), that are
/// kept, and of none that keeps nothing.
fn of_conversations() -> String {
    format!(
        "SELECT a.id, a.name, a.extension, a.kind, a.bytes, a.at, a.pages,
        a.conversation_id, a.made IS NOT NULL,
        coalesce(
            (SELECT m.agent_id FROM messages m WHERE m.id = a.made ->> 'message'),
            (SELECT m.agent_id FROM messages m WHERE m.conversation_id = a.conversation_id
                AND m.agent_id IS NOT NULL ORDER BY m.seq DESC LIMIT 1))
    FROM attachments a JOIN conversations c ON c.id = a.conversation_id
    WHERE c.removed_at IS NULL AND c.unkept_of IS NULL AND a.said_in IS NULL
        AND (a.recorded IS NULL OR a.recorded ->> 'by' = ?1)
        AND ({} OR a.id IN (SELECT value FROM json_each(?2)))",
        seen("c", 1)
    )
}

/// The documents of the things `?1` sees, or lent to the person (`?3`), that are not copies of a
/// file still listed to `?2`.
fn of_documents() -> String {
    format!(
        "SELECT d.item_id, d.name, d.extension, d.kind, d.bytes, d.at, NULL, NULL, 0, NULL
        FROM documents d JOIN items i ON i.id = d.item_id
        WHERE ({SEEN} OR d.item_id IN (SELECT value FROM json_each(?3)))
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
        shared: Vec::new(),
        marks: Marks::default(),
    })
}

/// The shared and common folders each file is in, for a person they are not of.
fn shared_in(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<HashMap<FileId, Vec<FolderId>>> {
    let mut shared: HashMap<FileId, Vec<FolderId>> = HashMap::new();
    if guest_of(connection, person)?.is_some() {
        return Ok(shared);
    }
    let sql = format!(
        "{} SELECT p.file_id, g.folder_id FROM given g JOIN shelf_places p
            ON p.folder_id = g.folder_id AND p.person_id = g.giver WHERE {}
        UNION SELECT c.file_id, c.folder_id FROM common_files c
            JOIN shelf_folders f ON f.id = c.folder_id WHERE f.owner IS NULL OR f.owner = ?1",
        access::given_folders("person_id"),
        access::holds("p.file_id", "g.giver")
    );
    let mut query = connection.prepare_cached(&sql)?;
    let mut rows = query.query([person])?;
    while let Some(row) = rows.next()? {
        shared.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    Ok(shared)
}

/// What a person marked, by the file or the folder.
fn marks(connection: &Connection, person: &PersonId) -> rusqlite::Result<HashMap<String, Marks>> {
    connection
        .prepare_cached(
            "SELECT thing_id, favourite_at IS NOT NULL, opened_at FROM shelf_marks
                WHERE person_id = ?1",
        )?
        .query_map([person], |row| {
            let marks = Marks {
                favourite: row.get(1)?,
                opened_at: row.get(2)?,
            };
            Ok((row.get(0)?, marks))
        })?
        .collect()
}

/// Every file `person` reaches, newest first, with the folder they put it in.
fn listed(
    connection: &Connection,
    person: &PersonId,
    sight: &Sight,
) -> Result<Vec<ShelfFile>, StoreError> {
    let lent: Vec<FileId> = access::lent(connection, person)?.into_keys().collect();
    let lent = serde_json::to_string(&lent).map_err(|_| StoreError::Stopped)?;
    let mut files: Vec<ShelfFile> = connection
        .prepare_cached(&of_conversations())?
        .query_map(params![person, lent], read_file)?
        .collect::<rusqlite::Result<_>>()?;
    let documents = connection
        .prepare_cached(&of_documents())?
        .query_map(params![sight, person, lent], read_file)?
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
    let mut shared = shared_in(connection, person)?;
    let mut marked = marks(connection, person)?;
    for file in &mut files {
        file.folder = places.remove(&file.id);
        file.shared = shared.remove(&file.id).unwrap_or_default();
        file.marks = marked.remove(file.id.as_str()).unwrap_or_default();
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

/// Folders read from a query of `id, name, parent, of, common`.
fn read_folders(
    connection: &Connection,
    sql: &str,
    person: &PersonId,
) -> rusqlite::Result<Vec<ShelfFolder>> {
    connection
        .prepare_cached(sql)?
        .query_map([person], |row| {
            Ok(ShelfFolder {
                id: row.get(0)?,
                name: row.get(1)?,
                parent: row.get(2)?,
                count: 0,
                of: row.get(3)?,
                common: row.get(4)?,
                marks: Marks::default(),
            })
        })?
        .collect()
}

/// The folders a person made, which only they arrange.
fn own_folders(connection: &Connection, person: &PersonId) -> rusqlite::Result<Vec<ShelfFolder>> {
    let sql = "SELECT id, name, parent, NULL, NULL FROM shelf_folders
        WHERE person_id = ?1 AND project_id IS NULL ORDER BY at, rowid";
    read_folders(connection, sql, person)
}

/// The common folders of the projects a person sees.
fn common_folders(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Vec<ShelfFolder>> {
    let sql = "SELECT id, name, NULL, NULL, project_id FROM shelf_folders
        WHERE project_id IS NOT NULL AND (owner IS NULL OR owner = ?1) ORDER BY at, rowid";
    read_folders(connection, sql, person)
}

/// The folders others share with a person, each inside the other as long as both are shared.
fn shared_folders(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Vec<ShelfFolder>> {
    let sql = format!(
        "{} SELECT DISTINCT f.id, f.name,
            iif(f.parent IN (SELECT folder_id FROM given), f.parent, NULL), f.person_id, NULL
            FROM given g JOIN shelf_folders f ON f.id = g.folder_id ORDER BY f.at, f.id",
        access::given_folders("person_id")
    );
    read_folders(connection, &sql, person)
}

/// Every folder a person sees: theirs, those shared with them and the common ones.
pub(crate) fn folders(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Vec<ShelfFolder>> {
    let mut folders = own_folders(connection, person)?;
    // A guest has no folder of the others.
    if guest_of(connection, person)?.is_none() {
        folders.extend(shared_folders(connection, person)?);
        folders.extend(common_folders(connection, person)?);
    }
    Ok(folders)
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
            let marked = marks(connection, &person)?;
            for folder in &mut folders {
                let inside = files.iter().filter(|file| is_in(file, &folder.id));
                folder.count = u32::try_from(inside.count()).unwrap_or(u32::MAX);
                folder.marks = marked.get(folder.id.as_str()).copied().unwrap_or_default();
            }
            if let Some(text) = asked.search.as_deref() {
                let found = found(connection, text)?;
                files.retain(|file| found.contains(&file.id));
            } else if let Some(folder) = &asked.folder {
                files.retain(|file| is_in(file, folder));
            }
            // Past the most shown, what was marked stays: it is listed at the top.
            let mut shown = 0;
            files.retain(|file| {
                shown += 1;
                shown <= MOST_LISTED || file.marks != Marks::default()
            });
            Ok(FileList {
                folders,
                total,
                files,
            })
        })
        .await
    }

    /// Where a file the person sees is, and what they, or a bot acting for them, may do with it.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such file.
    pub async fn shelf_file(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
        agent: Option<AgentId>,
    ) -> Result<(Kept, May), StoreError> {
        self.read(move |connection| {
            let may = access::may_file(connection, &person, &sight, &id, agent.as_ref())?;
            if may == May::Nothing {
                return Err(StoreError::NotFound("file"));
            }
            let sql = "SELECT name, extension, kind, conversation_id, made IS NOT NULL
                    FROM attachments WHERE id = ?1
                UNION ALL
                SELECT name, extension, kind, NULL, 0 FROM documents WHERE item_id = ?1";
            let kept = connection
                .prepare_cached(sql)?
                .query_row([&id], |row| {
                    Ok(Kept {
                        id: id.clone(),
                        name: row.get(0)?,
                        extension: row.get(1)?,
                        kind: row.get(2)?,
                        conversation_id: row.get(3)?,
                        made: row.get(4)?,
                    })
                })
                .optional()?
                .ok_or(StoreError::NotFound("file"))?;
            Ok((kept, may))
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
            let all = own_folders(connection, &person)?;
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

    /// Removes a folder of a person with the ones inside it, or the common folder everybody has.
    /// The files stay.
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
                let sql = "DELETE FROM shelf_folders WHERE id = ?1 AND (person_id = ?2
                    OR (project_id IS NOT NULL AND owner IS NULL AND EXISTS (SELECT 1 FROM people
                        WHERE id = ?2 AND role <> 'viewer' AND guest_of IS NULL)))";
                connection.execute(sql, params![id, person])?;
                Ok(())
            })
        };
        self.writer.write(change).await
    }

    /// Puts a file in a folder of a person, or in none; or into a common folder, which gives it
    /// to everyone who sees that one. The file itself does not move.
    ///
    /// # Errors
    ///
    /// Fails when the folder is neither, or the file is not the person's to give.
    pub async fn place_file(
        &self,
        person: PersonId,
        file_id: FileId,
        folder: Option<FolderId>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Some(folder) = folder else {
                let sql = "DELETE FROM shelf_places WHERE person_id = ?1 AND file_id = ?2";
                connection.execute(sql, params![person, file_id])?;
                return Ok(());
            };
            if !own_folders(connection, &person)?
                .iter()
                .any(|one| one.id == folder)
            {
                return put_common(connection, &person, &file_id, &folder, at);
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
            add_change(connection, &change, at)?;
            resized(connection, &change.file_id, bytes, words.as_deref())
        };
        self.writer.write(write).await
    }

    /// Lists a change the file does not hold yet, such as one that waits for approval.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn list_change(&self, change: NewChange, at: i64) -> Result<(), StoreError> {
        let write = move |connection: &Connection| Ok(add_change(connection, &change, at)?);
        self.writer.write(write).await
    }

    /// Keeps the new size of a file, and its words, for content that was listed as a change
    /// before.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn resize_file(
        &self,
        file_id: FileId,
        bytes: i64,
        words: Option<String>,
    ) -> Result<(), StoreError> {
        let write =
            move |connection: &Connection| resized(connection, &file_id, bytes, words.as_deref());
        self.writer.write(write).await
    }

    /// Lists that a hand is changing a file that is saved piece by piece: once for each stretch of
    /// work, without what was there before, so that nothing is kept twice over. Says whether it
    /// began a new stretch.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn touch_file(
        &self,
        change: NewChange,
        bytes: i64,
        words: String,
        stretch: i64,
        at: i64,
    ) -> Result<bool, StoreError> {
        let write = move |connection: &Connection| {
            let sql = "UPDATE shelf_changes SET at = ?4 WHERE seq =
                    (SELECT max(seq) FROM shelf_changes WHERE file_id = ?1)
                AND person_id IS ?2 AND agent_id IS ?3 AND at > ?5";
            let went_on = connection.prepare_cached(sql)?.execute(params![
                change.file_id,
                change.person,
                change.agent,
                at,
                at - stretch
            ])?;
            if went_on == 0 {
                add_change(connection, &change, at)?;
            }
            resized(connection, &change.file_id, bytes, Some(&words))?;
            Ok(went_on == 0)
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

/// Lists one change of a file, and lets the oldest go.
fn add_change(connection: &Connection, change: &NewChange, at: i64) -> rusqlite::Result<()> {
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
    Ok(())
}

fn is_in(file: &ShelfFile, folder: &FolderId) -> bool {
    file.folder.as_ref() == Some(folder) || file.shared.contains(folder)
}

/// Puts a file into a common folder the person sees, which only takes what is theirs to give.
pub(crate) fn put_common(
    connection: &Connection,
    person: &PersonId,
    file_id: &FileId,
    folder: &FolderId,
    at: i64,
) -> Result<(), StoreError> {
    if !folders(connection, person)?
        .iter()
        .any(|one| &one.id == folder && one.common.is_some())
    {
        return Err(missing());
    }
    let sql = format!("SELECT {}", access::holds("?1", "?2"));
    let holds: bool = connection
        .prepare_cached(&sql)?
        .query_row(params![file_id, person], |row| row.get(0))?;
    if !holds {
        return Err(StoreError::Refused(
            "only what is yours goes into the common folder".to_owned(),
        ));
    }
    let sql = "INSERT OR IGNORE INTO common_files (folder_id, file_id, at) VALUES (?1, ?2, ?3)";
    connection.execute(sql, params![folder, file_id, at])?;
    Ok(())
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
            of: None,
            common: None,
            marks: Marks::default(),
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
