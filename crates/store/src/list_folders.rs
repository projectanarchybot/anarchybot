//! The folders a person keeps their routines and automations in. They are theirs alone and change
//! nobody's access; what is in none stays outside.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{FolderId, Listing, PersonId, Store, StoreError, access::seen};

/// The most folders of one list: far more than anyone makes.
const MOST_FOLDERS: u32 = 100;

/// A folder with the ids of what it holds, in the order the person put them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListFolder {
    pub id: FolderId,
    pub name: String,
    pub items: Vec<String>,
}

/// What the person does with their folders.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FolderChange {
    /// Creates a folder, or renames it.
    Save { id: FolderId, name: String },
    /// What it holds stays, outside.
    Remove { id: FolderId },
    /// Puts a folder ahead of another, or last.
    Move {
        id: FolderId,
        before: Option<FolderId>,
    },
    /// Puts a thing in a folder, ahead of another of it or last; with no folder, outside.
    File {
        item: String,
        folder: Option<FolderId>,
        before: Option<String>,
    },
}

impl Store {
    /// The folders of a person, in their order.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn list_folders(
        &self,
        person: PersonId,
        list: Listing,
    ) -> Result<Vec<ListFolder>, StoreError> {
        self.read(move |connection| Ok(folders(connection, &person, list)?))
            .await
    }

    /// Does one thing with the folders of a person. What is not theirs, or is gone, changes
    /// nothing.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::NoRoom`] when there are too many folders, or when the database
    /// cannot be written.
    pub async fn arrange_folders(
        &self,
        person: PersonId,
        list: Listing,
        change: FolderChange,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| arrange(connection, &person, list, change);
        self.writer.write(write).await
    }
}

fn folders(
    connection: &Connection,
    person: &PersonId,
    list: Listing,
) -> rusqlite::Result<Vec<ListFolder>> {
    let sql = "SELECT id, name FROM list_folders WHERE person = ?1 AND list = ?2
        ORDER BY position, id";
    let mut found = connection
        .prepare_cached(sql)?
        .query_map(params![person, list], |row| {
            Ok(ListFolder {
                id: row.get(0)?,
                name: row.get(1)?,
                items: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let sql = "SELECT item FROM list_folder_items WHERE folder_id = ?1 ORDER BY position, item";
    let mut query = connection.prepare_cached(sql)?;
    for folder in &mut found {
        let items = query.query_map([&folder.id], |row| row.get(0))?;
        folder.items = items.collect::<rusqlite::Result<_>>()?;
    }
    Ok(found)
}

fn arrange(
    connection: &Connection,
    person: &PersonId,
    list: Listing,
    change: FolderChange,
) -> Result<(), StoreError> {
    let had = folders(connection, person, list)?;
    let theirs = |id: &FolderId| had.iter().any(|one| one.id == *id);
    match change {
        FolderChange::Save { id, name } => {
            if theirs(&id) {
                let sql = "UPDATE list_folders SET name = ?2 WHERE id = ?1";
                connection.execute(sql, params![id, name])?;
            } else if had.len() >= MOST_FOLDERS as usize {
                return Err(StoreError::NoRoom("folders"));
            } else {
                let sql = "INSERT OR IGNORE INTO list_folders (id, person, list, name, position)
                    VALUES (?1, ?2, ?3, ?4, (SELECT ifnull(max(position), 0) + 1
                        FROM list_folders WHERE person = ?2 AND list = ?3))";
                connection.execute(sql, params![id, person, list, name])?;
            }
        }
        FolderChange::Remove { id } => {
            let sql = "DELETE FROM list_folders WHERE id = ?1 AND person = ?2";
            connection.execute(sql, params![id, person])?;
        }
        FolderChange::Move { id, before } => {
            if !theirs(&id) {
                return Ok(());
            }
            let order = had.iter().map(|one| one.id.clone()).collect();
            let sql = "UPDATE list_folders SET position = ?2 WHERE id = ?1";
            let mut update = connection.prepare_cached(sql)?;
            for (position, one) in (1_i64..).zip(placed(order, id, before.as_ref())) {
                update.execute(params![one, position])?;
            }
        }
        FolderChange::File {
            item,
            folder,
            before,
        } => {
            let into = match folder {
                Some(id) => match had.into_iter().find(|one| one.id == id) {
                    Some(folder) if holds(connection, person, list, &item)? => Some(folder),
                    _ => return Ok(()),
                },
                None => None,
            };
            let sql = "DELETE FROM list_folder_items WHERE person = ?1 AND item = ?2";
            connection.execute(sql, params![person, item])?;
            let Some(into) = into else {
                return Ok(());
            };
            let order = into.items;
            let sql = "INSERT INTO list_folder_items (person, item, folder_id, position)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT (person, item) DO UPDATE SET position = ?4";
            let mut write = connection.prepare_cached(sql)?;
            for (position, one) in (1_i64..).zip(placed(order, item, before.as_ref())) {
                write.execute(params![person, one, into.id, position])?;
            }
        }
    }
    Ok(())
}

/// `order` with `one` taken out and put ahead of `before`, or last when that is not there.
fn placed<T: PartialEq>(mut order: Vec<T>, one: T, before: Option<&T>) -> Vec<T> {
    order.retain(|other| *other != one);
    let at = before.and_then(|before| order.iter().position(|other| other == before));
    order.insert(at.unwrap_or(order.len()), one);
    order
}

/// Whether the list of this person holds a thing by this id.
fn holds(
    connection: &Connection,
    person: &PersonId,
    list: Listing,
    item: &str,
) -> rusqlite::Result<bool> {
    let sql = match list {
        Listing::Routines => format!(
            "SELECT 1 FROM routines WHERE id = ?1 AND {}",
            seen("routines", 2)
        ),
        Listing::Automations => {
            "SELECT 1 FROM automations WHERE id = ?1 AND person_id = ?2".to_owned()
        }
    };
    let found = connection
        .query_row(&sql, params![item, person], |_| Ok(()))
        .optional()?;
    Ok(found.is_some())
}
