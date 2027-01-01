//! What the bots know of each person, one sentence at a time: the list the person reads and
//! corrects, what was before, and what fades for not being used.
//!
//! Every read and write takes who is looking ([`Sight`]): what a person told is theirs, and an id
//! of another's memory is an id that does not exist.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AgentId, ConversationId, FactSubject, Learned, NoteId, Sight, Source, Store, StoreError,
    access::{self, SEEN},
    briefing::Told,
    note_changes,
};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// The rule of forgetting. A memory nobody found, confirmed or changed for this long goes to the
/// archive: a supposed one after three months, a confirmed one after a year. A pinned one, and a
/// confirmed one about health (where allergies are), never does. Nothing is deleted: it comes back
/// by a command, or when a search finds it again.
const SUPPOSED_STAYS: i64 = 90 * DAY;
const CONFIRMED_STAYS: i64 = 365 * DAY;
/// Characters of what is pinned that may go in what every bot is told, of one person's reach.
pub const PIN_ROOM: usize = 600;
/// Former values kept of one memory.
const KEPT_FORMER: u32 = 20;
/// Memories forgotten lately, of the whole house, that can still be brought back, each by who
/// sees it. They are held only while the server runs.
const UNDOABLE: u32 = 20;
/// Memories in a page of the list.
const PAGE: u32 = 100;

/// A sentence the bots know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub id: NoteId,
    pub agent_id: AgentId,
    pub text: String,
    pub subject: FactSubject,
    pub origin: Learned,
    /// The person said or accepted it. Otherwise a bot only supposed it.
    pub confirmed: bool,
    pub pinned: bool,
    /// Every bot is told of it, not only the one that kept it.
    pub everyone: bool,
    /// Everybody's, not of the person alone.
    pub shared: bool,
    pub archived: bool,
    pub at: i64,
    /// The last day it holds, `YYYY-MM-DD`, for one that ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// When it was last found, confirmed or changed.
    pub used_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<Source>,
    /// It came from something the person took away since.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub source_taken: bool,
    /// What it said before its latest change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub former: Option<Former>,
}

/// What a memory was, and between when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Former {
    pub text: String,
    pub since: i64,
    pub until: i64,
}

