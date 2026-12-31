//! Who takes care of a bot, and so hears of it too.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{AgentId, PersonId, Store, StoreError, people::found};

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn carer(&self, agent_id: AgentId) -> Result<Option<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT carer FROM agents WHERE id = ?1";
            let carer = connection
                .prepare_cached(sql)?
                .query_row([agent_id], |row| row.get(0))
                .optional()?;
            Ok(carer.flatten())
        })
        .await
    }

    /// Has `person` take care of a bot, or with `None` nobody in particular.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot or person.
    pub async fn set_carer(
        &self,
        agent_id: AgentId,
        person: Option<PersonId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM people WHERE id = ?1 AND removed_at IS NULL)";
            if let Some(person) = &person
                && !connection.query_row(sql, [person], |row| row.get::<_, bool>(0))?
            {
                return Err(StoreError::NotFound("person"));
            }
            let sql = "UPDATE agents SET carer = ?2 WHERE id = ?1 AND removed_at IS NULL";
            found(connection.execute(sql, params![agent_id, person])?, "bot")
        };
        self.writer.write(change).await
    }
}
