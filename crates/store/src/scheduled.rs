//! Messages kept to be sent at an hour, each once. One no bot could answer stays with its text
//! until the person takes it away.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    AgentId, ConversationId, MessageId, NewMessage, PersonId, Scheduled, Sent, Store, StoreError,
    conversations::{author, receive},
};

/// What one person keeps for later.
const MOST_SCHEDULED: u32 = 50;

const COLUMNS: &str = "id, conversation_id, person, text, at, failed";

fn read(row: &Row<'_>) -> rusqlite::Result<Scheduled> {
    Ok(Scheduled {
        id: row.get(0)?,
        conversation_id: row.get(1)?,
        person: row.get(2)?,
        text: row.get(3)?,
        at: row.get(4)?,
        failed: row.get(5)?,
    })
}

/// What this person keeps for later in a conversation, the next first.
pub(crate) fn scheduled(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
) -> rusqlite::Result<Vec<Scheduled>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM scheduled WHERE conversation_id = ?1 AND person = ?2 ORDER BY at, id"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params![conversation_id, person], read)?
        .collect()
}

impl Store {
    /// # Errors
    ///
    /// Fails when the person already keeps as many as they may.
    pub async fn schedule(&self, message: Scheduled) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT count(*) FROM scheduled WHERE person = ?1";
            let kept: u32 = connection
                .prepare_cached(sql)?
                .query_row([&message.person], |row| row.get(0))?;
            if kept >= MOST_SCHEDULED {
                return Err(StoreError::NoRoom("messages kept for later"));
            }
            let sql = "INSERT INTO scheduled (id, conversation_id, person, text, at)
                VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (id) DO NOTHING";
            connection.prepare_cached(sql)?.execute(params![
                message.id,
                message.conversation_id,
                message.person,
                message.text,
                message.at
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Changes what one kept for later says or when it goes. One that had failed waits again.
    ///
    /// # Errors
    ///
    /// Fails when it was sent or taken away.
    pub async fn reschedule(&self, message: Scheduled) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE scheduled SET text = ?4, at = ?5, failed = 0
                WHERE id = ?1 AND conversation_id = ?2 AND person = ?3";
            let changed = connection.prepare_cached(sql)?.execute(params![
                message.id,
                message.conversation_id,
                message.person,
                message.text,
                message.at
            ])?;
            match changed {
                0 => Err(StoreError::NotFound("message kept for later")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Takes away one kept for later.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn unschedule(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        id: MessageId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql =
                "DELETE FROM scheduled WHERE id = ?1 AND conversation_id = ?2 AND person = ?3";
            connection
                .prepare_cached(sql)?
                .execute(params![id, conversation_id, person])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What this person keeps for later in a conversation, the next first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn scheduled(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
    ) -> Result<Vec<Scheduled>, StoreError> {
        self.read(move |connection| Ok(scheduled(connection, &conversation_id, &person)?))
            .await
    }

    /// When the next one is to go.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_scheduled(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT at FROM scheduled WHERE NOT failed ORDER BY at LIMIT 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// Those whose hour has come.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn due_scheduled(&self, at: i64) -> Result<Vec<Scheduled>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {COLUMNS} FROM scheduled WHERE NOT failed AND at <= ?1 ORDER BY at, id"
            );
            let due = connection
                .prepare_cached(&sql)?
                .query_map([at], read)?
                .collect::<Result<_, _>>()?;
            Ok(due)
        })
        .await
    }

    /// Keeps one that could not go, to be told to the person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn fail_scheduled(&self, id: MessageId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE scheduled SET failed = 1 WHERE id = ?1";
            connection.prepare_cached(sql)?.execute([&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Sends one kept for later and forgets it, at once. `None` when it was taken away meanwhile.
    ///
    /// # Errors
    ///
    /// Fails when the conversation or an agent does not exist.
    pub async fn send_scheduled(
        &self,
        conversation_id: ConversationId,
        message: NewMessage,
        answering: Vec<AgentId>,
    ) -> Result<Option<Sent>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM scheduled WHERE id = ?1 AND NOT failed";
            if connection.prepare_cached(sql)?.execute([&message.id])? == 0 {
                return Ok(None);
            }
            receive(
                connection,
                &conversation_id,
                &message,
                &answering,
                author(&message),
            )
            .map(Some)
        };
        self.writer.write(change).await
    }
}
