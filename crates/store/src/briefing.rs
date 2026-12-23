//! What each session was told it is when it began, kept with it so that resuming it sends the same
//! beginning, which the service of the model then charges at a tenth.
//!
//! It lives as long as the session: it goes with the conversation and the bot, and when the person
//! erases something that could be in it, the session is begun anew.

use rusqlite::{Connection, Row, params};

/// What an agent is told of itself, above every message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Briefing {
    /// Who it is and what it may do.
    pub rules: String,
    /// What is kept in memory and the skills it has.
    pub memory: String,
}

/// The briefing of a session that goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// Sent again, to the letter.
    pub began: Briefing,
    /// The latest it was told of, as a note where it differs.
    pub heard: Briefing,
}

/// After this long unused, the service has forgotten the beginning, and it is written anew.
pub(crate) const KEPT_FOR: i64 = 75 * 60 * 1000;

/// The columns [`read`] takes, in its order.
pub(crate) const COLUMNS: &str = "rules, memory, heard_rules, heard_memory, used_at";

/// The briefing in a row that holds [`COLUMNS`] from `first` on. `None` when it is too old to
/// matter, or the session began before briefings were kept.
pub(crate) fn read(row: &Row<'_>, first: usize, at: i64) -> rusqlite::Result<Option<Kept>> {
    let used_at: i64 = row.get(first + 4)?;
    let rules: Option<String> = row.get(first)?;
    let Some(rules) = rules.filter(|_| at.saturating_sub(used_at) < KEPT_FOR) else {
        return Ok(None);
    };
    let began = Briefing {
        rules,
        memory: row.get::<_, Option<String>>(first + 1)?.unwrap_or_default(),
    };
    let heard = match row.get::<_, Option<String>>(first + 2)? {
        Some(rules) => Briefing {
            rules,
            memory: row.get::<_, Option<String>>(first + 3)?.unwrap_or_default(),
        },
        None => began.clone(),
    };
    Ok(Some(Kept { began, heard }))
}

/// What the columns of a briefing that is kept hold.
pub(crate) fn columns(kept: Option<&Kept>) -> [Option<&str>; 4] {
    let Some(Kept { began, heard }) = kept else {
        return [None; 4];
    };
    let changed = began != heard;
    [
        Some(&began.rules),
        Some(&began.memory),
        changed.then_some(&heard.rules),
        changed.then_some(&heard.memory),
    ]
}

/// Whose sessions are begun anew.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Whose<'a> {
    Agent(&'a str),
    /// Every conversation of a project.
    Project(&'a str),
}

/// Begins anew every session that could hold what the person erased, and keeps the turns running
/// now from leaving theirs behind.
pub(crate) fn forget(connection: &Connection, whose: Whose<'_>) -> rusqlite::Result<()> {
    let (which, id) = match whose {
        Whose::Agent(id) => ("agent_id = ?1", id),
        Whose::Project(id) => (
            "conversation_id IN (SELECT id FROM conversations WHERE project_id = ?1)",
            id,
        ),
    };
    let sql = format!("DELETE FROM sessions WHERE {which}");
    connection.execute(&sql, params![id])?;
    let sql = format!("UPDATE turns SET forgot = 1 WHERE state = 'running' AND {which}");
    connection.execute(&sql, params![id])?;
    Ok(())
}
