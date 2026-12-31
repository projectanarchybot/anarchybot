//! The conversations that went quiet and are big enough to be summarized before the service
//! forgets their beginning, and what is taken up from a summary afterwards.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    Agent, AgentId, ConversationId, Engine, KeptBriefing, Line, PersonId, StepKind, Store,
    StoreError, Usage, Via, accounts, agents::agent, briefing, corrected_summaries, limits, long,
    spending, turns,
};

/// Messages that stay word for word after a summary.
pub(crate) const TAIL: u32 = 6;
/// What was done, and what was answered, told at most.
const DONE: u32 = 60;
/// What the person said before the tail, newest first, up to these characters.
const SAID: usize = 8_000;

/// The sessions of which a summary was asked, in a conversation where nobody works or waits.
const ASKED: &str = "FROM sessions s INDEXED BY sessions_asked_to_summarize
    WHERE asked_summary = 1 AND NOT EXISTS (SELECT 1 FROM turns
        WHERE conversation_id = s.conversation_id
            AND state IN ('queued', 'running', 'waiting', 'paused'))";

/// How long one that was left for later is left.
const LOOK_AGAIN_MS: i64 = 60_000;
/// The part of a limit past which nothing is summarized unasked.
const NEAR_LIMIT: f64 = 0.9;

/// A session of a conversation, taken to be summarized or to be copied.
#[derive(Debug)]
pub struct Resting {
    pub conversation_id: ConversationId,
    pub agent: Agent,
    pub folder: String,
    pub via: Via,
    pub session: String,
    pub briefing: KeptBriefing,
    /// Tells whether the session was used again since.
    pub used_at: i64,
    /// The last message the session heard.
    pub seen: i64,
}

/// Why a session is looked for.
enum Looked<'a> {
    /// Its conversation went quiet: written only within this long of its last use.
    Quiet(i64),
    /// The person asked for the summary.
    Asked,
    /// A question apart of this person, asked while anybody may be working.
    Apart(&'a str),
}

/// What a question apart is answered from.
#[derive(Debug)]
pub struct Apart {
    pub agent: Agent,
    pub folder: String,
    pub via: Via,
    /// The session to copy, when one of this person's is there.
    pub session: Option<Resting>,
    /// What the session has not heard; without one, the conversation.
    pub news: Vec<Line>,
    pub recalled: Option<Recalled>,
}

/// What a session left as it rested: notes for itself and, when it wrote them, two lines for
/// the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notes {
    pub own: String,
    pub recap: Option<String>,
}

/// What an agent takes up of a conversation that was summarized: its own notes, and word for word
/// what was done, what the person answered and what they said.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recalled {
    pub notes: String,
    /// The notes are of the conversation this one was separated from.
    pub carried: bool,
    pub done: Vec<(StepKind, String)>,
    /// The tool, on what, and whether the person allowed it.
    pub answered: Vec<(String, String, bool)>,
    pub said: Vec<String>,
}

