//! The files a skill goes with. Their bytes are kept in the database, so that they go wherever it
//! does: copies, moves and versions. A skill says which by their ids, and a version keeps saying
//! what it said.

use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use serde::Serialize;

use crate::{SkillFileId, SkillId, Store, StoreError};

/// Files a skill may have.
pub const MOST_SKILL_FILES: usize = 10;
/// What they may weigh together.
pub const MOST_SKILL_BYTES: u64 = 10 * 1024 * 1024;
/// A file sent and not yet saved with a skill is kept this long.
const UNSAVED_FOR: i64 = 24 * 60 * 60 * 1000;
/// Every id a skill or one of its versions says it has.
const REFERENCED: &str = "SELECT value FROM skills, json_each(skills.files)
    UNION ALL SELECT value FROM skill_versions, json_each(skill_versions.files)";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillFile {
    pub id: SkillFileId,
    pub name: String,
    pub bytes: u64,
}

impl Store {
    /// Keeps a file for a skill that is being written. It is of no skill until one is saved with
    /// it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_skill_file(
        &self,
        name: String,
        data: Vec<u8>,
        at: i64,
    ) -> Result<SkillFile, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!("DELETE FROM skill_blobs WHERE at < ?1 AND id NOT IN ({REFERENCED})");
            connection.execute(&sql, [at.saturating_sub(UNSAVED_FOR)])?;
            let file = SkillFile {
                id: SkillFileId::random(),
                bytes: data.len() as u64,
                name,
            };
            let sql = "INSERT INTO skill_blobs (id, name, bytes, at) VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![file.id, file.name, data, at])?;
            Ok(file)
        };
        self.writer.write(change).await
    }

    /// What one file holds.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file.
    pub async fn skill_file(&self, id: SkillFileId) -> Result<Vec<u8>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT bytes FROM skill_blobs WHERE id = ?1";
            connection
                .query_row(sql, [id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("file"))
        })
        .await
    }

    /// The names and contents of the files a skill has now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skill_file_contents(
        &self,
        id: SkillId,
    ) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        self.read(move |connection| Ok(contents(connection, &id)?))
            .await
    }
}

/// The ids a `files` column lists.
pub(crate) fn file_ids(row: &Row<'_>, at: usize) -> rusqlite::Result<Vec<SkillFileId>> {
    let column: String = row.get(at)?;
    serde_json::from_str(&column)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(at, Type::Text, error.into()))
}

/// The names and contents of the files of a skill, in its order.
pub(crate) fn contents(
    connection: &Connection,
    id: &SkillId,
) -> rusqlite::Result<Vec<(String, Vec<u8>)>> {
    let sql = "SELECT files FROM skills WHERE id = ?1";
    let ids: Vec<SkillFileId> = connection.query_row(sql, [id], |row| file_ids(row, 0))?;
    named(connection, &ids)
}

/// The names and contents of these files, in their order.
pub(crate) fn named(
    connection: &Connection,
    ids: &[SkillFileId],
) -> rusqlite::Result<Vec<(String, Vec<u8>)>> {
    let ids = serde_json::to_string(ids)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
    let sql = "SELECT b.name, b.bytes FROM json_each(?1) j
        JOIN skill_blobs b ON b.id = j.value ORDER BY j.key";
    connection
        .prepare_cached(sql)?
        .query_map([ids], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// What the ids of a `files` column stand for, in its order.
pub(crate) fn described(connection: &Connection, ids: &str) -> rusqlite::Result<Vec<SkillFile>> {
    let sql = "SELECT b.id, b.name, length(b.bytes) FROM json_each(?1) j
        JOIN skill_blobs b ON b.id = j.value ORDER BY j.key";
    connection
        .prepare_cached(sql)?
        .query_map([ids], |row| {
            Ok(SkillFile {
                id: row.get(0)?,
                name: row.get(1)?,
                bytes: weight_in(row, 2)?,
            })
        })?
        .collect()
}

/// The length of a file, which is far under what 32 bits hold.
fn weight_in(row: &Row<'_>, column: usize) -> rusqlite::Result<u64> {
    row.get::<_, u32>(column).map(u64::from)
}

/// The `files` column that says a skill has these, when a skill may have them.
pub(crate) fn column(connection: &Connection, ids: &[SkillFileId]) -> Result<String, StoreError> {
    if ids.len() > MOST_SKILL_FILES {
        return Err(StoreError::NoRoom("files in a skill"));
    }
    let named = ids.len();
    let ids = serde_json::to_string(ids).map_err(|_| StoreError::Damaged)?;
    let found = described(connection, &ids)?;
    let sql = "SELECT count(DISTINCT value) = count(*) FROM json_each(?1)";
    let once: bool = connection.query_row(sql, [&ids], |row| row.get(0))?;
    // One that is not there is not found, and none may be named twice.
    if !once || found.len() != named {
        return Err(StoreError::NotFound("file"));
    }
    if found.iter().map(|file| file.bytes).sum::<u64>() > MOST_SKILL_BYTES {
        return Err(StoreError::NoRoom("files in a skill"));
    }
    Ok(ids)
}

/// The files of two skills that become one, those of the first before, as many as one may have.
/// One that would make them too much is left out.
pub(crate) fn of_both(
    connection: &Connection,
    first: &SkillId,
    second: &SkillId,
) -> rusqlite::Result<Vec<SkillFileId>> {
    let sql = "SELECT b.id, length(b.bytes) FROM skills s, json_each(s.files) j
        JOIN skill_blobs b ON b.id = j.value WHERE s.id IN (?1, ?2)
        ORDER BY s.id <> ?1, j.key";
    let mut statement = connection.prepare_cached(sql)?;
    let mut rows = statement.query(params![first, second])?;
    let (mut ids, mut weight) = (Vec::new(), 0);
    while let Some(row) = rows.next()? {
        let id: SkillFileId = row.get(0)?;
        let bytes = weight_in(row, 1)?;
        if ids.len() < MOST_SKILL_FILES && weight + bytes <= MOST_SKILL_BYTES && !ids.contains(&id)
        {
            weight += bytes;
            ids.push(id);
        }
    }
    Ok(ids)
}

/// Removes a skill, and with it the files nothing else says it has.
pub(crate) fn remove_with_files(connection: &Connection, id: &SkillId) -> rusqlite::Result<()> {
    let sql = "SELECT json_group_array(value) FROM (
        SELECT value FROM skills, json_each(skills.files) WHERE skills.id = ?1
        UNION SELECT value FROM skill_versions, json_each(skill_versions.files)
            WHERE skill_id = ?1)";
    let held: String = connection.query_row(sql, [id], |row| row.get(0))?;
    connection.execute("DELETE FROM skills WHERE id = ?1", [id])?;
    let sql = format!(
        "DELETE FROM skill_blobs WHERE id IN (SELECT value FROM json_each(?1))
            AND id NOT IN ({REFERENCED})"
    );
    connection.execute(&sql, [held])?;
    Ok(())
}
