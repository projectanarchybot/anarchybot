//! Who heard "not yet" and waits for something to change, noted by a bot in a conversation of one
//! person. A row is that person's alone. What is to be said to those who wait is held by a
//! request, and leaves once: who was told is never told of the same again.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AgentId, ApprovalId, ConversationId, MessageId, PersonId, Store, StoreError, TurnId, WaitingId,
};

/// What the request that holds the messages is for, in place of the tool of one.
pub const TELL_WAITING: &str = "tell_waiting";
/// Who waits on one person at once.
const MOST: u32 = 200;
const COLUMNS: &str = "w.id, w.person, w.agent_id, w.conversation_id, w.turn, w.message_id, w.who,
    w.way, w.address, w.what, w.linked, w.words, w.card, w.until_at";
/// Those still to be told, whose conversation and bot are still there.
const ALIVE: &str = "left_waiting w
    JOIN conversations c ON c.id = w.conversation_id AND c.removed_at IS NULL
    JOIN agents a ON a.id = w.agent_id AND a.removed_at IS NULL
    JOIN people p ON p.id = w.person AND p.removed_at IS NULL";
/// No request holds it: none was made, or the last one was answered or ran out.
const FREE: &str = "(w.card IS NULL OR NOT EXISTS (SELECT 1 FROM approvals x
    WHERE x.id = w.card AND x.answer IS NULL))";

/// How a message reaches who waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WaitingWay {
    Mail,
    /// The chat a person of the house tied with the bot.
    Chat,
    /// The server has no way: the person sends it.
    Hand,
}

impl WaitingWay {
    const fn written(self) -> &'static str {
        match self {
            Self::Mail => "mail",
            Self::Chat => "chat",
            Self::Hand => "",
        }
    }

    fn read(written: &str) -> Self {
        match written {
            "mail" => Self::Mail,
            "chat" => Self::Chat,
            _ => Self::Hand,
        }
    }
}

/// One who waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhoIsWaiting {
    pub id: WaitingId,
    #[serde(skip)]
    pub person: PersonId,
    #[serde(skip)]
    pub agent_id: AgentId,
    pub conversation_id: ConversationId,
    #[serde(skip)]
    pub turn: TurnId,
    #[serde(skip)]
    pub message_id: MessageId,
    pub who: String,
    pub way: WaitingWay,
    pub address: String,
    pub what: String,
    #[serde(skip)]
    pub linked: String,
    pub words: String,
    #[serde(skip)]
    pub card: Option<ApprovalId>,
    #[serde(rename = "until")]
    pub until_at: i64,
}

/// One about to be noted.
#[derive(Debug, Clone)]
pub struct NewWaiting {
    pub person: PersonId,
    pub agent_id: AgentId,
    pub conversation_id: ConversationId,
    pub turn: TurnId,
    pub message_id: MessageId,
    pub who: String,
    pub way: WaitingWay,
    pub address: String,
    pub what: String,
    pub linked: String,
    pub until_at: i64,
}

fn read(row: &Row<'_>) -> rusqlite::Result<WhoIsWaiting> {
    Ok(WhoIsWaiting {
        id: row.get(0)?,
        person: row.get(1)?,
        agent_id: row.get(2)?,
        conversation_id: row.get(3)?,
        turn: TurnId(row.get(4)?),
        message_id: row.get(5)?,
        who: row.get(6)?,
        way: WaitingWay::read(&row.get::<_, String>(7)?),
        address: row.get(8)?,
        what: row.get(9)?,
        linked: row.get(10)?,
        words: row.get(11)?,
        card: row.get(12)?,
        until_at: row.get(13)?,
    })
}

fn many(
    connection: &Connection,
    which: &str,
    params: impl rusqlite::Params,
) -> rusqlite::Result<Vec<WhoIsWaiting>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM {ALIVE} WHERE w.state = 'waiting' AND {which}
        ORDER BY w.created_at, w.id"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params, read)?
        .collect()
}

/// What is to be said to each, and the request that holds it.
fn write_words(
    connection: &Connection,
    words: Vec<(WaitingId, String)>,
    card: &ApprovalId,
) -> rusqlite::Result<()> {
    let sql = "UPDATE left_waiting SET words = ?2, card = ?3 WHERE id = ?1";
    let mut query = connection.prepare_cached(sql)?;
    for (id, words) in words {
        query.execute(params![id, words, card])?;
    }
    Ok(())
}