impl Store {
    /// When the next conversation is to be summarized: at once when one was asked for and nobody
    /// works in its conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_resting(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = format!(
                "SELECT CASE WHEN EXISTS (SELECT 1 {ASKED}) THEN 0 ELSE
                    (SELECT min(quiet_at) FROM sessions INDEXED BY sessions_to_summarize
                        WHERE quiet_at IS NOT NULL) END"
            );
            Ok(connection.query_row(&sql, [], |row| row.get(0))?)
        })
        .await
    }

    /// Asks for the summary of a conversation now. A turn that runs is waited for. `false` when
    /// it has no session that can be summarized.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn ask_summary(&self, conversation_id: ConversationId) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE sessions SET asked_summary = 1
                WHERE conversation_id = ?1 AND engine = ?2 AND session <> ''";
            Ok(connection.execute(sql, params![conversation_id, Engine::Claude])? > 0)
        };
        self.writer.write(change).await
    }

    /// Takes a summary that was asked for, or the conversation that rested the longest, once:
    /// whatever happens to the summary, it is not tried again before the conversation goes on.
    /// Nothing is given when someone works or waits in it, a limit keeps the agent from
    /// spending, or, of one nobody asked for, when it is too late or a limit is near. One nobody
    /// asked for is left for later while something waits for a place, or for its account.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_resting(&self, at: i64, late: i64) -> Result<Option<Resting>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!(
                "UPDATE sessions SET asked_summary = 0, quiet_at = NULL
                    WHERE (conversation_id, agent_id) =
                        (SELECT conversation_id, agent_id {ASKED} LIMIT 1)
                    RETURNING conversation_id, agent_id"
            );
            let asked: Option<(ConversationId, AgentId)> =
                connection.query_row(&sql, [], session_of).optional()?;
            if let Some((conversation_id, agent_id)) = asked {
                return resting(connection, conversation_id, agent_id, at, Looked::Asked);
            }
            let sql = "UPDATE sessions SET quiet_at = ?1 + ?2
                WHERE quiet_at <= ?1 AND (EXISTS (SELECT 1 FROM turns WHERE state = 'queued')
                    OR EXISTS (SELECT 1 FROM turns t
                        WHERE t.state = 'paused' AND t.account = sessions.account))";
            connection.execute(sql, [at, LOOK_AGAIN_MS])?;
            let sql = "UPDATE sessions SET quiet_at = NULL
                WHERE (conversation_id, agent_id) = (SELECT conversation_id, agent_id
                    FROM sessions INDEXED BY sessions_to_summarize
                    WHERE quiet_at <= ?1 ORDER BY quiet_at LIMIT 1)
                RETURNING conversation_id, agent_id";
            let taken: Option<(ConversationId, AgentId)> =
                connection.query_row(sql, [at], session_of).optional()?;
            let Some((conversation_id, agent_id)) = taken else {
                return Ok(None);
            };
            resting(
                connection,
                conversation_id,
                agent_id,
                at,
                Looked::Quiet(late),
            )
        };
        self.writer.write(change).await
    }

    /// What a bot knows of a conversation, for a question of this person that stays out of it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot or conversation.
    pub async fn apart(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        person: PersonId,
        at: i64,
    ) -> Result<Apart, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let agent = agent(connection, &agent_id)?;
            let via = accounts::via(connection, agent.profile.engine, &agent.profile.model)?;
            let asker = person.to_string();
            let looked = Looked::Apart(&asker);
            let session = resting(
                connection,
                conversation_id.clone(),
                agent_id.clone(),
                at,
                looked,
            )?;
            let (mut news, recalled) = match &session {
                Some(session) => {
                    let heard = Some(session.seen);
                    let news =
                        turns::news(connection, &conversation_id, &agent_id, heard, 0, i64::MAX)?;
                    (news, None)
                }
                None => from_the_start(connection, &conversation_id, &agent_id, &asker, i64::MAX)?,
            };
            mask.lines(&mut news);
            Ok(Apart {
                folder: turns::folder(connection, &conversation_id, &agent)?,
                agent,
                via,
                session,
                news,
                recalled,
            })
        })
        .await
    }

    /// Keeps the notes of a session and begins it anew, unless it was used again meanwhile. What
    /// writing them cost is counted with its last turn either way.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_summary(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        used_at: i64,
        notes: Option<Notes>,
        usage: Usage,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE turns SET input_tokens = ifnull(input_tokens, 0) + ?3,
                    cached_input_tokens = ifnull(cached_input_tokens, 0) + ?4,
                    output_tokens = ifnull(output_tokens, 0) + ?5,
                    cost_usd = CASE WHEN ?6 IS NULL THEN cost_usd
                        ELSE ifnull(cost_usd, 0) + ?6 END
                WHERE id = (SELECT max(id) FROM turns
                    WHERE conversation_id = ?1 AND agent_id = ?2 AND asked = 0
                        AND ended_at IS NOT NULL)";
            connection.execute(
                sql,
                params![
                    conversation_id,
                    agent_id,
                    usage.input,
                    usage.cached_input,
                    usage.output,
                    usage.cost_usd
                ],
            )?;
            let Some(Notes { own, recap }) = notes else {
                return Ok(());
            };
            let sql = "UPDATE sessions SET session = '', summary = ?4, summary_upto = seen,
                    rules = NULL, memory = NULL, heard_rules = NULL, heard_memory = NULL,
                    recap = ?5, recap_upto = (SELECT ifnull(max(seq), 0) FROM messages
                        WHERE conversation_id = ?1)
                WHERE conversation_id = ?1 AND agent_id = ?2 AND used_at = ?3
                    AND NOT EXISTS (SELECT 1 FROM turns
                        WHERE conversation_id = ?1 AND state IN ('queued', 'running'))";
            connection.execute(sql, params![conversation_id, agent_id, used_at, own, recap])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

fn session_of(row: &Row<'_>) -> rusqlite::Result<(ConversationId, AgentId)> {
    Ok((row.get(0)?, row.get(1)?))
}

