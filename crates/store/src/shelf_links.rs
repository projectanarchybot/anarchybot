//! The link to a file or a folder, for who has no account. It is found by the hash of its token;
//! the token itself is kept sealed, so that the same address can be copied again.
//!
//! What a link gives is read each time it is used, of what its maker still has to give.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    ConversationId, FileId, PersonId, Sealed, Sight, Store, StoreError,
    access::holds,
    shelf_sharing::{Thing, gives, named, reached},
};

/// What one link gives, at most.
const MOST_LINKED: u32 = 500;

/// A link as it is kept, for who made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptLink {
    pub id: String,
    pub token: Sealed,
    /// Absent for one that does not end.
    pub until: Option<i64>,
    pub password: bool,
    /// Times it was opened, and when last.
    pub opened: u32,
    pub opened_at: Option<i64>,
}

/// A link to make, or to change. The id and the token are of a new one: one that is there keeps
/// its own.
#[derive(Debug, Clone)]
pub struct NewLink {
    pub id: String,
    pub hash: String,
    pub token: Sealed,
    /// Absent for one that does not end.
    pub until: Option<i64>,
    /// Whether `until` takes the place of that of a link that is there.
    pub days_changed: bool,
    /// Salt and hash of a new password, with no hash to take it away. Absent to leave it.
    pub password: Option<(String, Option<String>)>,
}

/// One file a link gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedFile {
    pub id: FileId,
    pub name: String,
    pub extension: String,
    pub bytes: i64,
    /// Absent for a document.
    pub conversation_id: Option<ConversationId>,
}

/// What a link that is still good opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkOpened {
    pub title: String,
    pub salt: String,
    pub password: Option<String>,
    pub files: Vec<LinkedFile>,
}

/// Whether a person makes the link of a thing: what is theirs to give, and a common folder.
fn links(
    connection: &Connection,
    person: &PersonId,
    sight: &Sight,
    thing: &Thing,
) -> Result<(), StoreError> {
    reached(connection, person, sight, thing)?;
    let common = "SELECT EXISTS (SELECT 1 FROM shelf_folders
        WHERE id = ?1 AND project_id IS NOT NULL)";
    if gives(connection, person, thing)?
        || (thing.folder
            && connection
                .prepare_cached(common)?
                .query_row([&thing.id], |row| row.get(0))?)
    {
        return Ok(());
    }
    Err(StoreError::Refused(
        "only what is yours is sent by a link".to_owned(),
    ))
}

fn kept(
    connection: &Connection,
    person: &PersonId,
    thing: &Thing,
) -> rusqlite::Result<Option<KeptLink>> {
    let read = |row: &Row<'_>| {
        Ok(KeptLink {
            id: row.get(0)?,
            token: Sealed {
                nonce: row.get(1)?,
                value: row.get(2)?,
                tail: String::new(),
            },
            until: row.get(3)?,
            password: row.get(4)?,
            opened: row.get(5)?,
            opened_at: row.get(6)?,
        })
    };
    connection
        .prepare_cached(
            "SELECT id, token_nonce, token_sealed, until, password IS NOT NULL, opened, opened_at
                FROM shelf_links WHERE person_id = ?1 AND thing_id = ?2",
        )?
        .query_row(params![person, thing.id], read)
        .optional()
}

