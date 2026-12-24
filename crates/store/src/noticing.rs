//! What a quiet conversation teaches: which ones have gone quiet with something new a person said,
//! the words of that person alone, and what was already read and proposed.
//!
//! Only what the person wrote is read. What a bot answered, and with it whatever came from a page,
//! an e-mail or a file, never leaves this database for a reading.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConversationId, MessageId, PersonId, ProjectId, Store, StoreError, conversations,
};

/// A conversation is quiet after this long without a word.
pub const QUIET_AFTER: i64 = 30 * 60 * 1000;
/// Messages of the person since the last reading that make another one worth its cost.
const WORTH_READING: u32 = 4;
/// Readings of one person in a day.
pub const READINGS_A_DAY: u32 = 10;
/// Conversations older than this are no longer looked at, which keeps the looking cheap.
const LOOKED_BACK: i64 = 3 * DAY;
const DAY: i64 = 24 * 60 * 60 * 1000;
/// Messages of the person read at once, the newest, and characters of each.
const MOST_LINES: u32 = 30;
const LONGEST_LINE: u32 = 600;
/// How a step that read a skill is written.
const READ_SKILL: &str = "read_skill · ";

/// Each conversation with something new of a person, and when it may be read. `?1` is the oldest
/// time of last word looked at, `?2` how long quiet takes and `?3` how many messages are needed.
/// A routine, an automation or a program that asks with a key is not the person speaking, nor is
/// the text of a task given to a bot. Grouped by the place of the person in what is selected: by
/// name it would be the column of the mark, empty before the first reading.
const DUE: &str = "SELECT c.id AS conversation, ifnull(m.person_id, 'owner') AS person,
        max(m.seq) AS seq,
        max(iif(c.shelved_at >= c.updated_at, c.updated_at, c.updated_at + ?2),
            ifnull(k.not_before, 0)) AS due
    FROM conversations c INDEXED BY conversations_by_time
    CROSS JOIN messages m ON m.conversation_id = c.id
    LEFT JOIN learning_marks k
        ON k.conversation_id = c.id AND k.person = ifnull(m.person_id, 'owner')
    WHERE c.updated_at > ?1 AND c.removed_at IS NULL AND c.unkept_of IS NULL AND c.app_key IS NULL
        AND m.seq > ifnull(k.seq, 0) AND m.agent_id IS NULL AND m.routine IS NULL
        AND m.automation IS NULL AND m.app IS NULL
        AND ifnull((SELECT f.routine IS NULL AND f.automation IS NULL FROM messages f
            WHERE f.conversation_id = c.id ORDER BY f.seq LIMIT 1), 0)
        AND NOT EXISTS (SELECT 1 FROM flow_runs r
            WHERE r.conversation_id = c.id AND r.request = m.seq)
        AND NOT EXISTS (SELECT 1 FROM items i WHERE i.conversation_id = c.id
            AND i.stage IS NOT NULL
            AND m.text = rtrim(i.title || char(10, 10) || i.text, char(9, 10, 13, 32)))
    GROUP BY c.id, 2 HAVING count(*) >= ?3";

/// A conversation that went quiet with something new a person said in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quieted {
    pub conversation_id: ConversationId,
    pub person: PersonId,
    /// The last message of theirs.
    pub seq: i64,
}

/// One message of the person, as a reading sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    pub id: MessageId,
    pub text: String,
    /// The skill the work before it was done with.
    pub skill: Option<String>,
}

/// What a reading is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub project_id: ProjectId,
    /// The bot that answered last, when one did.
    pub agent_id: Option<AgentId>,
    /// Oldest first.
    pub said: Vec<Typed>,
}

/// A lesson already proposed to a person, so that it is not proposed again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lesson {
    /// The skill or the bot it is about.
    pub about: String,
    pub rule: String,
    pub first: MessageId,
    pub second: MessageId,
}

