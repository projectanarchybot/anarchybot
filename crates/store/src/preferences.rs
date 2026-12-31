//! What is kept of each person about how the program treats them.

use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};

use crate::{
    AgentId, PersonId, Persona, Store, StoreError, VoiceWait,
    briefing::{self, Whose},
};

/// How one person has the voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceOwn {
    pub wait: VoiceWait,
    /// How fast it speaks, in hundredths.
    pub speed: u16,
    /// Whether the answers of the conversation on the screen are read by themselves.
    pub reads: bool,
}

impl Default for VoiceOwn {
    fn default() -> Self {
        Self {
            wait: VoiceWait::default(),
            speed: 100,
            reads: false,
        }
    }
}

/// How one person has the program.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mode {
    pub person_id: PersonId,
    pub advanced: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assistant_id: Option<AgentId>,
    /// What their assistant calls them. Empty for no name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub calls_me: String,
    /// They said they make their first bot later.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub later: bool,
    /// They tell nobody what they read, and so see nobody's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hides_reading: bool,
}

impl Store {
    /// Of everyone who chose something. Who is not here has the simple mode and no assistant.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn modes(&self) -> Result<Vec<Mode>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT r.person_id, r.advanced, r.assistant_id, r.calls_me, r.bot_later,
                    ifnull(p.hides_reading, 0)
                FROM preferences r LEFT JOIN people p ON p.id = r.person_id
                ORDER BY r.person_id";
            let mut query = connection.prepare_cached(sql)?;
            let modes = query.query_map([], |row| {
                Ok(Mode {
                    person_id: row.get(0)?,
                    advanced: row.get(1)?,
                    assistant_id: row.get(2)?,
                    calls_me: row.get(3)?,
                    later: row.get(4)?,
                    hides_reading: row.get(5)?,
                })
            })?;
            Ok(modes.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// What the assistant of a person was told about them, or how it starts.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn persona(&self, person_id: PersonId) -> Result<Persona, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT calls_me, manner, length, remember, subjects FROM preferences
                WHERE person_id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&person_id], |row| read_persona(row, 0))
                .optional()?;
            Ok(found.unwrap_or_default())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_advanced(
        &self,
        person_id: PersonId,
        advanced: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO preferences (person_id, advanced) VALUES (?1, ?2)
                ON CONFLICT (person_id) DO UPDATE SET advanced = ?2";
            connection.execute(sql, params![person_id, advanced])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// How `person_id` has the voice, or how it starts.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn voice_own(&self, person_id: PersonId) -> Result<VoiceOwn, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT voice_wait, voice_speed, voice_reads FROM preferences
                WHERE person_id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&person_id], |row| {
                    Ok(VoiceOwn {
                        wait: row.get(0)?,
                        speed: row.get(1)?,
                        reads: row.get(2)?,
                    })
                })
                .optional()?;
            Ok(found.unwrap_or_default())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_voice_own(
        &self,
        person_id: PersonId,
        own: VoiceOwn,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO preferences (person_id, voice_wait, voice_speed, voice_reads)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT (person_id) DO UPDATE SET
                    voice_wait = ?2, voice_speed = ?3, voice_reads = ?4";
            connection.execute(sql, params![person_id, own.wait, own.speed, own.reads])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Who the assistant of a person is, when `assistant_id` is given, and how it behaves.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_persona(
        &self,
        person_id: PersonId,
        assistant_id: Option<AgentId>,
        persona: Persona,
    ) -> Result<(), StoreError> {
        let subjects = serde_json::to_string(&persona.subjects).map_err(|error| {
            StoreError::Sqlite(rusqlite::Error::ToSqlConversionFailure(error.into()))
        })?;
        let change = move |connection: &Connection| {
            // What the person asked to be kept in mind and now takes out must not stay in mind.
            let sql = "SELECT assistant_id, remember FROM preferences WHERE person_id = ?1";
            let before: Option<(Option<AgentId>, String)> = connection
                .query_row(sql, [&person_id], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            if let Some((Some(assistant), remembered)) = before
                && remembered
                    .lines()
                    .any(|line| !persona.remember.lines().any(|kept| kept == line))
            {
                briefing::forget(connection, Whose::Agent(assistant.as_str()))?;
            }
            let sql = "INSERT INTO preferences
                    (person_id, assistant_id, calls_me, manner, length, remember, subjects)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT (person_id) DO UPDATE SET
                    assistant_id = ifnull(?2, assistant_id),
                    calls_me = ?3, manner = ?4, length = ?5, remember = ?6, subjects = ?7";
            connection.execute(
                sql,
                params![
                    person_id,
                    assistant_id,
                    persona.calls_me,
                    persona.manner,
                    persona.length,
                    persona.remember,
                    subjects
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// The five columns of a persona, from `first` on.
pub(crate) fn read_persona(row: &Row<'_>, first: usize) -> rusqlite::Result<Persona> {
    let subjects = serde_json::from_str(&row.get::<_, String>(first + 4)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(first + 4, Type::Text, error.into())
    })?;
    Ok(Persona {
        calls_me: row.get(first)?,
        manner: row.get(first + 1)?,
        length: row.get(first + 2)?,
        remember: row.get(first + 3)?,
        subjects,
    })
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use rusqlite::Connection;

    use super::*;
    use crate::schema::{migrate, upgraded};

    /// The migrations before this one.
    const BEFORE: usize = 20;

    fn advanced(connection: &Connection) -> rusqlite::Result<Option<bool>> {
        let sql = "SELECT advanced FROM preferences WHERE person_id = 'owner'";
        connection.query_row(sql, [], |row| row.get(0)).optional()
    }

    #[test]
    fn a_database_already_used_keeps_the_advanced_mode() -> Result<()> {
        let connection = upgraded(
            BEFORE,
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', '/p', 1);
             INSERT INTO conversations (id, project_id, title, updated_at)
                 VALUES ('c', 'p', 'Oi', 1);",
        )?;
        assert_eq!(advanced(&connection)?, Some(true));
        Ok(())
    }

    #[test]
    fn a_new_database_starts_simple() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;
        migrate(&mut connection)?;
        assert_eq!(advanced(&connection)?, None);
        Ok(())
    }
}