fn resting(
    connection: &Connection,
    conversation_id: ConversationId,
    agent_id: AgentId,
    at: i64,
    looked: Looked<'_>,
) -> Result<Option<Resting>, StoreError> {
    let (late, apart, asker) = match looked {
        Looked::Quiet(late) => (Some(late), false, None),
        Looked::Asked => (None, false, None),
        Looked::Apart(asker) => (None, true, Some(asker)),
    };
    let sql = format!(
        "SELECT session, account, {}, seen FROM sessions s
            WHERE conversation_id = ?1 AND agent_id = ?2 AND engine = ?3 AND session <> ''
                AND (?5 IS NULL OR ?4 - used_at <= ?5) AND (?7 IS NULL OR asker = ?7)
                AND (?6 OR NOT EXISTS (SELECT 1 FROM turns
                    WHERE conversation_id = s.conversation_id
                        AND state IN ('queued', 'running', 'waiting', 'paused')))
                AND EXISTS (SELECT 1 FROM conversations WHERE id = s.conversation_id
                    AND removed_at IS NULL AND (?6 OR unkept_of IS NULL))",
        briefing::COLUMNS
    );
    let found = connection
        .query_row(
            &sql,
            params![
                conversation_id,
                agent_id,
                Engine::Claude,
                at,
                late,
                apart,
                asker
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    briefing::read(row, 2, at)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, i64>(7)?,
                ))
            },
        )
        .optional()?;
    let Some((session, account, Some(briefing), used_at, seen)) = found else {
        return Ok(None);
    };
    let agent = agent(connection, &agent_id)?;
    let via = accounts::via(connection, agent.profile.engine, &agent.profile.model)?;
    // Only the account that has the session, and, unasked, only one signed in: with a key the
    // service forgets the beginning within minutes, so there is nothing left to read cheaply.
    let fits = matches!(&via, Via::Account(one)
        if one.id.as_str() == account && (late.is_none() || one.key.is_none()));
    // A question apart is of a moment: what keeps a turn from starting was looked at before.
    // One nobody asked for is not worth what is left of a limit that is near.
    let part = if late.is_some() { NEAR_LIMIT } else { 1.0 };
    let held = !apart
        && (spending::reached(connection, Some(&agent_id), at, part)?.is_some()
            || limits::held(connection, &conversation_id, &agent_id, at, None)?.is_some());
    if !fits || held {
        return Ok(None);
    }
    Ok(Some(Resting {
        folder: turns::folder(connection, &conversation_id, &agent)?,
        conversation_id,
        agent,
        via,
        session,
        briefing,
        used_at,
        seen,
    }))
}

/// What to take up of a conversation from its summary, and the message after which it is told
/// word for word. `None` when there is no summary for whoever is answered.
pub(crate) fn recall(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    asker: &str,
) -> rusqlite::Result<Option<(Recalled, i64)>> {
    let found =
        corrected_summaries::kept(connection, conversation_id, Some(agent_id.as_str()), asker)?;
    let Some(corrected_summaries::Kept {
        written,
        noted,
        upto,
    }) = found
    else {
        return Ok(None);
    };
    let notes = match written {
        Some(written) => {
            let written = format!(
                "The person wrote this about the conversation, and it holds over the rest:\n{written}"
            );
            match noted {
                Some(noted) => format!("{written}\n\nNoted since then:\n{noted}"),
                None => written,
            }
        }
        None => noted.unwrap_or_default(),
    };
    let tail = corrected_summaries::before_tail(connection, conversation_id, upto, TAIL)?;

    let sql = "SELECT s.kind, s.target FROM steps s JOIN messages m ON m.seq = s.message
        WHERE m.conversation_id = ?1 AND m.agent_id = ?2 AND m.seq <= ?3 AND s.status = 'done'
            AND s.kind NOT IN ('read', 'search', 'web')
        ORDER BY s.rowid DESC LIMIT ?4";
    let mut done = connection
        .prepare_cached(sql)?
        .query_map(params![conversation_id, agent_id, upto, DONE], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    done.reverse();
    // Through the messages, which leave out what is of a version not on the screen.
    let sql = "SELECT p.tool, p.target, p.answer <> 'refuse' FROM approvals p
        JOIN messages m ON m.seq = p.message
        WHERE m.conversation_id = ?1 AND p.agent_id = ?2 AND m.seq <= ?3 AND p.answer IS NOT NULL
        ORDER BY p.rowid DESC LIMIT ?4";
    let mut answered = connection
        .prepare_cached(sql)?
        .query_map(params![conversation_id, agent_id, upto, DONE], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    answered.reverse();

    let sql = "SELECT text FROM messages
        WHERE conversation_id = ?1 AND seq <= ?2 AND agent_id IS NULL AND text <> ''
        ORDER BY seq DESC";
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query(params![conversation_id, tail])?;
    let (mut said, mut room) = (Vec::new(), SAID);
    while let Some(row) = rows.next()? {
        let text: String = row.get(0)?;
        let Some(left) = room.checked_sub(text.len()) else {
            break;
        };
        room = left;
        said.push(text);
    }
    said.reverse();
    let recalled = Recalled {
        notes,
        carried: false,
        done,
        answered,
        said,
    };
    Ok(Some((recalled, tail)))
}

/// The news of a conversation told from the start: after a summary, only what follows it.
pub(crate) fn from_the_start(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    asker: &str,
    until: i64,
) -> rusqlite::Result<(Vec<Line>, Option<Recalled>)> {
    let recalled = recall(connection, conversation_id, agent_id, asker)?;
    let (mut recalled, after) = recalled.unzip();
    if recalled.is_none() {
        recalled = long::carried(connection, conversation_id)?.map(|notes| Recalled {
            notes,
            carried: true,
            ..Recalled::default()
        });
    }
    let lines = turns::news(
        connection,
        conversation_id,
        agent_id,
        None,
        after.unwrap_or(0),
        until,
    )?;
    Ok((lines, recalled))
}