impl Store {
    /// The conversations to be read at `at`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn quieted(&self, at: i64) -> Result<Vec<Quieted>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT conversation, person, seq FROM ({DUE})
                WHERE due <= ?4 ORDER BY due, conversation"
            );
            let due = connection
                .prepare_cached(&sql)?
                .query_map(
                    params![at - LOOKED_BACK, QUIET_AFTER, WORTH_READING, at],
                    |row| {
                        Ok(Quieted {
                            conversation_id: row.get(0)?,
                            person: row.get(1)?,
                            seq: row.get(2)?,
                        })
                    },
                )?
                .collect::<rusqlite::Result<_>>()?;
            Ok(due)
        })
        .await
    }

    /// When the next conversation may be read.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_quieted(&self, at: i64) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let sql = format!("SELECT min(due) FROM ({DUE})");
            let params = params![at - LOOKED_BACK, QUIET_AFTER, WORTH_READING];
            Ok(connection
                .prepare_cached(&sql)?
                .query_row(params, |row| row.get(0))?)
        })
        .await
    }

    /// What the person said after the last reading.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn unread(&self, quieted: Quieted) -> Result<Unread, StoreError> {
        self.read(move |connection| {
            let Quieted {
                conversation_id,
                person,
                seq,
            } = quieted;
            let sql = "SELECT project_id FROM conversations WHERE id = ?1";
            let project_id = connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("conversation"))?;
            let sql = "SELECT agent_id FROM messages
                WHERE conversation_id = ?1 AND agent_id IS NOT NULL ORDER BY seq DESC LIMIT 1";
            let agent_id = connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))
                .optional()?;
            let sql = "SELECT m.id, substr(m.text, 1, ?5),
                    (SELECT substr(s.target, length(?6) + 1) FROM steps s
                        JOIN messages a ON a.seq = s.message
                        WHERE a.conversation_id = ?1 AND a.seq < m.seq AND s.status = 'done'
                            AND substr(s.target, 1, length(?6)) = ?6
                        ORDER BY a.seq DESC LIMIT 1)
                FROM messages m
                WHERE m.conversation_id = ?1 AND m.seq <= ?3 AND m.agent_id IS NULL
                    AND ifnull(m.person_id, 'owner') = ?2 AND m.routine IS NULL
                    AND m.automation IS NULL AND m.app IS NULL
                    AND m.seq > ifnull((SELECT seq FROM learning_marks
                        WHERE conversation_id = ?1 AND person = ?2), 0)
                ORDER BY m.seq DESC LIMIT ?4";
            let mut said = connection
                .prepare_cached(sql)?
                .query_map(
                    params![
                        conversation_id,
                        person,
                        seq,
                        MOST_LINES,
                        LONGEST_LINE,
                        READ_SKILL
                    ],
                    |row| {
                        Ok(Typed {
                            id: row.get(0)?,
                            text: row.get(1)?,
                            skill: row.get(2)?,
                        })
                    },
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            said.reverse();
            Ok(Unread {
                project_id,
                agent_id,
                said,
            })
        })
        .await
    }

    /// Takes one reading of the day for the person, and notes the conversation as read so far.
    /// `false` when someone else took it first, or when the day has had all it may: the
    /// conversation then waits for the next one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_reading(&self, quieted: Quieted, at: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM learning_marks
                WHERE conversation_id = ?1 AND person = ?2 AND seq >= ?3)";
            let taken = connection.prepare_cached(sql)?.query_row(
                params![quieted.conversation_id, quieted.person, quieted.seq],
                |row| row.get(0),
            )?;
            if taken {
                return Ok(false);
            }
            let day = at.div_euclid(DAY);
            let sql = "DELETE FROM learning_days WHERE day < ?1";
            connection.prepare_cached(sql)?.execute([day])?;
            let sql = "INSERT INTO learning_days (person, day, readings) VALUES (?1, ?2, 1)
                ON CONFLICT (person, day) DO UPDATE SET readings = readings + 1
                    WHERE readings < ?3";
            let took = connection.prepare_cached(sql)?.execute(params![
                quieted.person,
                day,
                READINGS_A_DAY
            ])? > 0;
            if took {
                mark(connection, &quieted, quieted.seq, 0)?;
            } else {
                mark(connection, &quieted, 0, (day + 1) * DAY)?;
            }
            Ok(took)
        };
        self.writer.write(change).await
    }

    /// Lets a conversation be, without reading what was said so far in it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn skip_reading(&self, quieted: Quieted) -> Result<(), StoreError> {
        let change = move |connection: &Connection| Ok(mark(connection, &quieted, quieted.seq, 0)?);
        self.writer.write(change).await
    }

    /// Reads a conversation no sooner than `until`, with all that is new in it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_off_reading(&self, quieted: Quieted, until: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| Ok(mark(connection, &quieted, 0, until)?);
        self.writer.write(change).await
    }

    /// The lessons already proposed to a person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn lessons(&self, person: PersonId) -> Result<Vec<Lesson>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT about, rule, first, second FROM lessons WHERE person = ?1";
            let lessons = connection
                .prepare_cached(sql)?
                .query_map([&person], |row| {
                    Ok(Lesson {
                        about: row.get(0)?,
                        rule: row.get(1)?,
                        first: row.get(2)?,
                        second: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(lessons)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_lesson(&self, person: PersonId, lesson: Lesson) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO lessons (person, about, rule, first, second)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.execute(
                sql,
                params![
                    person,
                    lesson.about,
                    lesson.rule,
                    lesson.first,
                    lesson.second
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// Moves how far a conversation was read for a person, never back.
fn mark(
    connection: &Connection,
    quieted: &Quieted,
    seq: i64,
    not_before: i64,
) -> rusqlite::Result<()> {
    if conversations::is_removed(connection, &quieted.conversation_id)? {
        return Ok(());
    }
    let sql = "INSERT INTO learning_marks (conversation_id, person, seq, not_before)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT (conversation_id, person) DO UPDATE SET
            seq = max(seq, excluded.seq), not_before = excluded.not_before";
    connection.prepare_cached(sql)?.execute(params![
        quieted.conversation_id,
        quieted.person,
        seq,
        not_before
    ])?;
    Ok(())
}
