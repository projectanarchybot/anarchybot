//! What a person does with a file or a folder besides reading it: who else sees and changes it,
//! whether it is a favourite, and when they opened it.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, FileId, May, PersonId, Role, Sight, Store, StoreError,
    access::{self, may_bot, may_file, used},
    shelf,
};

/// Who one file or folder is shared with, at most.
const MOST_SHARED: usize = 50;
/// What was opened lately that is remembered of each person.
const MOST_OPENED: u32 = 50;

/// A file, or a folder of the app of files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thing {
    pub id: FileId,
    pub folder: bool,
}

/// What a person keeps of a thing they see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Favourite(bool),
    Opened,
}

/// One person, or one bot, a thing is shared with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shared {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentId>,
    pub changes: bool,
}

/// Someone of the house a thing may be shared with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HousePerson {
    pub id: PersonId,
    pub name: String,
    pub role: Role,
    /// The role with a name they were given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role_name: Option<String>,
}

/// Who sees and who changes a thing, as whoever asks is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSharing {
    pub name: String,
    /// Absent when it is of everybody.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<PersonId>,
    /// Whether whoever asks says who else sees it.
    pub sets: bool,
    /// All of them for who sets it, and their own line for anyone else.
    pub entries: Vec<Shared>,
    /// The folder it is in, when someone of the entries sees it and not the folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wider_than: Option<String>,
    /// Who of the house there is, to be named and chosen.
    pub house: Vec<HousePerson>,
}

fn house(connection: &Connection) -> rusqlite::Result<Vec<HousePerson>> {
    connection
        .prepare_cached(
            "SELECT p.id, p.name, p.role, r.name FROM people p
                LEFT JOIN roles r ON r.id = p.role_id
                WHERE p.removed_at IS NULL AND p.guest_of IS NULL ORDER BY p.name, p.id",
        )?
        .query_map([], |row| {
            Ok(HousePerson {
                id: row.get(0)?,
                name: row.get(1)?,
                role: row.get(2)?,
                role_name: row.get(3)?,
            })
        })?
        .collect()
}

/// Whether a person sees a file or a folder.
fn sees(
    connection: &Connection,
    person: &PersonId,
    sight: &Sight,
    thing: &Thing,
) -> rusqlite::Result<bool> {
    if thing.folder {
        let folders = shelf::folders(connection, person)?;
        return Ok(folders
            .iter()
            .any(|one| one.id.as_str() == thing.id.as_str()));
    }
    Ok(may_file(connection, person, sight, &thing.id, None)? != May::Nothing)
}

/// Fails for a thing the person does not see, as for one that never was.
pub(crate) fn reached(
    connection: &Connection,
    person: &PersonId,
    sight: &Sight,
    thing: &Thing,
) -> Result<(), StoreError> {
    if sees(connection, person, sight, thing)? {
        Ok(())
    } else {
        Err(StoreError::NotFound("file"))
    }
}

/// Whether a thing is theirs to give to others: a file that is theirs or everybody's, or a
/// folder they made.
pub(crate) fn gives(
    connection: &Connection,
    person: &PersonId,
    thing: &Thing,
) -> rusqlite::Result<bool> {
    let sql = if thing.folder {
        "SELECT EXISTS (SELECT 1 FROM shelf_folders
            WHERE id = ?1 AND person_id = ?2 AND project_id IS NULL)"
            .to_owned()
    } else {
        format!("SELECT {}", access::holds("?1", "?2"))
    };
    connection
        .prepare_cached(&sql)?
        .query_row(params![thing.id, person], |row| row.get(0))
}

