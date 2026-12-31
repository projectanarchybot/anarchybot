//! The index of a folder of notes: the words of each file and the notes it links to. The text
//! stays in the files.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};

use crate::{PersonId, Store, StoreError, search::query};

/// The notes one search gives back.
const MOST_FOUND: u32 = 20;

/// A note as it is being indexed.
#[derive(Debug, Clone)]
pub struct IndexedNote {
    /// From the folder, with `/`.
    pub path: String,
    pub changed: i64,
    pub text: String,
    pub links: Vec<String>,
}

fn drop_note(connection: &Connection, id: i64) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM note_words WHERE rowid = ?1", [id])?;
    connection.execute("DELETE FROM note_files WHERE id = ?1", [id])?;
    Ok(())
}

impl Store {
    /// The folder of notes of a person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn note_folder(&self, person: PersonId) -> Result<Option<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT path FROM note_folders WHERE person = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([person], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// Sets or takes away the folder. Another folder begins with an empty index.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_note_folder(
        &self,
        person: PersonId,
        path: Option<String>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM note_words WHERE rowid IN
                (SELECT id FROM note_files WHERE person = ?1)";
            connection.execute(sql, [&person])?;
            connection.execute("DELETE FROM note_folders WHERE person = ?1", [&person])?;
            if let Some(path) = path {
                let sql = "INSERT INTO note_folders (person, path) VALUES (?1, ?2)";
                connection.execute(sql, params![person, path])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What was indexed of each file of the folder, by its path.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn noted_files(&self, person: PersonId) -> Result<HashMap<String, i64>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT path, changed FROM note_files WHERE person = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_map([person], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// Puts in the index what changed and takes out what is gone.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn index_notes(
        &self,
        person: PersonId,
        changed: Vec<IndexedNote>,
        gone: Vec<String>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT id FROM note_files WHERE person = ?1 AND path = ?2";
            let paths = gone.iter().chain(changed.iter().map(|note| &note.path));
            for path in paths {
                let id: Option<i64> = connection
                    .prepare_cached(sql)?
                    .query_row(params![person, path], |row| row.get(0))
                    .optional()?;
                if let Some(id) = id {
                    drop_note(connection, id)?;
                }
            }
            for note in &changed {
                let sql = "INSERT INTO note_files (person, path, changed) VALUES (?1, ?2, ?3)";
                connection.prepare_cached(sql)?.execute(params![
                    person,
                    note.path,
                    note.changed
                ])?;
                let id = connection.last_insert_rowid();
                let sql = "INSERT INTO note_words (rowid, text) VALUES (?1, ?2)";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, note.text])?;
                let sql = "INSERT OR IGNORE INTO note_links (file, name) VALUES (?1, ?2)";
                for name in &note.links {
                    connection.prepare_cached(sql)?.execute(params![id, name])?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The paths of the notes with all the words, the best first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_note_files(
        &self,
        person: PersonId,
        typed: String,
    ) -> Result<Vec<String>, StoreError> {
        let Some(wanted) = query(&typed) else {
            return Ok(Vec::new());
        };
        self.read(move |connection| {
            let sql = "SELECT f.path FROM note_words w JOIN note_files f ON f.id = w.rowid
                WHERE note_words MATCH ?1 AND f.person = ?2 ORDER BY w.rank LIMIT ?3";
            let found = connection
                .prepare_cached(sql)?
                .query_map(params![wanted, person, MOST_FOUND], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// The notes that link to a name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notes_linking(
        &self,
        person: PersonId,
        name: String,
    ) -> Result<Vec<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT f.path FROM note_links l JOIN note_files f ON f.id = l.file
                WHERE l.name = ?1 COLLATE NOCASE AND f.person = ?2 ORDER BY f.path LIMIT ?3";
            let found = connection
                .prepare_cached(sql)?
                .query_map(params![name, person, MOST_FOUND], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// The addresses of programs of AI the person did not take.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn local_ai_dismissed(&self) -> Result<Vec<String>, StoreError> {
        self.read(|connection| {
            let found = connection
                .prepare_cached("SELECT address FROM local_ai_dismissed")?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn dismiss_local_ai(&self, address: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR IGNORE INTO local_ai_dismissed (address) VALUES (?1)";
            connection.execute(sql, [address])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
