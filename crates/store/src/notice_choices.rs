//! What each person wants to be told of each bot.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{AgentId, PersonId, Store, StoreError};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum About {
    /// Everything the person asked to be told, whatever bot it is of.
    #[default]
    All,
    /// Only what waits for them.
    Waiting,
    /// Nothing. A request for permission is told all the same.
    Nothing,
}

impl About {
    fn kept(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Waiting => Some("waiting"),
            Self::Nothing => Some("nothing"),
        }
    }
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notice_choice(
        &self,
        person: PersonId,
        agent_id: AgentId,
    ) -> Result<About, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT about FROM notice_choices WHERE person_id = ?1 AND agent_id = ?2";
            let kept: Option<String> = connection
                .prepare_cached(sql)?
                .query_row(params![person, agent_id], |row| row.get(0))
                .optional()?;
            Ok(match kept.as_deref() {
                Some("waiting") => About::Waiting,
                Some("nothing") => About::Nothing,
                _ => About::All,
            })
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_notice_choice(
        &self,
        person: PersonId,
        agent_id: AgentId,
        about: About,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            match about.kept() {
                Some(about) => {
                    let sql = "INSERT INTO notice_choices (person_id, agent_id, about)
                        VALUES (?1, ?2, ?3)
                        ON CONFLICT (person_id, agent_id) DO UPDATE SET about = excluded.about";
                    connection.execute(sql, params![person, agent_id, about])?;
                }
                None => {
                    let sql = "DELETE FROM notice_choices WHERE person_id = ?1 AND agent_id = ?2";
                    connection.execute(sql, params![person, agent_id])?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}
