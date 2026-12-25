//! What is kept of the preparing of the server, and of what its owner chooses in it.

use rusqlite::{Connection, params};

use crate::{PersonId, Store, StoreError};

impl Store {
    /// The step the preparing of the server is at. Absent once it is over.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn preparing(&self) -> Result<Option<u8>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT preparing FROM settings";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// Moves the preparing to a step. One that is over stays over.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_preparing(&self, step: u8) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE settings SET preparing = ?1 WHERE preparing IS NOT NULL";
            connection.execute(sql, [step])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps that a person makes their first bot later. Said by the owner, it also ends the
    /// preparing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn bot_later(&self, person: PersonId, owner: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO preferences (person_id, bot_later) VALUES (?1, 1)
                ON CONFLICT (person_id) DO UPDATE SET bot_later = 1";
            connection.execute(sql, [&person])?;
            let sql = "UPDATE settings SET preparing = NULL WHERE ?1";
            connection.execute(sql, [owner])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn daily_backup(&self) -> Result<bool, StoreError> {
        self.read(|connection| {
            let sql = "SELECT daily_backup FROM settings";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_daily_backup(&self, on: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET daily_backup = ?1", [on])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What the person calls the server, when they gave it a name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn server_name(&self) -> Result<Option<String>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT server_name FROM settings";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_server_name(&self, name: Option<String>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET server_name = ?1", params![name])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The folder the owner chose for the files of the bots.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bots_folder(&self) -> Result<Option<String>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT bots_folder FROM settings";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_bots_folder(&self, path: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET bots_folder = ?1", params![path])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use rusqlite::Connection;

    use crate::schema::upgraded;

    fn preparing(connection: &Connection) -> rusqlite::Result<Option<u8>> {
        connection.query_row("SELECT preparing FROM settings", [], |row| row.get(0))
    }

    #[test]
    fn only_a_server_nobody_used_is_prepared() -> Result<()> {
        // Every step before the one of the preparing.
        let before = 50;
        let bot = "INSERT INTO agents
            (id, name, role, instructions, engine, model, shape, color, created_at)
            VALUES ('a', 'Nina', '', '', 'claude', 'm', 'leaf', 'blue', 0)";
        let person = "INSERT INTO people (id, name, role, joined_at, seen_at)
            VALUES ('bia', 'Bia', 'member', 0, 0)";

        assert_eq!(preparing(&upgraded(before, "")?)?, Some(0));
        assert_eq!(preparing(&upgraded(before, bot)?)?, None);
        assert_eq!(preparing(&upgraded(before, person)?)?, None);
        Ok(())
    }

    #[test]
    fn whoever_was_in_the_middle_of_the_five_steps_loses_nothing() -> Result<()> {
        // Every step before the one of the name of the server.
        let before = 101;
        for (was, is) in [(0, 0), (1, 1), (2, 2), (4, 2), (6, 2)] {
            let step = format!("UPDATE settings SET preparing = {was}, daily_backup = 0");
            let connection = upgraded(before, &step)?;
            assert_eq!(preparing(&connection)?, Some(is), "{was}");
            let sql = "SELECT daily_backup, server_name IS NULL FROM settings";
            let kept: (bool, bool) =
                connection.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
            assert_eq!(
                kept,
                (false, true),
                "what was chosen stays, and no name is made up"
            );
        }
        let over = upgraded(before, "UPDATE settings SET preparing = NULL")?;
        assert_eq!(preparing(&over)?, None);
        Ok(())
    }
}