/// Whether this person was asked not to write to whom these name, each in lower case.
fn stopped(
    connection: &Connection,
    person: &PersonId,
    who: &str,
    address: &str,
) -> rusqlite::Result<bool> {
    let sql = "SELECT who, address FROM left_waiting WHERE person = ?1 AND state = 'stopped'";
    let found = connection
        .prepare_cached(sql)?
        .query_map([person], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(found.iter().any(|(named, at)| {
        named.to_lowercase() == who.to_lowercase()
            || !address.is_empty() && at.to_lowercase() == address.to_lowercase()
    }))
}

impl Store {
    /// Notes who waits, or keeps what changed of one already noted for the same thing. `None`,
    /// and nothing kept, for who asked not to be written to.
    ///
    /// # Errors
    ///
    /// Fails when the person has too many waiting.
    pub async fn note_waiting(
        &self,
        new: NewWaiting,
        at: i64,
    ) -> Result<Option<WaitingId>, StoreError> {
        let change = move |connection: &Connection| {
            if stopped(connection, &new.person, &new.who, &new.address)? {
                return Ok(None);
            }
            let same = many(
                connection,
                "w.person = ?1 AND w.agent_id = ?2",
                params![new.person, new.agent_id],
            )?
            .into_iter()
            .find(|one| {
                one.who.to_lowercase() == new.who.to_lowercase()
                    && one.what.to_lowercase() == new.what.to_lowercase()
            });
            let id = match same {
                Some(one) => one.id,
                None => {
                    let sql = "SELECT count(*) FROM left_waiting
                        WHERE person = ?1 AND state = 'waiting' AND until_at > ?2";
                    let held: u32 = connection
                        .prepare_cached(sql)?
                        .query_row(params![new.person, at], |row| row.get(0))?;
                    if held >= MOST {
                        return Err(StoreError::NoRoom("people waiting"));
                    }
                    WaitingId::random()
                }
            };
            let sql = "INSERT INTO left_waiting (id, person, agent_id, conversation_id, turn,
                    message_id, who, way, address, what, linked, state, words, until_at,
                    created_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'waiting', '', ?12, ?13)
                ON CONFLICT (id) DO UPDATE SET way = excluded.way, address = excluded.address,
                    linked = excluded.linked, until_at = excluded.until_at";
            connection.prepare_cached(sql)?.execute(params![
                id,
                new.person,
                new.agent_id,
                new.conversation_id,
                new.turn.0,
                new.message_id,
                new.who,
                new.way.written(),
                new.address,
                new.what,
                new.linked,
                new.until_at,
                at
            ])?;
            Ok(Some(id))
        };
        self.writer.write(change).await
    }

    /// Who waits on this person with this bot, the first noted first. Who waited past the day it
    /// was worth is not among them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn left_waiting(
        &self,
        person: PersonId,
        agent: AgentId,
        at: i64,
    ) -> Result<Vec<WhoIsWaiting>, StoreError> {
        self.read(move |connection| {
            let which = "w.person = ?1 AND w.agent_id = ?2 AND w.until_at > ?3";
            Ok(many(connection, which, params![person, agent, at])?)
        })
        .await
    }

    /// [`Self::left_waiting`], and whether the server has any way by which someone from outside
    /// could be reached: one read, for what a turn is offered.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting_reach(
        &self,
        person: PersonId,
        agent: AgentId,
        at: i64,
    ) -> Result<(bool, Vec<WhoIsWaiting>), StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM chats)
                OR EXISTS (SELECT 1 FROM mail_accounts WHERE person_id = ?1)
                OR EXISTS (SELECT 1 FROM site_desks WHERE agent = ?2 AND live)";
            let reaches = connection
                .prepare_cached(sql)?
                .query_row(params![person, agent], |row| row.get(0))?;
            let which = "w.person = ?1 AND w.agent_id = ?2 AND w.until_at > ?3";
            let waiting = many(connection, which, params![person, agent, at])?;
            Ok((reaches, waiting))
        })
        .await
    }

    /// Who awaits a change of this thing or row and has no request yet.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting_on(
        &self,
        linked: String,
        at: i64,
    ) -> Result<Vec<WhoIsWaiting>, StoreError> {
        self.read(move |connection| {
            let which = format!("w.linked = ?1 AND w.until_at > ?2 AND {FREE}");
            Ok(many(connection, &which, params![linked, at])?)
        })
        .await
    }

    /// Of `ids`, those of this person and bot that a new request may hold.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn free_waiting(
        &self,
        person: PersonId,
        agent: AgentId,
        ids: Vec<WaitingId>,
        at: i64,
    ) -> Result<Vec<WhoIsWaiting>, StoreError> {
        self.read(move |connection| {
            let which = format!("w.person = ?1 AND w.agent_id = ?2 AND w.until_at > ?3 AND {FREE}");
            let mut found = many(connection, &which, params![person, agent, at])?;
            found.retain(|one| ids.contains(&one.id));
            Ok(found)
        })
        .await
    }

    /// Keeps what is to be said to each, held by `card`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hold_waiting(
        &self,
        words: Vec<(WaitingId, String)>,
        card: ApprovalId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| Ok(write_words(connection, words, &card)?);
        self.writer.write(change).await
    }

    /// Those a request holds, still to be told.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting_of_card(&self, card: ApprovalId) -> Result<Vec<WhoIsWaiting>, StoreError> {
        self.read(move |connection| Ok(many(connection, "w.card = ?1", [card])?))
            .await
    }

    /// What the person rewrote of what a request that still waits holds, and how the request
    /// reads with it.
    ///
    /// # Errors
    ///
    /// Fails when the request no longer waits.
    pub async fn rewrite_waiting(
        &self,
        card: ApprovalId,
        words: Vec<(WaitingId, String)>,
        shown: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE approvals SET command = ?2 WHERE id = ?1 AND answer IS NULL";
            if connection
                .prepare_cached(sql)?
                .execute(params![card, shown])?
                == 0
            {
                return Err(StoreError::Changed);
            }
            Ok(write_words(connection, words, &card)?)
        };
        self.writer.write(change).await
    }

    /// The requests the person said yes to whose messages did not leave.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn agreed_waiting(&self) -> Result<Vec<ApprovalId>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT DISTINCT w.card FROM left_waiting w JOIN approvals x ON x.id = w.card
                WHERE w.state = 'waiting' AND x.answer IN ('once', 'turn', 'always')";
            let found = connection
                .prepare_cached(sql)?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// Takes those a request holds to be told now. They count as told from here, so that nobody
    /// is told twice, whatever happens to the server.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn claim_waiting(
        &self,
        card: ApprovalId,
        at: i64,
    ) -> Result<Vec<WhoIsWaiting>, StoreError> {
        let change = move |connection: &Connection| {
            let which = "w.card = ?1 AND w.until_at > ?2";
            let mut found = many(connection, which, params![card, at])?;
            let mut kept = Vec::with_capacity(found.len());
            for one in found.drain(..) {
                if !stopped(connection, &one.person, &one.who, &one.address)? {
                    kept.push(one);
                }
            }
            let sql = "UPDATE left_waiting SET state = 'told' WHERE id = ?1";
            let mut query = connection.prepare_cached(sql)?;
            for one in &kept {
                query.execute([&one.id])?;
            }
            Ok(kept)
        };
        self.writer.write(change).await
    }

    /// One whose message did not leave waits again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn wait_again(&self, id: WaitingId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE left_waiting SET state = 'waiting', card = NULL WHERE id = ?1";
            connection.prepare_cached(sql)?.execute([&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes away one who waits on this person.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such one.
    pub async fn drop_left_waiting(
        &self,
        person: PersonId,
        id: WaitingId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM left_waiting
                WHERE id = ?2 AND person = ?1 AND state = 'waiting'";
            match connection
                .prepare_cached(sql)?
                .execute(params![person, id])?
            {
                0 => Err(StoreError::NotFound("who waits")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// They asked not to be written to: nothing that waits on them for this person goes, and
    /// none is noted again.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such one.
    pub async fn stop_writing(&self, person: PersonId, id: WaitingId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT who, address FROM left_waiting WHERE id = ?2 AND person = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row(params![person, id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .optional()?;
            let (who, address) = found.ok_or(StoreError::NotFound("who waits"))?;
            let sql = "UPDATE left_waiting SET state = 'stopped', card = NULL, words = ''
                WHERE person = ?1 AND (who = ?2 OR address = ?3 AND ?3 <> '')";
            connection
                .prepare_cached(sql)?
                .execute(params![person, who, address])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