/// The name of a thing, and whose it is.
pub(crate) fn named(
    connection: &Connection,
    thing: &Thing,
) -> Result<(String, Option<PersonId>), StoreError> {
    let sql = if thing.folder {
        "SELECT name, iif(project_id IS NULL, person_id, owner) FROM shelf_folders WHERE id = ?1"
    } else {
        "SELECT a.name, c.owner FROM attachments a
            JOIN conversations c ON c.id = a.conversation_id WHERE a.id = ?1
        UNION ALL
        SELECT d.name, i.owner FROM documents d JOIN items i ON i.id = d.item_id
            WHERE d.item_id = ?1"
    };
    connection
        .prepare_cached(sql)?
        .query_row([&thing.id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or(StoreError::NotFound("file"))
}

fn entries(connection: &Connection, thing: &Thing) -> rusqlite::Result<Vec<Shared>> {
    connection
        .prepare_cached(
            "SELECT person_id, agent_id, changes FROM shelf_access WHERE thing_id = ?1
                ORDER BY rowid",
        )?
        .query_map([&thing.id], |row| {
            Ok(Shared {
                person: row.get(0)?,
                agent: row.get(1)?,
                changes: row.get(2)?,
            })
        })?
        .collect()
}

/// The folder of the person that holds a thing, when someone it is shared with does not have the
/// folder: it is more open than the folder is.
fn wider_than(
    connection: &Connection,
    person: &PersonId,
    thing: &Thing,
    shared: &[Shared],
) -> rusqlite::Result<Option<String>> {
    let sql = if thing.folder {
        "SELECT up.id, up.name FROM shelf_folders f JOIN shelf_folders up ON up.id = f.parent
            WHERE f.id = ?1 AND f.person_id = ?2"
    } else {
        "SELECT f.id, f.name FROM shelf_places p JOIN shelf_folders f ON f.id = p.folder_id
            WHERE p.file_id = ?1 AND p.person_id = ?2"
    };
    let found: Option<(String, String)> = connection
        .prepare_cached(sql)?
        .query_row(params![thing.id, person], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    let Some((folder, name)) = found else {
        return Ok(None);
    };
    for one in shared {
        let (column, to) = match (&one.person, &one.agent) {
            (Some(to), _) => ("person_id", to.as_str()),
            (None, Some(to)) => ("agent_id", to.as_str()),
            (None, None) => continue,
        };
        let sql = format!(
            "{} SELECT EXISTS (SELECT 1 FROM given WHERE folder_id = ?2)",
            access::given_folders(column)
        );
        let has: bool = connection
            .prepare_cached(&sql)?
            .query_row(params![to, folder], |row| row.get(0))?;
        if !has {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// Refuses what may not be shared with: who is not of the house, the person themself, and a bot
/// they do not see.
fn allowed(connection: &Connection, person: &PersonId, one: &Shared) -> Result<(), StoreError> {
    let known = match (&one.person, &one.agent) {
        (Some(other), None) if other != person => connection
            .prepare_cached(
                "SELECT EXISTS (SELECT 1 FROM people
                    WHERE id = ?1 AND removed_at IS NULL AND guest_of IS NULL)",
            )?
            .query_row([other], |row| row.get(0))?,
        (None, Some(bot)) => may_bot(connection, person, bot)? != May::Nothing,
        _ => false,
    };
    if known {
        Ok(())
    } else {
        Err(StoreError::NotFound("person"))
    }
}

/// Upserts one mark, and forgets a line that says nothing any more.
fn mark(
    connection: &Connection,
    person: &PersonId,
    thing: &Thing,
    column: &str,
    at: Option<i64>,
) -> rusqlite::Result<()> {
    let sql = format!(
        "INSERT INTO shelf_marks (person_id, thing_id, folder, {column}) VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT (person_id, thing_id) DO UPDATE SET {column} = excluded.{column}"
    );
    connection
        .prepare_cached(&sql)?
        .execute(params![person, thing.id, thing.folder, at])?;
    let sql = "DELETE FROM shelf_marks
        WHERE person_id = ?1 AND favourite_at IS NULL AND opened_at IS NULL";
    connection.prepare_cached(sql)?.execute([person])?;
    Ok(())
}

impl Store {
    /// Whether a file was shared with a person, or is in a common folder they see.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn lent_file(&self, person: PersonId, id: FileId) -> Result<bool, StoreError> {
        self.read(move |connection| Ok(access::lent(connection, &person)?.contains_key(&id)))
            .await
    }

    /// Who sees and who changes a thing the person sees.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such thing.
    pub async fn file_sharing(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
    ) -> Result<FileSharing, StoreError> {
        self.read(move |connection| {
            reached(connection, &person, &sight, &thing)?;
            let sets = gives(connection, &person, &thing)?;
            let (name, owner) = named(connection, &thing)?;
            let mut shared = entries(connection, &thing)?;
            let mut wider = None;
            if sets {
                let mut seen = Vec::with_capacity(shared.len());
                for one in shared {
                    let hidden = match &one.agent {
                        Some(bot) => may_bot(connection, &person, bot)? == May::Nothing,
                        None => false,
                    };
                    if !hidden {
                        seen.push(one);
                    }
                }
                shared = seen;
                wider = wider_than(connection, &person, &thing, &shared)?;
            } else {
                shared.retain(|one| one.person.as_ref() == Some(&person));
            }
            Ok(FileSharing {
                name,
                owner,
                sets,
                entries: shared,
                wider_than: wider,
                house: house(connection)?,
            })
        })
        .await
    }

    /// Says who else sees and changes a thing, all of them at once. Those of bots the person does
    /// not see stay as they were.
    ///
    /// # Errors
    ///
    /// Fails when the thing is not theirs to share, or one of the list cannot be shared with.
    pub async fn share_file(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
        with: Vec<Shared>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            reached(connection, &person, &sight, &thing)?;
            if !gives(connection, &person, &thing)? {
                return Err(StoreError::Refused(
                    "only whose it is says who else sees it".to_owned(),
                ));
            }
            if with.len() > MOST_SHARED {
                return Err(StoreError::NoRoom("people of one file"));
            }
            for one in &with {
                allowed(connection, &person, one)?;
            }
            let sql = format!(
                "DELETE FROM shelf_access WHERE thing_id = ?1 AND (person_id IS NOT NULL
                    OR agent_id IN (SELECT a.id FROM agents a WHERE {}))",
                used("a", "?2")
            );
            connection.execute(&sql, params![thing.id, person])?;
            let sql = "INSERT OR REPLACE INTO shelf_access
                (thing_id, folder, person_id, agent_id, changes) VALUES (?1, ?2, ?3, ?4, ?5)";
            for one in &with {
                connection.prepare_cached(sql)?.execute(params![
                    thing.id,
                    thing.folder,
                    one.person,
                    one.agent,
                    one.changes
                ])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Gives a copy kept in the place of a file to who saw the original: shared the same way,
    /// and in the folders of the others. Where `by` keeps it is theirs to say.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn share_alike(
        &self,
        original: FileId,
        copy: FileId,
        by: PersonId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR IGNORE INTO shelf_access
                    (thing_id, folder, person_id, agent_id, changes)
                SELECT ?2, folder, person_id, agent_id, changes FROM shelf_access
                    WHERE thing_id = ?1";
            connection.execute(sql, params![original, copy])?;
            let sql = "INSERT OR IGNORE INTO shelf_places (person_id, file_id, folder_id)
                SELECT person_id, ?2, folder_id FROM shelf_places
                    WHERE file_id = ?1 AND person_id <> ?3";
            connection.execute(sql, params![original, copy, by])?;
            let sql = "INSERT OR IGNORE INTO common_files (folder_id, file_id, at)
                SELECT folder_id, ?2, at FROM common_files WHERE file_id = ?1";
            connection.execute(sql, params![original, copy])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps that a thing is a favourite of the person, or no longer, or that they opened it.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such thing.
    pub async fn mark_file(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
        kept: Mark,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            reached(connection, &person, &sight, &thing)?;
            match kept {
                Mark::Favourite(on) => {
                    mark(
                        connection,
                        &person,
                        &thing,
                        "favourite_at",
                        on.then_some(at),
                    )?;
                }
                Mark::Opened => {
                    mark(connection, &person, &thing, "opened_at", Some(at))?;
                    let sql = "DELETE FROM shelf_marks WHERE person_id = ?1
                        AND favourite_at IS NULL AND thing_id NOT IN
                        (SELECT thing_id FROM shelf_marks WHERE person_id = ?1
                            AND opened_at IS NOT NULL ORDER BY opened_at DESC LIMIT ?2)";
                    connection.execute(sql, params![person, MOST_OPENED])?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}
