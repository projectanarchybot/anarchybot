use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    AgentId, AgentTurn, ConversationId, Engine, Failure, Line, Message, MessageId, StartedTurn,
    Store, StoreError, TurnEnd, TurnId, TurnResult, TurnState, agents::agent, attachments,
    conversations::touch,
};

/// Messages an agent receives at most when it has to catch up.
const CATCH_UP: u32 = 40;
/// Times a turn may begin before a server that keeps going down is no longer an excuse.
const ATTEMPTS: u32 = 2;

impl Store {
    /// Takes the next turn out of the queue: the oldest one whose conversation is free.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn next_turn(
        &self,
        answer_id: MessageId,
        at: i64,
    ) -> Result<Option<StartedTurn>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT id, conversation_id, agent_id FROM turns t
                WHERE state = 'queued' AND NOT EXISTS (
                    SELECT 1 FROM turns r
                    WHERE r.conversation_id = t.conversation_id AND r.state = 'running')
                ORDER BY id LIMIT 1";
            let next = connection
                .prepare_cached(sql)?
                .query_row([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .optional()?;
            let Some((id, conversation_id, agent_id)) = next else {
                return Ok(None);
            };
            begin(
                connection,
                TurnId(id),
                conversation_id,
                agent_id,
                answer_id,
                at,
            )
            .map(Some)
        };
        self.writer.write(change).await
    }

    /// The conversation from the start, for a turn whose session was lost.
    ///
    /// # Errors
    ///
    /// Fails when there is no such turn.
    pub async fn whole_story(&self, turn: TurnId) -> Result<Vec<Line>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT conversation_id, agent_id, seen FROM turns WHERE id = ?1";
            let (conversation_id, agent_id, seen) = connection
                .prepare_cached(sql)?
                .query_row([turn.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .optional()?
                .ok_or(StoreError::NotFound("turn"))?;
            Ok(news(connection, &conversation_id, &agent_id, None, seen)?)
        })
        .await
    }

    /// Ends a running turn. An answer without any text leaves no message behind.
    ///
    /// # Errors
    ///
    /// Fails when the turn is not running.
    pub async fn finish_turn(
        &self,
        turn: TurnId,
        engine: Engine,
        end: TurnEnd,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| finish(connection, turn, engine, &end);
        self.writer.write(change).await
    }

    /// Takes an agent out of the queue of a conversation. Returns its running turn, which only
    /// the engine can stop.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        at: i64,
    ) -> Result<Option<TurnId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE turns SET state = 'stopped', ended_at = ?3
                WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued'";
            connection.execute(sql, params![conversation_id, agent_id, at])?;
            let sql = "SELECT id FROM turns INDEXED BY turns_running
                WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'running'";
            Ok(connection
                .query_row(sql, params![conversation_id, agent_id], |row| row.get(0))
                .optional()?
                .map(TurnId))
        };
        self.writer.write(change).await
    }

    /// Puts an agent back in the queue after a turn that was stopped or failed.
    ///
    /// Returns `false` when there was nothing to take up again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_up_again(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT t.state IN ('stopped', 'failed')
                FROM turns t JOIN participants p USING (conversation_id, agent_id)
                WHERE t.conversation_id = ?1 AND t.agent_id = ?2 ORDER BY t.id DESC LIMIT 1";
            let is_unfinished = connection
                .query_row(sql, params![conversation_id, agent_id], |row| row.get(0))
                .optional()?
                .unwrap_or(false);
            if is_unfinished {
                enqueue(connection, &conversation_id, &agent_id)?;
            }
            Ok(is_unfinished)
        };
        self.writer.write(change).await
    }

    /// Where each agent of a conversation is: who works first, then the queue in order.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn agent_turns(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<AgentTurn>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT t.agent_id, t.state, t.started_at, t.failure, t.failure_message
                FROM participants p JOIN turns t ON t.id = ifnull(
                    (SELECT id FROM turns INDEXED BY turns_running
                        WHERE conversation_id = p.conversation_id AND agent_id = p.agent_id
                        AND state = 'running'),
                    (SELECT max(id) FROM turns WHERE conversation_id = p.conversation_id
                        AND agent_id = p.agent_id))
                WHERE p.conversation_id = ?1
                ORDER BY CASE t.state WHEN 'running' THEN 0 WHEN 'queued' THEN 1 ELSE 2 END, t.id";
            let mut query = connection.prepare_cached(sql)?;
            let turns = query.query_map([&conversation_id], |row| {
                Ok(AgentTurn {
                    agent_id: row.get(0)?,
                    state: row.get(1)?,
                    started_at: row.get(2)?,
                    failure: read_failure(row, 3)?,
                })
            })?;
            Ok(turns.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Sorts out the turns that were running when the server went down.
    ///
    /// One that had not said anything yet goes back to its place in the queue. The others end as
    /// failed, with what they had written, and the person decides.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn recover(&self, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute(
                "DELETE FROM messages WHERE text = '' AND seq IN (
                    SELECT answer FROM turns WHERE state = 'running')",
                [],
            )?;
            // The one already waiting will answer for both.
            connection.execute(
                "DELETE FROM turns WHERE state = 'running' AND answer IS NULL AND EXISTS (
                    SELECT 1 FROM turns q WHERE q.conversation_id = turns.conversation_id
                    AND q.agent_id = turns.agent_id AND q.state = 'queued')",
                [],
            )?;
            connection.execute(
                "UPDATE turns SET state = 'queued', started_at = NULL, seen = NULL
                    WHERE state = 'running' AND answer IS NULL AND attempts < ?1",
                [ATTEMPTS],
            )?;
            connection.execute(
                "UPDATE turns SET state = 'failed', ended_at = ?1, failure = 'server_stopped',
                    failure_message = '' WHERE state = 'running'",
                [at],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// An agent already waiting stays where it is: its turn will cover the new message too.
pub(crate) fn enqueue(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO turns (conversation_id, agent_id, state) VALUES (?1, ?2, 'queued')
        ON CONFLICT DO NOTHING";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, agent_id])?;
    Ok(())
}

fn begin(
    connection: &Connection,
    id: TurnId,
    conversation_id: ConversationId,
    agent_id: AgentId,
    answer_id: MessageId,
    at: i64,
) -> Result<StartedTurn, StoreError> {
    let agent = agent(connection, &agent_id)?;
    let sql = "SELECT ifnull(max(seq), 0) FROM messages WHERE conversation_id = ?1";
    let latest: i64 = connection
        .prepare_cached(sql)?
        .query_row([&conversation_id], |row| row.get(0))?;

    let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
        VALUES (?1, ?2, ?3, ?4, '')";
    connection
        .prepare_cached(sql)?
        .execute(params![answer_id, conversation_id, agent_id, at])?;
    let answer_seq = connection.last_insert_rowid();
    let sql = "UPDATE turns SET state = 'running', attempts = attempts + 1, started_at = ?2,
        seen = ?3, answer = ?4 WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![id.0, at, latest, answer_seq])?;

    // A session of another engine means nothing to this one.
    let sql = "SELECT session, seen FROM sessions
        WHERE conversation_id = ?1 AND agent_id = ?2 AND engine = ?3";
    let (session, seen) = connection
        .prepare_cached(sql)?
        .query_row(
            params![conversation_id, agent_id, agent.profile.engine],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .unzip();
    let folder = match &agent.profile.folder {
        Some(folder) => folder.clone(),
        None => {
            let sql = "SELECT p.path FROM conversations c JOIN projects p ON p.id = c.project_id
                WHERE c.id = ?1";
            connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))?
        }
    };
    let files = attachments::for_turn(
        connection,
        &conversation_id,
        &agent_id,
        id,
        session.is_some(),
    )?;
    Ok(StartedTurn {
        id,
        files,
        news: news(connection, &conversation_id, &agent_id, seen, latest)?,
        answer: Message {
            id: answer_id,
            agent_id: Some(agent_id),
            at,
            text: String::new(),
            open: true,
        },
        conversation_id,
        agent,
        folder,
        session,
    })
}