impl Store {
    /// A page of what is known, by subject and the latest first; the archive when `archived`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn facts(
        &self,
        sight: Sight,
        archived: bool,
        page: u32,
    ) -> Result<Vec<Fact>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let mine = access::seen("n", 1);
            let sql = format!(
                "{FACTS} WHERE {mine} AND (n.archived_at IS NOT NULL) = ?2
                ORDER BY n.subject, n.at DESC, n.seq DESC LIMIT ?3 OFFSET ?4"
            );
            let offset = page.saturating_mul(PAGE);
            let mut facts: Vec<Fact> = connection
                .prepare_cached(&sql)?
                .query_map(params![sight, archived, PAGE, offset], read_fact)?
                .collect::<rusqlite::Result<_>>()?;
            for fact in &mut facts {
                mask.fact(fact);
            }
            Ok(facts)
        })
        .await
    }

    /// Writes a memory again as the person says it is, keeping what it was before with its dates.
    /// `until` sets its last day, or takes it away when empty; absent, it stays as it was.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such memory, or it is pinned and no longer fits.
    pub async fn correct_fact(
        &self,
        sight: Sight,
        id: NoteId,
        text: String,
        subject: Option<FactSubject>,
        until: Option<String>,
        at: i64,
    ) -> Result<(), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let current = seen(connection, sight.as_ref(), &id)?;
            let text = mask.unmask(&[&current.text], text)?;
            if current.text != text {
                if current.pinned {
                    pin_fits(connection, sight.as_ref(), &id, &text)?;
                }
                // Of another who wrote it, it waits for them.
                if note_changes::held(connection, sight.as_ref(), &id, Some(&text))? {
                    return Ok(());
                }
                keep_former(connection, &id, &current.text, current.since, at)?;
                current.told.forget(connection)?;
            }
            let sql = "UPDATE memory_notes SET text = ?2, subject = coalesce(?3, subject),
                    at = CASE WHEN text = ?2 THEN at ELSE ?4 END,
                    origin = CASE WHEN text = ?2 THEN origin ELSE ?5 END,
                    confirmed = 1, used_at = ?4, archived_at = NULL,
                    until = CASE WHEN ?6 IS NULL THEN until ELSE nullif(?6, '') END
                WHERE id = ?1";
            connection.prepare_cached(sql)?.execute(params![
                id,
                text,
                subject,
                at,
                Learned::Correction,
                until
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Pins a memory, so that every bot is always told of it, or lets it be.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such memory, or there is no room left among the pinned.
    pub async fn pin_fact(
        &self,
        sight: Sight,
        id: NoteId,
        pinned: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let current = seen(connection, sight.as_ref(), &id)?;
            if pinned && !current.pinned {
                pin_fits(connection, sight.as_ref(), &id, &current.text)?;
            }
            // The other bots are no longer told of it.
            if current.pinned && !pinned && !current.everyone {
                current.told.forget(connection)?;
            }
            let sql = "UPDATE memory_notes SET pinned = ?2, used_at = ?3,
                    archived_at = CASE WHEN ?2 THEN NULL ELSE archived_at END
                WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![id, pinned, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Says a supposed memory is so.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such memory.
    pub async fn confirm_fact(&self, sight: Sight, id: NoteId, at: i64) -> Result<(), StoreError> {
        self.touch_fact(sight, id, "confirmed = 1", at).await
    }

    /// Brings a memory back from the archive, or one forgotten a moment ago.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such memory.
    pub async fn restore_fact(&self, sight: Sight, id: NoteId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            bring_back(connection, sight.as_ref(), &id)?;
            // One that had ended holds again with no last day, or it would be put away again.
            let back = format!(
                "archived_at = NULL, until = iif({}, NULL, until)",
                ended("?2")
            );
            touch(connection, sight.as_ref(), &id, &back, at)
        };
        self.writer.write(change).await
    }

    async fn touch_fact(
        &self,
        sight: Sight,
        id: NoteId,
        also: &'static str,
        at: i64,
    ) -> Result<(), StoreError> {
        let change =
            move |connection: &Connection| touch(connection, sight.as_ref(), &id, also, at);
        self.writer.write(change).await
    }

    /// What a memory was before, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such memory.
    pub async fn fact_history(&self, sight: Sight, id: NoteId) -> Result<Vec<Former>, StoreError> {
        self.read(move |connection| {
            seen(connection, sight.as_ref(), &id)?;
            let sql = "SELECT text, since, until FROM memory_former WHERE note_id = ?1
                ORDER BY seq DESC";
            let former = connection
                .prepare_cached(sql)?
                .query_map([&id], |row| read_former(row, 0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(former)
        })
        .await
    }

    /// What the memories a bot reaches were before, each with what it is now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn former_facts(
        &self,
        sight: Sight,
        agent_id: AgentId,
    ) -> Result<Vec<(String, Former)>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT n.text, f.text, f.since, f.until FROM memory_former f
                JOIN memory_notes n ON n.id = f.note_id
                WHERE {SEEN} AND (n.agent_id = ?2 OR n.everyone OR n.pinned)
                ORDER BY f.seq DESC"
            );
            let former = connection
                .prepare_cached(&sql)?
                .query_map(params![sight, agent_id], |row| {
                    Ok((row.get(0)?, read_former(row, 1)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(former)
        })
        .await
    }

    /// Notes that these memories were found again, which brings the archived ones back. Nobody
    /// waits for it.
    pub fn found_facts(&self, ids: Vec<NoteId>, at: i64) {
        self.writer.write_later(move |connection| {
            // One that had ended is found, and stays put away.
            let sql = format!(
                "UPDATE memory_notes SET used_at = ?2,
                    archived_at = iif({}, archived_at, NULL)
                WHERE id = ?1",
                ended("?2")
            );
            let mut update = connection.prepare_cached(&sql)?;
            for id in ids {
                update.execute(params![id, at])?;
            }
            Ok(())
        });
    }
}

/// Writes on a memory the person sees that it was used, and what else was said of it.
fn touch(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    id: &NoteId,
    also: &str,
    at: i64,
) -> Result<(), StoreError> {
    seen(connection, sight, id)?;
    let sql = format!("UPDATE memory_notes SET used_at = ?2, {also} WHERE id = ?1");
    connection.prepare_cached(&sql)?.execute(params![id, at])?;
    Ok(())
}

/// Copies a memory about to be forgotten, what it was before and the answers it went with, to
/// where [`bring_back`] finds them: temporary tables, which are never part of the database nor of
/// its backups.
pub(crate) fn set_aside(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    id: &NoteId,
) -> rusqlite::Result<()> {
    connection.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS forgotten AS SELECT * FROM memory_notes WHERE 0;
        CREATE TEMP TABLE IF NOT EXISTS forgotten_former AS SELECT * FROM memory_former WHERE 0;
        CREATE TEMP TABLE IF NOT EXISTS forgotten_sources AS SELECT * FROM answer_sources WHERE 0;",
    )?;
    let sql =
        format!("INSERT INTO temp.forgotten SELECT * FROM memory_notes WHERE id = ?2 AND {SEEN}");
    if connection
        .prepare_cached(&sql)?
        .execute(params![sight, id])?
        == 0
    {
        return Ok(());
    }
    let sql = "INSERT INTO temp.forgotten_former
        SELECT * FROM memory_former WHERE note_id = ?1 ORDER BY seq";
    connection.prepare_cached(sql)?.execute([id])?;
    let sql = "INSERT INTO temp.forgotten_sources
        SELECT * FROM answer_sources WHERE kind = 'note' AND ref = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    let sql = "DELETE FROM temp.forgotten WHERE rowid <=
        (SELECT rowid FROM temp.forgotten ORDER BY rowid DESC LIMIT 1 OFFSET ?1)";
    connection.prepare_cached(sql)?.execute([UNDOABLE])?;
    for sql in [
        "DELETE FROM temp.forgotten_former
            WHERE note_id NOT IN (SELECT id FROM temp.forgotten)",
        "DELETE FROM temp.forgotten_sources WHERE ref NOT IN (SELECT id FROM temp.forgotten)",
    ] {
        connection.prepare_cached(sql)?.execute([])?;
    }
    Ok(())
}

/// Puts back a memory of the person's that was set aside, if this one was.
fn bring_back(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    id: &NoteId,
) -> rusqlite::Result<()> {
    let sql = "SELECT count(*) FROM temp.sqlite_schema WHERE name = 'forgotten'";
    let any: bool = connection.query_row(sql, [], |row| row.get(0))?;
    if !any {
        return Ok(());
    }
    // Its place in the order may have been taken since: it gets a new one.
    let sql = format!("UPDATE temp.forgotten SET seq = NULL WHERE id = ?2 AND {SEEN}");
    if connection
        .prepare_cached(&sql)?
        .execute(params![sight, id])?
        == 0
    {
        return Ok(());
    }
    for sql in [
        "INSERT INTO memory_notes SELECT * FROM temp.forgotten WHERE id = ?1",
        "INSERT INTO memory_former (note_id, text, since, until)
            SELECT note_id, text, since, until FROM temp.forgotten_former
            WHERE note_id = ?1 ORDER BY rowid",
        "INSERT OR IGNORE INTO answer_sources SELECT * FROM temp.forgotten_sources
            WHERE ref = ?1 AND message IN (SELECT seq FROM messages)",
        "DELETE FROM temp.forgotten_sources WHERE ref = ?1",
        "DELETE FROM temp.forgotten WHERE id = ?1",
        "DELETE FROM temp.forgotten_former WHERE note_id = ?1",
        "DELETE FROM bin WHERE kind = 'note' AND subject = ?1",
    ] {
        connection.prepare_cached(sql)?.execute([id])?;
    }
    Ok(())
}

/// Sends to the archive what is known of a person and was not used for too long.
pub(crate) fn archive_unused(
    connection: &Connection,
    person: &crate::PersonId,
    at: i64,
) -> rusqlite::Result<()> {
    let sql = format!(
        "UPDATE memory_notes SET archived_at = ?1
        WHERE archived_at IS NULL AND ifnull(owner, 'owner') = ?4
            AND ({} OR NOT pinned AND NOT (confirmed AND subject = 'health')
                AND used_at < ?1 - CASE WHEN confirmed THEN ?3 ELSE ?2 END)",
        ended("?1")
    );
    connection.prepare_cached(&sql)?.execute(params![
        at,
        SUPPOSED_STAYS,
        CONFIRMED_STAYS,
        person
    ])?;
    Ok(())
}

/// Whether the last day of a memory passed by the instant bound as `at`, in whatever zone the
/// person is: a day late at most, never a day early.
fn ended(at: &str) -> String {
    format!("ifnull(until < date({at} / 1000, 'unixepoch', '-1 day'), 0)")
}

/// Keeps what a memory said from `since` to `until`.
pub(crate) fn keep_former(
    connection: &Connection,
    id: &NoteId,
    text: &str,
    since: i64,
    until: i64,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO memory_former (note_id, text, since, until) VALUES (?1, ?2, ?3, ?4)";
    connection
        .prepare_cached(sql)?
        .execute(params![id, text, since, until])?;
    let sql = "DELETE FROM memory_former WHERE note_id = ?1 AND seq <= (
        SELECT seq FROM memory_former WHERE note_id = ?1 ORDER BY seq DESC LIMIT 1 OFFSET ?2)";
    connection
        .prepare_cached(sql)?
        .execute(params![id, KEPT_FORMER])?;
    Ok(())
}

/// What a change needs to know of a memory.
pub(crate) struct Current {
    pub(crate) text: String,
    pub(crate) since: i64,
    pinned: bool,
    everyone: bool,
    pub(crate) told: Told,
}

pub(crate) fn seen(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    id: &NoteId,
) -> Result<Current, StoreError> {
    let sql = format!(
        "SELECT text, at, pinned, everyone, agent_id, owner, everyone OR pinned
        FROM memory_notes WHERE id = ?2 AND {SEEN}"
    );
    connection
        .prepare_cached(&sql)?
        .query_row(params![sight, id], |row| {
            Ok(Current {
                text: row.get(0)?,
                since: row.get(1)?,
                pinned: row.get(2)?,
                everyone: row.get(3)?,
                told: Told::read(row, 4)?,
            })
        })
        .optional()?
        .ok_or(StoreError::NotFound("memory"))
}

/// Refuses a pinned text that would not fit with the others the person is told of.
fn pin_fits(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    id: &NoteId,
    text: &str,
) -> Result<(), StoreError> {
    let sql = format!(
        "SELECT ifnull(sum(length(text)), 0) FROM memory_notes
        WHERE {SEEN} AND pinned AND id <> ?2"
    );
    let used: u32 = connection
        .prepare_cached(&sql)?
        .query_row(params![sight, id], |row| row.get(0))?;
    if used as usize + text.chars().count() > PIN_ROOM {
        return Err(StoreError::NoRoom("pinned memories"));
    }
    Ok(())
}

/// From three columns from `first` on: the text, since and until.
fn read_former(row: &Row<'_>, first: usize) -> rusqlite::Result<Former> {
    Ok(Former {
        text: row.get(first)?,
        since: row.get(first + 1)?,
        until: row.get(first + 2)?,
    })
}

/// One sentence, when the person sees it.
pub(crate) fn fact(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    id: &str,
) -> rusqlite::Result<Option<Fact>> {
    let mine = access::seen("n", 1);
    let sql = format!("{FACTS} WHERE {mine} AND n.id = ?2");
    connection
        .prepare_cached(&sql)?
        .query_row(params![sight, id], read_fact)
        .optional()
}

/// The columns of a sentence, for `read_fact`.
const FACTS: &str = "SELECT n.id, n.agent_id, n.text, n.subject, n.origin, n.confirmed, n.pinned,
        n.everyone, n.owner IS NULL, n.archived_at IS NOT NULL, n.at, c.id, c.title,
        f.text, f.since, f.until, n.used_at, n.until, n.source_taken
    FROM memory_notes n LEFT JOIN conversations c
        ON c.id = n.conversation_id AND c.removed_at IS NULL
    LEFT JOIN memory_former f
        ON f.seq = (SELECT max(seq) FROM memory_former WHERE note_id = n.id)";

fn read_fact(row: &Row<'_>) -> rusqlite::Result<Fact> {
    let conversation: Option<ConversationId> = row.get(11)?;
    Ok(Fact {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        text: row.get(2)?,
        subject: row.get(3)?,
        origin: row.get(4)?,
        confirmed: row.get(5)?,
        pinned: row.get(6)?,
        everyone: row.get(7)?,
        shared: row.get(8)?,
        archived: row.get(9)?,
        at: row.get(10)?,
        conversation: match conversation {
            Some(id) => Some(Source {
                id,
                title: row.get(12)?,
            }),
            None => None,
        },
        used_at: row.get(16)?,
        until: row.get(17)?,
        source_taken: row.get(18)?,
        former: match row.get::<_, Option<String>>(13)? {
            Some(_) => Some(read_former(row, 13)?),
            None => None,
        },
    })
}
