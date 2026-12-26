//! What was reported and waits to go to who makes anarchy too.

use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{BrowserId, PersonId, ReportReason, Store, StoreError};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// How many of one person may go on one day.
const A_DAY_EACH: i64 = 20;
/// How many may wait at once.
const MOST_WAITING: i64 = 50;

/// That a report is to go to who makes anarchy too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Onward {
    /// The one it was made from, which says of which app it is.
    pub browser: BrowserId,
    /// The answer of the bot goes with it.
    pub answer: bool,
}

/// One that waits, with the answer as it is now when it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingReport {
    pub id: String,
    pub app: String,
    pub reason: ReportReason,
    pub note: String,
    pub answer: Option<String>,
    pub at: i64,
    pub tries: u32,
}

/// Keeps it to be sent, unless the person sent enough today or too many wait.
pub(crate) fn keep(
    connection: &Connection,
    message: i64,
    person: &PersonId,
    reason: ReportReason,
    note: &str,
    onward: &Onward,
    at: i64,
) -> Result<(), StoreError> {
    let sql = "SELECT count(*) FROM reports_out";
    let waiting: i64 = connection.query_row(sql, [], |row| row.get(0))?;
    if waiting >= MOST_WAITING {
        return Ok(());
    }
    let sql = "INSERT INTO reports_out_days (person, day, count) VALUES (?1, ?2, 1)
        ON CONFLICT (person) DO UPDATE SET count = iif(day = ?2, count + 1, 1), day = ?2
        WHERE day <> ?2 OR count < ?3";
    if connection.execute(sql, params![person, at / DAY, A_DAY_EACH])? == 0 {
        return Ok(());
    }
    // The apps name themselves "anarchy" (see `described` in the server); the rest is the web.
    let sql = "INSERT INTO reports_out
            (id, message, person, app, reason, note, answer, at, tries, next_at)
        VALUES (?1, ?2, ?3, ifnull((SELECT CASE
                WHEN name NOT LIKE 'anarchy%' THEN 'web'
                WHEN name LIKE '%iPhone' OR name LIKE '%iPad' THEN 'ios'
                ELSE 'android' END FROM browsers WHERE id = ?4), 'web'),
            ?5, ?6, ?7, ?8, 0, ?8)";
    let id = Uuid::new_v4().simple().to_string();
    let kept = params![
        id,
        message,
        person,
        onward.browser,
        reason,
        note,
        onward.answer,
        at
    ];
    connection.execute(sql, kept)?;
    Ok(())
}

/// Takes away all that waits of one person.
pub(crate) fn forget_of(connection: &Connection, person: &PersonId) -> rusqlite::Result<()> {
    for sql in [
        "DELETE FROM reports_out WHERE person = ?1",
        "DELETE FROM reports_out_days WHERE person = ?1",
    ] {
        connection.execute(sql, [person])?;
    }
    Ok(())
}

impl Store {
    /// Those whose turn to go has come by `at`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn reports_due(&self, at: i64) -> Result<Vec<OutgoingReport>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT r.id, r.app, r.reason, r.note, iif(r.answer, m.text, NULL), r.at,
                    r.tries
                FROM reports_out AS r JOIN messages AS m ON m.seq = r.message
                WHERE r.next_at <= ?1
                ORDER BY r.next_at";
            let due = connection
                .prepare_cached(sql)?
                .query_map([at], |row| {
                    Ok(OutgoingReport {
                        id: row.get(0)?,
                        app: row.get(1)?,
                        reason: row.get(2)?,
                        note: row.get(3)?,
                        answer: row.get(4)?,
                        at: row.get(5)?,
                        tries: row.get(6)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok(due)
        })
        .await
    }

    /// Takes one away: it was delivered, or given up.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn drop_report_out(&self, id: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM reports_out WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes one more try that did not go through, and when the next is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_off_report_out(&self, id: String, next_at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE reports_out SET tries = tries + 1, next_at = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, next_at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes away all that waits, when nothing is to go.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_reports_out(&self) -> Result<(), StoreError> {
        let change = |connection: &Connection| {
            connection.execute("DELETE FROM reports_out", [])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