/// The latest messages up to `until`. After `seen`, the agent does not need its own.
fn news(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    seen: Option<i64>,
    until: i64,
) -> rusqlite::Result<Vec<Line>> {
    let sql = "SELECT a.name, m.text FROM messages m LEFT JOIN agents a ON a.id = m.agent_id
        WHERE m.conversation_id = ?1 AND m.seq > ifnull(?3, 0) AND m.seq <= ?4 AND m.text <> ''
            AND (?3 IS NULL OR m.agent_id IS NOT ?2)
        ORDER BY m.seq DESC LIMIT ?5";
    let mut lines = connection
        .prepare_cached(sql)?
        .query_map(
            params![conversation_id, agent_id, seen, until, CATCH_UP],
            |row| {
                Ok(Line {
                    author: row.get(0)?,
                    text: row.get(1)?,
                })
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    lines.reverse();
    Ok(lines)
}

fn finish(
    connection: &Connection,
    turn: TurnId,
    engine: Engine,
    end: &TurnEnd,
) -> Result<(), StoreError> {
    let sql = "SELECT conversation_id, agent_id, answer, seen FROM turns
        WHERE id = ?1 AND state = 'running'";
    let (conversation_id, agent_id, answer, seen): (ConversationId, AgentId, i64, i64) = connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .optional()?
        .ok_or(StoreError::NotFound("running turn"))?;

    let (state, failure) = match &end.result {
        TurnResult::Done => (TurnState::Done, None),
        TurnResult::Stopped => (TurnState::Stopped, None),
        TurnResult::Failed(failure) => (TurnState::Failed, Some(failure)),
    };
    let sql = "UPDATE turns SET state = ?2, ended_at = ?3, failure = ?4, failure_message = ?5,
        input_tokens = ?6, cached_input_tokens = ?7, output_tokens = ?8, cost_usd = ?9
        WHERE id = ?1";
    connection.prepare_cached(sql)?.execute(params![
        turn.0,
        state,
        end.at,
        failure.map(|failure| failure.kind),
        failure.map(|failure| &failure.message),
        end.usage.input,
        end.usage.cached_input,
        end.usage.output,
        end.usage.cost_usd,
    ])?;

    if end.text.is_empty() {
        connection.execute("DELETE FROM messages WHERE seq = ?1", [answer])?;
    } else {
        let sql = "UPDATE messages SET text = ?2 WHERE seq = ?1";
        connection
            .prepare_cached(sql)?
            .execute(params![answer, end.text])?;
    }
    if let Some(session) = &end.session {
        let sql = "INSERT INTO sessions (conversation_id, agent_id, engine, session, seen)
            VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO UPDATE
            SET engine = excluded.engine, session = excluded.session, seen = excluded.seen";
        connection.prepare_cached(sql)?.execute(params![
            conversation_id,
            agent_id,
            engine,
            session,
            seen
        ])?;
    }
    touch(connection, &conversation_id, end.at)?;
    Ok(())
}

fn read_failure(row: &Row<'_>, first: usize) -> rusqlite::Result<Option<Failure>> {
    let Some(kind) = row.get(first)? else {
        return Ok(None);
    };
    Ok(Some(Failure {
        kind,
        message: row.get(first + 1)?,
    }))
}
