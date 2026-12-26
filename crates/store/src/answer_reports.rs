//! The answers of bots that people reported, for who takes care of the server.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{
    ConversationId, MessageId, Onward, PersonId, ReportReason, Store, StoreError, reports_out,
};

/// What somebody reports.
#[derive(Debug, Clone)]
pub struct NewReport {
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    pub person: PersonId,
    pub reason: ReportReason,
    pub note: String,
    /// To who makes anarchy too, when there is where.
    pub onward: Option<Onward>,
}

/// One report, with what was answered as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerReport {
    pub id: i64,
    pub at: i64,
    /// Who reported it: the name they are called, empty for an owner who wrote none.
    pub by: String,
    pub bot: String,
    pub text: String,
    pub reason: ReportReason,
    pub note: String,
}

impl Store {
    /// Keeps the report of a person about an answer of a bot, over the one they made before of the
    /// same answer. `true` when it is new, and only then is it kept to go onward.
    ///
    /// # Errors
    ///
    /// Fails when there is no such answer in that conversation.
    pub async fn report_answer(&self, report: NewReport, at: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let NewReport {
                conversation_id,
                message_id,
                person,
                reason,
                note,
                onward,
            } = report;
            let sql = "SELECT seq FROM messages
                WHERE id = ?1 AND conversation_id = ?2 AND agent_id IS NOT NULL";
            let message: i64 = connection
                .query_row(sql, params![message_id, conversation_id], |row| row.get(0))
                .map_err(|error| match error {
                    rusqlite::Error::QueryReturnedNoRows => StoreError::NotFound("message"),
                    other => other.into(),
                })?;
            let sql = "UPDATE answer_reports SET reason = ?3, note = ?4, at = ?5
                WHERE message = ?1 AND person = ?2";
            if connection.execute(sql, params![message, person, reason, note, at])? > 0 {
                return Ok(false);
            }
            let sql = "INSERT INTO answer_reports (message, person, reason, note, at)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.execute(sql, params![message, person, reason, note, at])?;
            if let Some(onward) = onward {
                reports_out::keep(connection, message, &person, reason, &note, &onward, at)?;
            }
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// The reports kept, the newest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn answer_reports(&self) -> Result<Vec<AnswerReport>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT r.id, r.at, ifnull(p.name, ''), a.name, m.text, r.reason, r.note
                FROM answer_reports AS r
                JOIN messages AS m ON m.seq = r.message
                JOIN agents AS a ON a.id = m.agent_id
                LEFT JOIN people AS p ON p.id = r.person
                ORDER BY r.at DESC, r.id DESC";
            let reports = connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(AnswerReport {
                        id: row.get(0)?,
                        at: row.get(1)?,
                        by: row.get(2)?,
                        bot: row.get(3)?,
                        text: row.get(4)?,
                        reason: row.get(5)?,
                        note: row.get(6)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok(reports)
        })
        .await
    }

    /// Takes a report away, once it was seen to.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn close_answer_report(&self, id: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM answer_reports WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
