//! How much a server is used, in moments alone: when the people wrote, never what nor who. Read
//! beside a running server or a stopped one, without writing.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::{ErrorCount, StoreError, error_counts, schema};

/// Messages are in the order they were kept, which follows the clock except when it is set.
const SET_BACK: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Default)]
pub struct SentMoments {
    /// The zone of the owner, when known.
    pub zone: Option<String>,
    /// When each message since the moment asked was sent.
    pub at: Vec<i64>,
    /// And the latest of all.
    pub last: Option<i64>,
    /// The errors of the last days, by code.
    pub errors: Vec<ErrorCount>,
}

/// What the people wrote since `since`: not what a bot, a routine, an automation, a form or
/// another program put in a conversation. With them, the errors of the days up to `today`.
///
/// # Errors
///
/// Fails when the database cannot be read or is of a newer program.
pub fn sent_by_people(database: &Path, since: i64, today: i64) -> Result<SentMoments, StoreError> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    schema::known(schema::version(&connection)?)?;
    let sql = "SELECT ifnull(fixed_zone, zone) FROM people WHERE id = 'owner'";
    let zone: Option<Option<String>> =
        connection.query_row(sql, [], |row| row.get(0)).optional()?;
    let mut sent = SentMoments {
        zone: zone.flatten(),
        errors: error_counts::recent(&connection, today)?,
        ..SentMoments::default()
    };
    // By the order of the table, newest first, so that only the days asked for are read.
    let mut query = connection.prepare(
        "SELECT at FROM messages WHERE agent_id IS NULL AND routine IS NULL
            AND automation IS NULL AND app IS NULL AND form IS NULL ORDER BY seq DESC",
    )?;
    for at in query.query_map([], |row| row.get::<_, i64>(0))? {
        let at = at?;
        sent.last = sent.last.max(Some(at));
        if at < since - SET_BACK {
            break;
        }
        if at >= since {
            sent.at.push(at);
        }
    }
    Ok(sent)
}
