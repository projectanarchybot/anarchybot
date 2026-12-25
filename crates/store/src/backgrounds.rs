//! The background each person chose for their menu, and the photo they gave for it.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{BackgroundWay, PersonId, Scene, Store, StoreError};

/// What a person chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundChoice {
    pub way: BackgroundWay,
    pub scene: Scene,
    /// Day and night by the clock of the device, instead of by the theme.
    pub hour: bool,
    /// The next scene each day.
    pub daily: bool,
    /// No background: the menu is plain.
    pub plain: bool,
}

impl Default for BackgroundChoice {
    fn default() -> Self {
        Self {
            way: BackgroundWay::default(),
            scene: Scene::default(),
            hour: true,
            daily: false,
            plain: false,
        }
    }
}

/// The photo of a person, but for its bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BackgroundPhoto {
    /// The colour of the menu under it.
    pub color: String,
    /// When it was kept.
    pub taken: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Background {
    #[serde(flatten)]
    pub choice: BackgroundChoice,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<BackgroundPhoto>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn background(&self, person: PersonId) -> Result<Background, StoreError> {
        self.read(move |connection| {
            let choice = chosen(connection, &person)?;
            let sql = "SELECT color, taken FROM background_photos WHERE person = ?1";
            let photo = connection.query_row(sql, [&person], |row| {
                Ok(BackgroundPhoto {
                    color: row.get(0)?,
                    taken: row.get(1)?,
                })
            });
            Ok(Background {
                choice,
                photo: photo.optional()?,
            })
        })
        .await
    }

    /// Says whether it changed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_background(
        &self,
        person: PersonId,
        choice: BackgroundChoice,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            if chosen(connection, &person)? == choice {
                return Ok(false);
            }
            write(connection, &person, choice)?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Keeps a photo in place of the one before.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_background_photo(
        &self,
        person: PersonId,
        photo: Vec<u8>,
        color: String,
        taken: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO background_photos (person, color, taken, photo)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT (person) DO UPDATE SET color = ?2, photo = ?4,
                    taken = max(?3, taken + 1)";
            connection.execute(sql, params![person, color, taken, photo])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Without its photo, whoever had it as the scene has the scene of the start. Says whether
    /// there was one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_background_photo(&self, person: PersonId) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM background_photos WHERE person = ?1";
            if connection.execute(sql, [&person])? == 0 {
                return Ok(false);
            }
            let mut choice = chosen(connection, &person)?;
            if choice.scene == Scene::Photo {
                choice.scene = Scene::default();
                write(connection, &person, choice)?;
            }
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// The bytes of the photo of a person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn background_photo(&self, person: PersonId) -> Result<Option<Vec<u8>>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT photo FROM background_photos WHERE person = ?1";
            let photo = connection.query_row(sql, [&person], |row| row.get(0));
            Ok(photo.optional()?)
        })
        .await
    }
}

fn chosen(connection: &Connection, person: &PersonId) -> rusqlite::Result<BackgroundChoice> {
    let sql = "SELECT way, scene, hour, daily, plain FROM backgrounds WHERE person = ?1";
    let chosen = connection.query_row(sql, [person], |row| {
        Ok(BackgroundChoice {
            way: row.get(0)?,
            scene: row.get(1)?,
            hour: row.get(2)?,
            daily: row.get(3)?,
            plain: row.get(4)?,
        })
    });
    Ok(chosen.optional()?.unwrap_or_default())
}

fn write(
    connection: &Connection,
    person: &PersonId,
    choice: BackgroundChoice,
) -> rusqlite::Result<()> {
    let sql = "INSERT OR REPLACE INTO backgrounds (person, way, scene, hour, daily, plain)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
    let BackgroundChoice {
        way,
        scene,
        hour,
        daily,
        plain,
    } = choice;
    connection.execute(sql, params![person, way, scene, hour, daily, plain])?;
    Ok(())
}
