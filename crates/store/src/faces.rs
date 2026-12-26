//! How each person is drawn: their name, the colour of their initial and their photo.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{InitialColor, PersonId, Store, StoreError};

/// One who is in, as the screens draw them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Face {
    pub id: PersonId,
    /// Empty while the owner has written none.
    pub name: String,
    /// Absent while they chose none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<InitialColor>,
    /// When their photo was kept. Absent without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<i64>,
}

/// What a person writes about themselves, all at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Me {
    pub name: String,
    pub calls_me: String,
    pub color: Option<InitialColor>,
    pub photo: PhotoChange,
    /// Whether they stop telling what they read. Absent keeps what they chose.
    pub hides_reading: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhotoChange {
    Same,
    Drop,
    New(Vec<u8>),
}

impl Store {
    /// Who is in, the owner first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn faces(&self) -> Result<Vec<Face>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT p.id, p.name, p.color, f.taken FROM people p
                LEFT JOIN person_photos f ON f.person = p.id
                WHERE p.removed_at IS NULL ORDER BY p.joined_at, p.id";
            let mut query = connection.prepare_cached(sql)?;
            let faces = query.query_map([], |row| {
                Ok(Face {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    color: row.get(2)?,
                    photo: row.get(3)?,
                })
            })?;
            Ok(faces.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Writes the whole of it, or none.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person, or the database cannot be written.
    pub async fn set_me(&self, person: PersonId, me: Me, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET name = ?2, color = ?3
                WHERE id = ?1 AND removed_at IS NULL";
            if connection.execute(sql, params![person, me.name, me.color])? == 0 {
                return Err(StoreError::NotFound("person"));
            }
            if let Some(hides) = me.hides_reading {
                let sql = "UPDATE people SET hides_reading = ?2 WHERE id = ?1";
                connection.execute(sql, params![person, hides])?;
            }
            let sql = "INSERT INTO preferences (person_id, calls_me) VALUES (?1, ?2)
                ON CONFLICT (person_id) DO UPDATE SET calls_me = ?2";
            connection.execute(sql, params![person, me.calls_me])?;
            match &me.photo {
                PhotoChange::Same => {}
                PhotoChange::Drop => {
                    let sql = "DELETE FROM person_photos WHERE person = ?1";
                    connection.execute(sql, [&person])?;
                }
                PhotoChange::New(photo) => {
                    let sql = "INSERT INTO person_photos (person, taken, photo) VALUES (?1, ?2, ?3)
                        ON CONFLICT (person) DO UPDATE SET photo = ?3, taken = max(?2, taken + 1)";
                    connection.execute(sql, params![person, at, photo])?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The bytes of the photo kept at `taken`: another address never gives the photo of now,
    /// which the browser would keep under it for good.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn person_photo(
        &self,
        person: PersonId,
        taken: i64,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT photo FROM person_photos WHERE person = ?1 AND taken = ?2";
            let photo = connection.query_row(sql, params![person, taken], |row| row.get(0));
            Ok(photo.optional()?)
        })
        .await
    }
}