/// The files a link of `person` gives now: the file, or what the folder holds at any depth, of
/// what they have to give.
fn linked_files(
    connection: &Connection,
    person: &PersonId,
    thing: &Thing,
) -> rusqlite::Result<Vec<LinkedFile>> {
    let ids = if thing.folder {
        format!(
            "WITH RECURSIVE tree(id, giver) AS (
                SELECT id, person_id FROM shelf_folders WHERE id = ?1
                UNION SELECT f.id, t.giver FROM shelf_folders f
                    JOIN tree t ON f.parent = t.id AND f.person_id = t.giver)
            SELECT p.file_id FROM tree t JOIN shelf_places p
                ON p.folder_id = t.id AND p.person_id = t.giver WHERE {}
            UNION SELECT c.file_id FROM common_files c JOIN tree t ON c.folder_id = t.id
                WHERE {} LIMIT ?3",
            holds("p.file_id", "?2"),
            holds("c.file_id", "?2")
        )
    } else {
        format!("SELECT ?1 WHERE {} LIMIT ?3", holds("?1", "?2"))
    };
    let ids = connection
        .prepare_cached(&ids)?
        .query_map(params![thing.id, person, MOST_LINKED], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<FileId>>>()?;
    let mut query = connection.prepare_cached(
        "SELECT name, extension, bytes, conversation_id FROM attachments WHERE id = ?1
        UNION ALL SELECT name, extension, bytes, NULL FROM documents WHERE item_id = ?1",
    )?;
    let mut files = Vec::with_capacity(ids.len());
    for id in ids {
        let file = query.query_row([&id], |row| {
            Ok(LinkedFile {
                id: id.clone(),
                name: row.get(0)?,
                extension: row.get(1)?,
                bytes: row.get(2)?,
                conversation_id: row.get(3)?,
            })
        });
        files.extend(file.optional()?);
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

impl Store {
    /// The link of a thing the person made, when there is one.
    ///
    /// # Errors
    ///
    /// Fails when the thing is not one the person sends by a link.
    pub async fn file_link(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
    ) -> Result<Option<KeptLink>, StoreError> {
        self.read(move |connection| {
            links(connection, &person, &sight, &thing)?;
            Ok(kept(connection, &person, &thing)?)
        })
        .await
    }

    /// Makes the link of a thing, or changes until when and the password of the one there is.
    ///
    /// # Errors
    ///
    /// Fails when the thing is not one the person sends by a link.
    pub async fn put_file_link(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
        link: NewLink,
    ) -> Result<KeptLink, StoreError> {
        let change = move |connection: &Connection| {
            links(connection, &person, &sight, &thing)?;
            let changes = link.password.is_some();
            let (salt, password) = link.password.clone().unwrap_or_default();
            let sql = "INSERT INTO shelf_links (id, person_id, thing_id, folder, token_hash,
                    token_nonce, token_sealed, salt, password, until)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT (person_id, thing_id) DO UPDATE SET
                    until = iif(?12, excluded.until, until),
                    salt = iif(?11, excluded.salt, salt),
                    password = iif(?11, excluded.password, password)";
            connection.execute(
                sql,
                params![
                    link.id,
                    person,
                    thing.id,
                    thing.folder,
                    link.hash.as_bytes(),
                    link.token.nonce,
                    link.token.value,
                    salt,
                    password,
                    link.until,
                    changes,
                    link.days_changed
                ],
            )?;
            kept(connection, &person, &thing)?.ok_or(StoreError::NotFound("link"))
        };
        self.writer.write(change).await
    }

    /// Ends the link a person made of a thing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_file_link(&self, person: PersonId, thing: Thing) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM shelf_links WHERE person_id = ?1 AND thing_id = ?2";
            connection.execute(sql, params![person, thing.id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What the link with this hash opens now.
    ///
    /// # Errors
    ///
    /// Fails as for a link that never was when it ended, is past its date, gives nothing any
    /// more, or its maker is no longer let to send it.
    pub async fn linked(&self, hash: String, now: i64) -> Result<LinkOpened, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT l.person_id, l.thing_id, l.folder, l.salt, l.password
                FROM shelf_links l JOIN people p ON p.id = l.person_id
                WHERE l.token_hash = ?1 AND (l.until IS NULL OR l.until > ?2)
                    AND p.removed_at IS NULL AND p.guest_of IS NULL AND p.role <> 'viewer'";
            let found: Option<(PersonId, Thing, String, Option<String>)> = connection
                .prepare_cached(sql)?
                .query_row(params![hash.as_bytes(), now], |row| {
                    let thing = Thing {
                        id: row.get(1)?,
                        folder: row.get(2)?,
                    };
                    Ok((row.get(0)?, thing, row.get(3)?, row.get(4)?))
                })
                .optional()?;
            let gone = StoreError::NotFound("link");
            let Some((person, thing, salt, password)) = found else {
                return Err(gone);
            };
            let files = linked_files(connection, &person, &thing)?;
            if files.is_empty() {
                return Err(gone);
            }
            let title = named(connection, &thing)?.0;
            Ok(LinkOpened {
                title,
                salt,
                password,
                files,
            })
        })
        .await
    }

    /// Counts one opening of a link.
    pub fn count_opening(&self, hash: String, now: i64) {
        self.writer.write_later(move |connection| {
            let sql = "UPDATE shelf_links SET opened = opened + 1, opened_at = ?2
                WHERE token_hash = ?1";
            connection.execute(sql, params![hash.as_bytes(), now])?;
            Ok(())
        });
    }
}
