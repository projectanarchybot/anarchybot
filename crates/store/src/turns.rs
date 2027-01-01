use std::sync::{Arc, PoisonError};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    AccountId, Agent, AgentId, AgentTurn, Asked, Barred, ConversationId, CutBy, Down, Engine,
    Failure, FailureKind, Interrupted, KeptBriefing, Line, MeetingPart, Message, MessageId,
    PersonId, ReadyToStart, Recalled, RoutineModel, StartedTurn, StepStatus, Store, StoreError,
    SwitchWhy, Switched, TurnEnd, TurnId, TurnResult, TurnState, Via,
    accounts::{self, model_of},
    agents::agent,
    approvals, apps, asker, attachments, audience, automations, board, briefing, care,
    conversations::{is_removed, touch},
    conversing, flows, limits, line, meetings, person_limits, resting, routines, seen_folders,
    spending, split_rows, steering, team, together, visits, watches,
};

/// Times a turn cut by the server going down goes on by itself.
const RESUMES: u32 = 2;
/// How long after it first began it may still do so: later, someone may already have done it.
const RESUME_WITHIN: i64 = 6 * 60 * 60 * 1000;
/// Between turns that come back together, so that they do not all start at once.
const APART: i64 = 5_000;
/// What has waited this long to go on by itself asks the person instead.
pub const ASK_AFTER_MS: i64 = 24 * 60 * 60 * 1000;
/// Messages an agent receives at most when it has to catch up.
const CATCH_UP: u32 = 40;
/// Times a turn may begin before a server that keeps going down is no longer an excuse.
pub(crate) const ATTEMPTS: u32 = 2;

/// What came out of the queue.
#[derive(Debug)]
pub enum Next {
    Started(Box<StartedTurn>),
    /// A limit keeps the agent from starting.
    OverLimit(ConversationId),
    /// The limit of who asked keeps it from starting. `reached` names them the first time of the
    /// month, so that whoever runs the server is asked once.
    OverPersonLimit {
        conversation_id: ConversationId,
        reached: Option<PersonId>,
    },
    /// Who it is for does not use the bot.
    Barred(Barred),
}

impl Store {
    /// The conversation whose turn would be taken next, without taking it: what saying who goes
    /// costs, apart from what starting does.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn next_in_line(
        &self,
        at: i64,
        of_one: u32,
    ) -> Result<Option<ConversationId>, StoreError> {
        let change = move |connection: &Connection| {
            let chosen = line::choose(connection, at, of_one, &mut line::Served::default())?;
            Ok(chosen.map(|chosen| chosen.conversation_id))
        };
        self.writer.write(change).await
    }

    /// Takes the next turn out of the queue: what was asked in a call, then in a conversation, then
    /// by flows and automations, then by routines, what waited long going up; inside each, the
    /// people in turn, the urgent task and arrival. Only one whose conversation is free and whose
    /// bot has not as many running as `of_one`, not counting those that wait for the person nor
    /// what a teammate waits for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn next_turn(
        &self,
        answer_id: MessageId,
        at: i64,
        of_one: u32,
        codex_models: Option<Vec<String>>,
    ) -> Result<Option<Next>, StoreError> {
        let mask = self.mask();
        let served = Arc::clone(&self.served);
        let change = move |connection: &Connection| {
            let mut served = served.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(line::Chosen {
                id,
                conversation_id,
                agent_id,
                asked,
            }) = line::choose(connection, at, of_one, &mut served)?
            else {
                return Ok(None);
            };
            if let Some(barred) = audience::bar(connection, id, at)? {
                return Ok(Some(Next::Barred(barred)));
            }
            let of_person = person_limits::over_of_turn(connection, id.0, at)?.is_some();
            if of_person || spending::over(connection, Some(&agent_id), at)?.is_some() {
                let sql = "UPDATE turns SET state = 'limit' WHERE id = ?1";
                connection.prepare_cached(sql)?.execute([id.0])?;
                meetings::settle(connection, at)?;
                return Ok(Some(match of_person {
                    true => Next::OverPersonLimit {
                        conversation_id,
                        reached: person_limits::first_time(connection, id.0, at)?,
                    },
                    false => Next::OverLimit(conversation_id),
                }));
            }
            // What a teammate waits for was let through when it was asked.
            if !asked
                && let Some(until) = limits::held(
                    connection,
                    &conversation_id,
                    &agent_id,
                    at,
                    codex_models.as_deref(),
                )?
            {
                let sql = "UPDATE turns SET state = 'paused', failure = ?2, failure_message = '',
                    resets_at = ?3 WHERE id = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id.0, FailureKind::Kept, until])?;
                meetings::settle(connection, at)?;
                return Ok(Some(Next::OverLimit(conversation_id)));
            }
            let mut turn = begin(
                connection,
                id,
                conversation_id,
                agent_id,
                answer_id,
                at,
                codex_models.as_deref(),
            )?;
            // One the person wrote to meanwhile answers by itself, and the others after it.
            if turn.routine && turn.news.len() == 1 {
                turn.joined =
                    together::begin_joined(connection, &turn, at, codex_models.as_deref())?;
            }
            mask.turn(&mut turn);
            Ok(Some(Next::Started(Box::new(turn))))
        };
        self.writer.write(change).await
    }

    /// Whether any turn is in line for its place to run.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn turns_waiting(&self, at: i64) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM turns
                WHERE state = 'queued' AND (resets_at IS NULL OR resets_at <= ?1))";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([at], |row| row.get(0))?)
        })
        .await
    }

    /// What the next turn of an agent in a conversation would start with. Absent when one is
    /// running or waiting in line there, or a limit would keep it from starting.
    ///
    /// # Errors
    ///
    /// Fails when there is no such agent or conversation.
    pub async fn ready_to_start(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        person: PersonId,
        at: i64,
    ) -> Result<Option<ReadyToStart>, StoreError> {
        let asker = person.to_string();
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM turns
                WHERE conversation_id = ?1 AND state IN ('queued', 'running'))";
            let busy: bool = connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))?;
            if busy
                || is_removed(connection, &conversation_id)?
                || spending::over(connection, Some(&agent_id), at)?.is_some()
                || person_limits::over(connection, &asker, at)?.is_some()
            {
                return Ok(None);
            }
            let agent = agent(connection, &agent_id)?;
            let via = via(connection, &agent)?;
            // An account out of its limit starts nothing, and nor does what is switched off.
            if matches!(&via, Via::Off(_))
                || matches!(&via, Via::Account(account)
                    if account.resets_at.is_some_and(|back| back > at))
            {
                return Ok(None);
            }
            let (session, briefing) =
                match session(connection, &conversation_id, &agent, &via, &asker, at)? {
                    Some(kept) => (Some(kept.session), kept.briefing),
                    None => (None, None),
                };
            Ok(Some(ReadyToStart {
                folder: folder(connection, &conversation_id, &agent)?,
                agent,
                via,
                session,
                briefing,
            }))
        })
        .await
    }

    /// The conversation from the start, for a turn whose session was lost.
    ///
    /// # Errors
    ///
    /// Fails when there is no such turn.
    pub async fn whole_story(
        &self,
        turn: TurnId,
    ) -> Result<(Vec<Line>, Option<Recalled>), StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT conversation_id, agent_id, seen FROM turns WHERE id = ?1";
            let (conversation_id, agent_id, seen) = connection
                .prepare_cached(sql)?
                .query_row([turn.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .optional()?
                .ok_or(StoreError::NotFound("turn"))?;
            let asker = asker::now(connection, turn)?;
            // A visitor is never told more than it was the first time.
            let (mut news, recalled) = match visits::of(connection, turn)? {
                Some(visit) => {
                    let after = visit.since - 1;
                    let told = news(connection, &conversation_id, &agent_id, None, after, seen)?;
                    (told, None)
                }
                None => {
                    resting::from_the_start(connection, &conversation_id, &agent_id, &asker, seen)?
                }
            };
            mask.lines(&mut news);
            Ok((news, recalled))
        })
        .await
    }

    /// Notes that a turn is answered in a session that is let go: the next one is told the answer.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_apart(&self, turn: TurnId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE turns SET forked = 1 WHERE id = ?1";
            connection.prepare_cached(sql)?.execute([turn.0])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Ends a running turn. An answer without any text leaves no message behind.
    ///
    /// Returns `true` when the conversation was deleted meanwhile: only what was spent is kept.
    ///
    /// # Errors
    ///
    /// Fails when the turn is not running.
    pub async fn finish_turn(
        &self,
        turn: TurnId,
        engine: Engine,
        end: TurnEnd,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| finish(connection, turn, engine, &end);
        self.writer.write(change).await
    }

    /// Takes an agent out of the queue of a conversation, and ends what it waited for. Returns
    /// its running turn, which only the engine can stop, and the requests that ended. Its talk is
    /// stopped before what it does beside.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        at: i64,
    ) -> Result<(Option<TurnId>, Vec<Asked>), StoreError> {
        self.halt(conversation_id, agent_id, at, false).await
    }

    /// As [`Store::stop`], of only what the agent says by itself: what was asked of it, or left to
    /// be done beside, goes on. It is what speaking over it in a call stops.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_talk(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        at: i64,
    ) -> Result<(Option<TurnId>, Vec<Asked>), StoreError> {
        self.halt(conversation_id, agent_id, at, true).await
    }

    async fn halt(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        at: i64,
        talk_only: bool,
    ) -> Result<(Option<TurnId>, Vec<Asked>), StoreError> {
        let change = move |connection: &Connection| {
            let cancelled = if talk_only {
                approvals::cancel_talk(connection, &conversation_id, &agent_id, at)?
            } else {
                approvals::cancel(connection, Some(&conversation_id), &agent_id, at)?
            };
            let sql = "UPDATE turns SET state = 'stopped', ended_at = ?3
                WHERE conversation_id = ?1 AND agent_id = ?2 AND (asked = 0 OR ?4 = 0)
                    AND state IN ('queued', 'waiting', 'limit', 'paused')";
            connection.execute(sql, params![conversation_id, agent_id, at, talk_only])?;
            let sql = "SELECT id FROM turns
                WHERE conversation_id = ?1 AND agent_id = ?2 AND (asked = 0 OR ?3 = 0)
                    AND state = 'running' ORDER BY aside";
            let running = connection
                .query_row(sql, params![conversation_id, agent_id, talk_only], |row| {
                    row.get(0)
                })
                .optional()?
                .map(TurnId);
            board::settle(connection, at)?;
            Ok((running, cancelled))
        };
        self.writer.write(change).await
    }

    /// Puts an agent back in the queue after a turn that was stopped, failed or over the limit.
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
            let sql = "SELECT t.state IN ('stopped', 'failed', 'limit'), t.id
                FROM turns t JOIN participants p USING (conversation_id, agent_id)
                WHERE t.conversation_id = ?1 AND t.agent_id = ?2 ORDER BY t.id DESC LIMIT 1";
            let latest = connection
                .query_row(sql, params![conversation_id, agent_id], |row| {
                    Ok((row.get::<_, bool>(0)?, TurnId(row.get(1)?)))
                })
                .optional()?;
            let Some((true, turn)) = latest else {
                return Ok(false);
            };
            team::again(connection, turn, &conversation_id, &agent_id)?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Leaves an agent whose answer was cut by a usage limit to go on by itself once that comes
    /// back. Returns `false` when there was nothing to wait for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn wait_for_reset(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        at: i64,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE turns SET state = 'paused'
                WHERE id = (SELECT max(id) FROM turns
                        WHERE conversation_id = ?1 AND agent_id = ?2 AND asked = 0)
                    AND state = 'failed' AND resets_at > ?3 AND meeting IS NULL";
            let changed = connection.execute(sql, params![conversation_id, agent_id, at])?;
            Ok(changed > 0)
        };
        self.writer.write(change).await
    }

    /// Puts back in line the agents whose limit came back. Each is taken up once, whatever
    /// happens next. Returns the conversations that changed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn resume_due(&self, at: i64) -> Result<Vec<ConversationId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE turns SET state = 'failed'
                WHERE state = 'paused' AND resets_at <= ?1
                RETURNING id, conversation_id, agent_id, failure IS ?2, down_since IS NOT NULL";
            let mut query = connection.prepare_cached(sql)?;
            let due = query
                .query_map(params![at, FailureKind::Kept], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<(i64, ConversationId, AgentId, bool, bool)>>>()?;
            let mut changed = Vec::with_capacity(due.len());
            for (id, conversation_id, agent_id, kept, down) in due {
                // What was asked of the agent after it takes its place.
                let sql = "SELECT max(id) = ?3 FROM turns
                    WHERE conversation_id = ?1 AND agent_id = ?2 AND asked = 0";
                let is_latest: bool = connection
                    .prepare_cached(sql)?
                    .query_row(params![conversation_id, agent_id, id], |row| row.get(0))?;
                // One held back never ran: it goes back in line as it was, unless what was
                // asked after it took its place.
                if kept {
                    let state = if is_latest {
                        TurnState::Queued
                    } else {
                        TurnState::Stopped
                    };
                    let sql = "UPDATE turns SET state = ?2, failure = NULL,
                        failure_message = NULL, resets_at = NULL WHERE id = ?1";
                    connection
                        .prepare_cached(sql)?
                        .execute(params![id, state])?;
                } else if is_latest {
                    come_back(connection, TurnId(id), &conversation_id, &agent_id, at)?;
                    let sql = if down {
                        "UPDATE turns SET (down_since, down_tries, resumes, cut_since) =
                                (SELECT down_since, down_tries, resumes, cut_since
                                    FROM turns WHERE id = ?3)
                            WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued'
                                AND asked = 0"
                    } else {
                        // Since when it has been waiting, whatever limit it meets next.
                        "UPDATE turns SET held_since =
                                (SELECT ifnull(held_since, ended_at) FROM turns WHERE id = ?3)
                            WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued'
                                AND asked = 0"
                    };
                    connection.prepare_cached(sql)?.execute(params![
                        conversation_id,
                        agent_id,
                        id
                    ])?;
                }
                changed.push(conversation_id);
            }
            board::settle(connection, at)?;
            Ok(changed)
        };
        self.writer.write(change).await
    }

    /// Puts back in line what stopped because this account was signed out, now that it is in
    /// again: only what nothing was asked after, and of the last day, past which the person says.
    /// Returns the conversations that changed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn signed_in_again(
        &self,
        account: AccountId,
        at: i64,
    ) -> Result<Vec<ConversationId>, StoreError> {
        let stopped = "state = 'failed' AND failure = ?1 AND account = ?2 AND ended_at > ?3";
        let since = at.saturating_sub(ASK_AFTER_MS);
        self.come_back_all(stopped, FailureKind::SignedOut, account, since, at)
            .await
    }

    /// Puts back in line what a usage limit of another account of the same tool holds, now that
    /// the person chose this one: what waits for it to come back, or could. Returns the
    /// conversations that changed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn go_on_after_choice(
        &self,
        chosen: AccountId,
        at: i64,
    ) -> Result<Vec<ConversationId>, StoreError> {
        // A limit whose end the tool did not tell is held for an hour.
        let stopped = "state IN ('failed', 'paused') AND failure = ?1
            AND account IN (SELECT id FROM accounts WHERE id <> ?2
                AND engine = (SELECT engine FROM accounts WHERE id = ?2))
            AND ifnull(resets_at, ended_at + 3600000) > ?3";
        self.come_back_all(stopped, FailureKind::QuotaExceeded, chosen, at, at)
            .await
    }

    /// Takes up again the latest turn of each agent that `stopped` picks: `?1` is its failure,
    /// `?2` an account and `?3` a time.
    async fn come_back_all(
        &self,
        stopped: &'static str,
        failure: FailureKind,
        account: AccountId,
        time: i64,
        at: i64,
    ) -> Result<Vec<ConversationId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!(
                "SELECT id, conversation_id, agent_id FROM turns t
                WHERE {stopped} AND asked = 0 AND meeting IS NULL AND id = (SELECT max(id)
                    FROM turns x WHERE x.conversation_id = t.conversation_id
                        AND x.agent_id = t.agent_id AND x.asked = 0)"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let due = query
                .query_map(params![failure, account.as_str(), time], |row| {
                    Ok((TurnId(row.get(0)?), row.get(1)?, row.get(2)?))
                })?
                .collect::<rusqlite::Result<Vec<(TurnId, ConversationId, AgentId)>>>()?;
            let mut changed = Vec::with_capacity(due.len());
            for (turn, conversation_id, agent_id) in due {
                // One that waits gives up its wait first.
                let sql = "UPDATE turns SET state = 'failed' WHERE id = ?1";
                connection.prepare_cached(sql)?.execute([turn.0])?;
                come_back(connection, turn, &conversation_id, &agent_id, at)?;
                changed.push(conversation_id);
            }
            board::settle(connection, at)?;
            Ok(changed)
        };
        self.writer.write(change).await
    }

    /// When the next agent that waits for a limit or a service goes on, or the next one held
    /// apart from the others may start.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_resume(&self, at: i64) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT min(due) FROM (
                SELECT min(resets_at) AS due FROM turns INDEXED BY turns_paused
                    WHERE state = 'paused'
                UNION ALL
                SELECT min(paused_until) FROM agents WHERE paused_until > ?1
                UNION ALL
                SELECT min(resets_at) FROM turns INDEXED BY turns_apart
                    WHERE state IN ('queued', 'running') AND resets_at IS NOT NULL
                        AND state = 'queued' AND resets_at > ?1)";
            Ok(connection.query_row(sql, [at], |row| row.get(0))?)
        })
        .await
    }

    /// Where each agent of a conversation is: who works first, then the queue in order.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn agent_turns(
        &self,
        conversation_id: ConversationId,
        at: i64,
    ) -> Result<Vec<AgentTurn>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT t.agent_id, t.state, t.started_at, t.failure, t.failure_message,
                    m.id, a.asked_at, a.kind, a.target, s.kind, s.target, t.resets_at, g.paused_until, t.id
                FROM participants p JOIN agents g ON g.id = p.agent_id JOIN turns t ON t.id = ifnull(
                    (SELECT id FROM turns INDEXED BY turns_running
                        WHERE conversation_id = p.conversation_id AND agent_id = p.agent_id
                        AND state = 'running' AND aside < 2),
                    (SELECT max(x.id) FROM turns x WHERE x.conversation_id = p.conversation_id
                        AND x.agent_id = p.agent_id AND (x.aside < 2 OR NOT EXISTS (
                            SELECT 1 FROM handoffs h
                            WHERE h.turn = x.id AND h.from_agent = x.agent_id))))
                LEFT JOIN approvals a ON t.state IN ('running', 'waiting') AND a.rowid =
                    (SELECT max(rowid) FROM approvals WHERE conversation_id = p.conversation_id
                        AND agent_id = p.agent_id AND answer IS NULL)
                LEFT JOIN messages m ON m.seq = a.message
                LEFT JOIN steps s ON t.state = 'running' AND s.rowid =
                    (SELECT max(rowid) FROM steps WHERE message = t.answer AND status = 'running')
                WHERE p.conversation_id = ?1
                ORDER BY CASE t.state WHEN 'running' THEN 0 WHEN 'queued' THEN 1 ELSE 2 END, t.id";
            let mut query = connection.prepare_cached(sql)?;
            let turns = query.query_map([&conversation_id], |row| {
                let agent_id = row.get(0)?;
                let state = row.get(1)?;
                let waiting = match row.get(5)? {
                    Some(message_id) => Some((message_id, row.get(6)?, row.get(7)?, row.get(8)?)),
                    None => None,
                };
                let step: Option<_> = row.get(9)?;
                let step = match step {
                    Some(kind) => Some((kind, row.get(10)?)),
                    None => None,
                };
                let over = match state {
                    TurnState::Limit => match person_limits::over_of_turn(connection, row.get(13)?, at)?
                    {
                        Some(over) => Some(over),
                        None => spending::over(connection, Some(&agent_id), at)?,
                    },
                    _ => None,
                };
                Ok(AgentTurn {
                    agent_id,
                    state,
                    started_at: row.get(2)?,
                    failure: read_failure(row, 3, 11)?,
                    waiting,
                    step,
                    over,
                    held_until: row.get::<_, Option<i64>>(12)?.filter(|until| *until > at),
                })
            })?;
            Ok(turns.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Sorts out the turns that were running when the server went down.
    ///
    /// One that had not said anything yet goes back to its place in the queue. The others end as
    /// failed, with what they had written, and go on by themselves in a new turn, a few times and
    /// only for some hours: after that the person decides.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn recover(&self, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            // What was started is cut short, and who was told of it in a turn that is cut too
            // never heard it.
            connection.execute(
                "UPDATE approvals SET unfinished = 2 WHERE unfinished = 1 OR unfinished IN
                    (SELECT -id FROM turns WHERE state = 'running')",
                [],
            )?;
            connection.execute(
                "UPDATE steps SET status = 'failed' WHERE status = 'running'",
                [],
            )?;
            // A card cut while being carried out may be touched again.
            connection.execute(
                "UPDATE adjustments SET after = 'failed' WHERE after = 'going'",
                [],
            )?;
            // A yes for one request does not outlive the turn that was cut.
            connection.execute(
                "UPDATE approvals SET used = 1 WHERE answer = 'turn'
                    AND turn IN (SELECT id FROM turns WHERE state = 'running')",
                [],
            )?;
            // Those answered together go on each by itself.
            connection.execute("UPDATE turns SET joined = NULL WHERE state = 'running'", [])?;
            // What waits for the person still waits.
            connection.execute(
                "UPDATE turns SET state = 'waiting', ended_at = ?1 WHERE state = 'running'
                    AND id IN (SELECT turn FROM approvals WHERE answer IS NULL)",
                [at],
            )?;
            connection.execute(
                "DELETE FROM messages WHERE text = '' AND seq IN (
                    SELECT answer FROM turns WHERE state = 'running')
                    AND seq NOT IN (SELECT message FROM steps)
                    AND seq NOT IN (SELECT message FROM approvals)",
                [],
            )?;
            // Whoever asked for it is gone: nobody waits for it, and nobody takes it up unasked.
            connection.execute(
                "UPDATE turns SET state = 'failed', ended_at = ?1, failure = 'server_stopped',
                    failure_message = '' WHERE state IN ('queued', 'running') AND asked = 1",
                [at],
            )?;
            connection.execute("UPDATE turns SET aside = 0 WHERE aside = 1", [])?;
            // The one already waiting will answer for both.
            connection.execute(
                "DELETE FROM turns WHERE state = 'running' AND answer IS NULL AND EXISTS (
                    SELECT 1 FROM turns q WHERE q.conversation_id = turns.conversation_id
                    AND q.agent_id = turns.agent_id AND q.state = 'queued' AND q.asked = 0
                    AND q.run IS NULL AND q.meeting IS NULL) AND run IS NULL AND meeting IS NULL",
                [],
            )?;
            connection.execute(
                "UPDATE turns SET state = 'queued', started_at = NULL, seen = NULL
                    WHERE state = 'running' AND answer IS NULL AND attempts < ?1",
                [ATTEMPTS],
            )?;
            let going_on = cut_turns(connection, at)?;
            connection.execute(
                "UPDATE turns SET state = 'failed', ended_at = ?1, failure = 'server_stopped',
                    failure_message = '' WHERE state = 'running'",
                [at],
            )?;
            for cut in going_on {
                go_on(connection, &cut, at)?;
            }
            steering::settle_all(connection)?;
            board::settle(connection, at)?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// A turn cut in the middle of what it was saying or doing, which may still go on.
struct CutTurn {
    id: TurnId,
    conversation_id: ConversationId,
    agent_id: AgentId,
    resumes: u32,
    since: i64,
}

fn cut_turns(connection: &Connection, at: i64) -> rusqlite::Result<Vec<CutTurn>> {
    let sql = "SELECT id, conversation_id, agent_id, resumes, ifnull(cut_since, started_at)
        FROM turns WHERE state = 'running' AND answer IS NOT NULL AND asked = 0
            AND resumes < ?1 AND ifnull(cut_since, started_at) > ?2
        ORDER BY id";
    connection
        .prepare_cached(sql)?
        .query_map(params![RESUMES, at.saturating_sub(RESUME_WITHIN)], |row| {
            Ok(CutTurn {
                id: TurnId(row.get(0)?),
                conversation_id: row.get(1)?,
                agent_id: row.get(2)?,
                resumes: row.get(3)?,
                since: row.get(4)?,
            })
        })?
        .collect()
}

fn go_on(connection: &Connection, cut: &CutTurn, at: i64) -> rusqlite::Result<()> {
    come_back(connection, cut.id, &cut.conversation_id, &cut.agent_id, at)?;
    let sql = "UPDATE turns SET resumes = ?3, cut_since = ?4
        WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued' AND asked = 0";
    connection.prepare_cached(sql)?.execute(params![
        cut.conversation_id,
        cut.agent_id,
        cut.resumes + 1,
        cut.since
    ])?;
    Ok(())
}

/// When a turn that comes back may start: apart from the one that came back before it.
fn slot(connection: &Connection, at: i64) -> rusqlite::Result<i64> {
    let sql = "SELECT max(resets_at) FROM turns INDEXED BY turns_apart
        WHERE state IN ('queued', 'running') AND resets_at IS NOT NULL AND resets_at > ?1";
    let last: Option<i64> = connection
        .prepare_cached(sql)?
        .query_row([at.saturating_sub(APART)], |row| row.get(0))?;
    Ok(last.map_or(at, |last| last.saturating_add(APART).max(at)))
}

/// Takes a turn up again by itself, a little apart from others that come back with it.
fn come_back(
    connection: &Connection,
    turn: TurnId,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    at: i64,
) -> rusqlite::Result<()> {
    team::again(connection, turn, conversation_id, agent_id)?;
    let not_before = slot(connection, at)?;
    let sql = "UPDATE turns SET resets_at = ?3
        WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued' AND asked = 0";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, agent_id, not_before])?;
    Ok(())
}

/// An agent already waiting stays where it is: its turn will cover the new message too.
pub(crate) fn enqueue(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    asker: &str,
) -> rusqlite::Result<()> {
    // One already in line that now answers more than one person acts for none. A bot stopped in
    // this group is not put in line at all.
    let sql = "INSERT INTO turns (conversation_id, agent_id, state, asker)
        SELECT ?1, ?2, 'queued', ?3 WHERE NOT EXISTS (SELECT 1 FROM participants
            WHERE conversation_id = ?1 AND agent_id = ?2 AND stopped)
        ON CONFLICT DO UPDATE SET asker = iif(asker = excluded.asker, asker, ''),
            resets_at = NULL, rank = NULL";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, agent_id, asker])?;
    Ok(())
}

pub(crate) fn begin(
    connection: &Connection,
    id: TurnId,
    conversation_id: ConversationId,
    agent_id: AgentId,
    answer_id: MessageId,
    at: i64,
    codex_models: Option<&[String]>,
) -> Result<StartedTurn, StoreError> {
    let sql = "SELECT ifnull(max(seq), 0) FROM messages WHERE conversation_id = ?1";
    let latest: i64 = connection
        .prepare_cached(sql)?
        .query_row([&conversation_id], |row| row.get(0))?;
    let parted = asker::part(connection, id, latest)?;
    let latest = parted.as_ref().map_or(latest, |parted| parted.until);

    let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
        VALUES (?1, ?2, ?3, ?4, '')";
    connection
        .prepare_cached(sql)?
        .execute(params![answer_id, conversation_id, agent_id, at])?;
    let answer_seq = connection.last_insert_rowid();
    let mut agent = agent_of_run(
        connection,
        &conversation_id,
        latest,
        &agent_id,
        codex_models,
    )?;
    let mut via = via(connection, &agent)?;
    let early = limits::early_spare(connection, &via, at)?;
    let spared = early.is_some();
    if let Some((spare, other)) = early {
        agent.profile.engine = spare.engine;
        agent.profile.model = spare.model;
        via = other;
    }
    let account = via.id();
    let unpriced = model_of(&agent.profile.model).0.is_some();
    let unattended = limits::unattended(connection, &conversation_id, latest)?;
    let sql = "UPDATE turns SET state = 'running', attempts = attempts + 1, started_at = ?2,
        seen = ?3, answer = ?4, account = ?5, unpriced = ?6, unattended = ?7, spare = ?8
        WHERE id = ?1";
    connection.prepare_cached(sql)?.execute(params![
        id.0, at, latest, answer_seq, account, unpriced, unattended, spared
    ])?;
    // Now that this one runs, what the second person said has a place in line of its own.
    if let Some(parted) = parted {
        enqueue(connection, &conversation_id, &agent_id, &parted.rest)?;
    }

    let folder = folder(connection, &conversation_id, &agent)?;
    let errand = match team::errand(connection, id)? {
        Some(errand) => Some(errand),
        None => apps::errand(connection, &conversation_id, latest, id, &folder)?,
    };
    let step = flows::brief(connection, id)?;
    let meeting = meetings::brief(connection, id, at)?;
    let visit = visits::of(connection, id)?;
    // What someone else asked for, and a visitor: given what it needs, and no more of the
    // conversation.
    let apart = errand.is_some() || step.is_some() || meeting.is_some() || visit.is_some();
    team::answers(connection, id, answer_seq)?;
    let asker = asker::begin(connection, id, &conversation_id, latest)?;
    // One a teammate asked for starts anew: what it was asked, and what it may do, stay out of
    // the session of the agent's own answers.
    let before = if apart {
        None
    } else {
        before(connection, &conversation_id, &agent_id, id)?
    };
    let switched = if spared {
        // Said once: the answers after it are by the same one.
        let already = before.as_ref().is_some_and(|before| before.spare);
        (!already).then(|| Switched {
            account: limits::label(&via),
            why: SwitchWhy::Little,
        })
    } else {
        switched(connection, before.as_ref(), &via)?
    };
    if let Some(switched) = &switched {
        let sql = "UPDATE messages SET switched_to = ?2, switched_why = ?3 WHERE seq = ?1";
        connection.prepare_cached(sql)?.execute(params![
            answer_seq,
            switched.account,
            switched.why
        ])?;
    }
    let Began {
        wake,
        only_news,
        resumes,
        cut_since,
        down,
        held_since,
        max_minutes,
        told_before,
    } = began(connection, id)?;
    let cut_by = match &before {
        _ if down.is_some() => down.map(|down| (CutBy::ServiceDown, down.since)),
        _ if resumes > 0 => cut_since.map(|since| (CutBy::ServerStopped, since)),
        Some(Cut {
            answer: Some(_),
            limited: true,
            started_at,
            ..
        }) => Some((CutBy::UsageLimit, *started_at)),
        _ => None,
    };
    let interrupted = match cut_by {
        Some((why, since)) => interrupted(connection, &conversation_id, &agent_id, why, since)?,
        None => None,
    };
    // What the server cut may not be in the session: it starts anew from what is kept here.
    let anew = matches!(
        interrupted,
        Some(Interrupted {
            why: CutBy::ServerStopped,
            ..
        })
    );
    let kept = if apart || anew {
        None
    } else {
        session(connection, &conversation_id, &agent, &via, &asker, at)?
    };
    let (session, seen, briefing) = match kept {
        Some(kept) => (Some(kept.session), Some(kept.seen), kept.briefing),
        None => (None, None, None),
    };
    // What a summary left stands in for the messages it covers.
    let (news, recalled) = if let Some(visit) = visit {
        let told = news(
            connection,
            &conversation_id,
            &agent_id,
            None,
            visit.since - 1,
            latest,
        )?;
        (told, None)
    } else if session.is_none() && !apart {
        resting::from_the_start(connection, &conversation_id, &agent_id, &asker, latest)?
    } else {
        let news = news(connection, &conversation_id, &agent_id, seen, 0, latest)?;
        (news, None)
    };
    let files = match visit {
        Some(_) => Vec::new(),
        None => attachments::for_turn(
            connection,
            &conversation_id,
            &agent_id,
            id,
            session.is_some(),
        )?,
    };
    let sql = "SELECT routine IS NOT NULL FROM messages
        WHERE conversation_id = ?1 AND agent_id IS NULL AND seq <= ?2 ORDER BY seq DESC LIMIT 1";
    let routine = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, latest], |row| row.get(0))
        .optional()?
        .unwrap_or(false);
    let unfinished = approvals::take_unfinished(connection, &conversation_id, &agent_id, id)?;
    let waiting = approvals::waiting_elsewhere(connection, &conversation_id, &agent_id, id, at)?;
    let beside = if apart {
        Vec::new()
    } else {
        team::take_beside(connection, &conversation_id, &agent_id)?
    };
    let held = split_rows::ceiling(connection, &conversation_id)?;
    Ok(StartedTurn {
        held,
        visit,
        joined: Vec::new(),
        wake,
        only_news,
        told_before,
        id,
        routine,
        alone: unattended || step.is_some(),
        held_since,
        max_minutes,
        files,
        news,
        recalled,
        seen: seen_folders::of(connection, &agent_id)?,
        answer: Message {
            open: true,
            switched,
            asked: team::asked_by(connection, answer_seq)?,
            news: watches::news_in(connection, id)?.map(Box::new),
            ..Message::plain(answer_id, Some(agent_id.clone()), at, String::new())
        },
        errand,
        beside,
        step,
        meeting,
        answered: approvals::tell(connection, &conversation_id, &agent_id)?,
        conversation_id,
        agent,
        folder,
        via,
        session,
        briefing,
        interrupted,
        unfinished,
        waiting,
        down,
    })
}

/// What the row of a turn that begins already says of it.
struct Began {
    wake: Option<String>,
    /// A routine that only speaks when there is news.
    only_news: bool,
    resumes: u32,
    cut_since: Option<i64>,
    down: Option<Down>,
    held_since: Option<i64>,
    max_minutes: Option<u32>,
    /// What its routine, which remembers, told the last time.
    told_before: Option<String>,
}

fn began(connection: &Connection, id: TurnId) -> rusqlite::Result<Began> {
    let sql = "SELECT wake, EXISTS (SELECT 1 FROM routine_runs r
            JOIN routines o ON o.id = r.routine_id WHERE r.turn = turns.id AND o.only_news),
            resumes, cut_since, down_since, down_tries, held_since,
            -- A run of a routine, by itself or through its flow, has a time it may take.
            (SELECT ifnull(o.max_minutes, ?2) FROM routines o WHERE o.id = coalesce(
                (SELECT routine_id FROM flow_runs WHERE id = turns.run),
                (SELECT r.routine_id FROM routine_runs r WHERE r.message =
                    (SELECT max(m.seq) FROM messages m
                        WHERE m.conversation_id = turns.conversation_id AND m.agent_id IS NULL)))),
            (SELECT iif(o.agent_id = turns.agent_id, o.last_told, (SELECT b.last_told
                    FROM routine_bots b
                    WHERE b.routine_id = o.id AND b.agent_id = turns.agent_id))
                FROM routine_runs r JOIN routines o ON o.id = r.routine_id
                WHERE r.turn = turns.id AND o.remember)
        FROM turns WHERE id = ?1";
    let params = params![id.0, routines::MOST_MINUTES];
    connection.prepare_cached(sql)?.query_row(params, |row| {
        let tries = row.get(5)?;
        Ok(Began {
            wake: row.get(0)?,
            only_news: row.get(1)?,
            resumes: row.get(2)?,
            cut_since: row.get(3)?,
            down: row
                .get::<_, Option<i64>>(4)?
                .map(|since| Down { since, tries }),
            held_since: row.get(6)?,
            max_minutes: row.get(7)?,
            told_before: row.get(8)?,
        })
    })
}

fn via(connection: &Connection, agent: &Agent) -> rusqlite::Result<Via> {
    accounts::via(connection, agent.profile.engine, &agent.profile.model)
}

/// The turn of an agent in a conversation before the one that begins.
struct Cut {
    answer: Option<i64>,
    /// A usage limit ended it.
    limited: bool,
    account: Option<String>,
    /// The spare one answered it.
    spare: bool,
    started_at: i64,
}

fn before(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    id: TurnId,
) -> rusqlite::Result<Option<Cut>> {
    let sql = "SELECT answer, failure IS ?4, account, spare, ifnull(started_at, 0) FROM turns
        WHERE conversation_id = ?1 AND agent_id = ?2 AND id < ?3 AND asked = 0
        ORDER BY id DESC LIMIT 1";
    let limit = FailureKind::QuotaExceeded;
    connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, agent_id, id.0, limit], |row| {
            Ok(Cut {
                answer: row.get(0)?,
                limited: row.get(1)?,
                account: row.get(2)?,
                spare: row.get(3)?,
                started_at: row.get(4)?,
            })
        })
        .optional()
}

/// What to say when the answer before was made with another account of the same tool, so that
/// this one starts from the history kept here.
fn switched(
    connection: &Connection,
    before: Option<&Cut>,
    via: &Via,
) -> rusqlite::Result<Option<Switched>> {
    let Some(cut) = before else {
        return Ok(None);
    };
    if cut.spare {
        return Ok(Some(Switched {
            account: limits::label(via),
            why: SwitchWhy::Back,
        }));
    }
    let Via::Account(account) = via else {
        return Ok(None);
    };
    let Some(earlier) = &cut.account else {
        return Ok(None);
    };
    let sql = "SELECT EXISTS (SELECT 1 FROM accounts
        WHERE id = ?1 AND id <> ?2 AND engine = ?3)";
    let is_other: bool = connection
        .prepare_cached(sql)?
        .query_row(params![earlier, account.id, account.engine], |row| {
            row.get(0)
        })?;
    Ok(is_other.then(|| Switched {
        account: limits::label(via),
        why: if cut.limited {
            SwitchWhy::Limit
        } else {
            SwitchWhy::Changed
        },
    }))
}

/// The bot as the run that answers up to a message works: a run of a routine with a model of its
/// own is of it, while it exists. A limit is weighed for that model too.
pub(crate) fn agent_of_run(
    connection: &Connection,
    conversation_id: &ConversationId,
    latest: i64,
    agent_id: &AgentId,
    codex_models: Option<&[String]>,
) -> Result<Agent, StoreError> {
    let mut agent = agent(connection, agent_id)?;
    if let Some(own) = routines::model_of_run(connection, conversation_id, latest, agent_id)?
        && exists(connection, &own, codex_models)?
    {
        agent.profile.engine = own.engine;
        agent.profile.model = own.model;
        agent.profile.effort = own.effort;
    }
    Ok(agent)
}

/// Whether a model can still be worked with: its service or tool is there and on, and still
/// offers it. Of Codex, when it is known which it has.
fn exists(
    connection: &Connection,
    own: &RoutineModel,
    codex_models: Option<&[String]>,
) -> rusqlite::Result<bool> {
    let name = model_of(&own.model).1;
    let offers = |models: &[String]| models.iter().any(|one| one == name);
    Ok(match accounts::via(connection, own.engine, &own.model)? {
        Via::Gone | Via::Off(_) => false,
        Via::Provider(provider) => offers(&provider.models),
        Via::Tool(tool) => name.is_empty() || offers(&tool.models),
        Via::Account(_) => own.engine != Engine::Codex || codex_models.is_none_or(offers),
    })
}

/// What the answers of an agent cut since a time had done, or `None` when they did nothing and
/// the agent is not to be told.
fn interrupted(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    why: CutBy,
    since: i64,
) -> rusqlite::Result<Option<Interrupted>> {
    let sql = "SELECT s.kind, s.target, s.status FROM steps s JOIN messages m ON m.seq = s.message
        WHERE m.conversation_id = ?1 AND m.agent_id = ?2 AND m.at >= ?3 ORDER BY s.rowid";
    let mut query = connection.prepare_cached(sql)?;
    let steps = query.query_map(params![conversation_id, agent_id, since], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let (mut done, mut unfinished) = (Vec::new(), Vec::new());
    for step in steps {
        let (kind, target, status) = step?;
        match status {
            StepStatus::Done => done.push((kind, target)),
            StepStatus::Running | StepStatus::Failed => unfinished.push((kind, target)),
            // The person said no to it.
            StepStatus::Refused => {}
        }
    }
    // One that went down with the server is told even when it had only said something.
    let worth = why != CutBy::ServiceDown || !done.is_empty() || !unfinished.is_empty();
    Ok(worth.then_some(Interrupted {
        why,
        done,
        unfinished,
        said: String::new(),
    }))
}

struct Session {
    session: String,
    /// The last message it knows.
    seen: i64,
    briefing: Option<KeptBriefing>,
}

/// The session to continue. One of another engine, account or service means nothing to this one.
fn session(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent: &Agent,
    via: &Via,
    asker: &str,
    at: i64,
) -> rusqlite::Result<Option<Session>> {
    // One that read the things of one person is not continued for another.
    let sql = format!(
        "SELECT session, seen, {} FROM sessions
            WHERE conversation_id = ?1 AND agent_id = ?2 AND engine = ?3 AND account = ?4
                AND session <> '' AND asker = ?5",
        briefing::COLUMNS
    );
    connection
        .prepare_cached(&sql)?
        .query_row(
            params![
                conversation_id,
                agent.id,
                agent.profile.engine,
                via.id(),
                asker
            ],
            |row| {
                Ok(Session {
                    session: row.get(0)?,
                    seen: row.get(1)?,
                    briefing: briefing::read(row, 2, at)?,
                })
            },
        )
        .optional()
}

/// Where the agent works in a conversation.
pub(crate) fn folder(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent: &Agent,
) -> rusqlite::Result<String> {
    let folder = match &agent.profile.folder {
        Some(folder) => folder.clone(),
        None => {
            let sql = "SELECT p.path FROM conversations c JOIN projects p ON p.id = c.project_id
                WHERE c.id = ?1";
            connection
                .prepare_cached(sql)?
                .query_row([conversation_id], |row| row.get(0))?
        }
    };
    seen_folders::kept(connection, &agent.id, folder)
}

/// The latest messages up to `until`, after `after` when the agent is told from the start.
/// After `seen`, it does not need its own.
pub(crate) fn news(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    seen: Option<i64>,
    after: i64,
    until: i64,
) -> rusqlite::Result<Vec<Line>> {
    // A person is named only while more than one ever entered; NULL is the owner.
    // What an app wrote is signed with its name, and is no word of a person.
    let sql = "SELECT ifnull(a.name, ifnull(m.app, nullif(p.name, ''))),
            a.id IS NULL AND m.app IS NULL, m.text, m.seq, ifnull(m.place, m.seq)
        FROM messages m LEFT JOIN agents a ON a.id = m.agent_id
            LEFT JOIN people p ON m.agent_id IS NULL AND p.id = ifnull(m.person_id, 'owner')
                AND EXISTS (SELECT 1 FROM people WHERE role <> 'owner')
        WHERE m.conversation_id = ?1 AND m.seq > ifnull(?3, ?6) AND m.seq <= ?4 AND m.text <> ''
            -- What it answered apart, its session never heard.
            AND (?3 IS NULL OR (m.agent_id IS NOT ?2 OR m.apart) AND NOT (m.heard AND m.read_by IS ?2)
                -- What it asked a teammate for, it was already given.
                AND NOT EXISTS (SELECT 1 FROM handoffs
                    WHERE message = m.seq AND from_agent = ?2 AND delivered = 1)
                -- What it answered apart from the session, the session does not have.
                OR m.seq IN (SELECT answer FROM turns
                    WHERE conversation_id = ?1 AND agent_id = ?2 AND forked))
        ORDER BY m.seq DESC LIMIT ?5";
    let mut lines = connection
        .prepare_cached(sql)?
        .query_map(
            params![conversation_id, agent_id, seen, until, CATCH_UP, after],
            |row| {
                let mut line = Line {
                    author: row.get(0)?,
                    by_person: row.get(1)?,
                    text: row.get(2)?,
                };
                if line.by_person {
                    conversing::with_asides(connection, row.get(3)?, &mut line.text)?;
                }
                Ok((row.get::<_, i64>(4)?, line))
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // In the order said, but for what the person moved while it waited.
    lines.sort_unstable_by_key(|(place, _)| *place);
    Ok(lines.into_iter().map(|(_, line)| line).collect())
}

fn finish(
    connection: &Connection,
    turn: TurnId,
    engine: Engine,
    end: &TurnEnd,
) -> Result<bool, StoreError> {
    let sql = "SELECT t.conversation_id, t.agent_id, t.answer, t.seen, c.removed_at IS NOT NULL,
            t.account, t.meeting_part
        FROM turns t JOIN conversations c ON c.id = t.conversation_id
        WHERE t.id = ?1 AND (t.state = 'running' OR c.removed_at IS NOT NULL)";
    // A deleted conversation no longer has the answer.
    let (conversation_id, agent_id, answer, seen, removed, account, part): (
        ConversationId,
        AgentId,
        Option<i64>,
        i64,
        bool,
        Option<String>,
        Option<MeetingPart>,
    ) = connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })
        .optional()?
        .ok_or(StoreError::NotFound("running turn"))?;

    let sql = "SELECT EXISTS (SELECT 1 FROM approvals WHERE turn = ?1 AND answer IS NULL)";
    let still_asking: bool = connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| row.get(0))?;
    let (state, failure) = match &end.result {
        _ if removed => (TurnState::Stopped, None),
        TurnResult::Done => (TurnState::Done, None),
        TurnResult::Stopped => (TurnState::Stopped, None),
        // Answered while the turn was ending.
        TurnResult::Waiting if !still_asking => (TurnState::Done, None),
        TurnResult::Waiting => (TurnState::Waiting, None),
        TurnResult::Failed(failure) => (TurnState::Failed, Some(failure)),
        TurnResult::Paused(failure) => (TurnState::Paused, Some(failure)),
    };
    let sql = "UPDATE turns SET state = ?2, ended_at = ?3, failure = ?4, failure_message = ?5,
        input_tokens = ?6, cached_input_tokens = ?7, output_tokens = ?8, cost_usd = ?9,
        cost_estimated = ?10, resets_at = ?11, down_since = ?12, down_tries = ?13, aside = 0,
        waited_ms = max(started_at - ifnull(queued_at, started_at), 0), opened_ms = ?14,
        thought_ms = ?15, tools_ms = ?16,
        wrote_ms = max(?3 - started_at - ?14 - ?15 - ?16, 0),
        context_tokens = ?17, window_tokens = ?18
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
        end.usage.estimated,
        failure.and_then(|failure| failure.resets_at),
        end.down.map(|down| down.since),
        end.down.map_or(0, |down| down.tries),
        end.spent.opened,
        end.spent.thought,
        end.spent.tools,
        end.context,
        end.window,
    ])?;
    if removed {
        return Ok(true);
    }

    let sql = "SELECT quiet, forgot, silent FROM turns WHERE id = ?1";
    let (quiet, forgot, silent): (bool, bool, bool) = connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    let silent = silent && state == TurnState::Done;
    let quiet = quiet && state == TurnState::Done;
    let sql = "UPDATE steps SET status = 'failed' WHERE message = ?1 AND status = 'running'";
    connection.prepare_cached(sql)?.execute([answer])?;
    // With work of it still going on beside, what it was allowed is still in use.
    let sql = "SELECT EXISTS (SELECT 1 FROM turns
        WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'running')";
    let still_at_work: bool = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, agent_id], |row| row.get(0))?;
    if !still_at_work {
        approvals::forget_unused(connection, &conversation_id, &agent_id)?;
    }
    if state != TurnState::Waiting {
        approvals::end_request(connection, turn)?;
    }
    if !still_at_work {
        approvals::cut_short(connection, &conversation_id, &agent_id)?;
    }
    // Before what was said to it is forgotten.
    let asker = asker::now(connection, turn)?;
    close_answer(connection, answer, &end.text)?;
    steering::settle(
        connection,
        turn,
        state == TurnState::Stopped,
        end.session.is_some(),
    )?;
    // What it read of the others is read again next time, with what it did not say. A turn of a
    // meeting was given only its part of it, which is nothing to go on from.
    let unkept = silent || part.is_some();
    if let (Some(session), Some(account), false, false) = (&end.session, &account, forgot, unkept) {
        let sql = "INSERT INTO sessions (conversation_id, agent_id, engine, session, seen,
                account, asker, rules, memory, heard_rules, heard_memory, used_at, quiet_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) ON CONFLICT DO UPDATE
            SET engine = excluded.engine, session = excluded.session, seen = excluded.seen,
                account = excluded.account, asker = excluded.asker, rules = excluded.rules,
                memory = excluded.memory, heard_rules = excluded.heard_rules,
                heard_memory = excluded.heard_memory, used_at = excluded.used_at,
                quiet_at = excluded.quiet_at,
                summary = CASE WHEN sessions.asker = excluded.asker THEN sessions.summary END,
                recap = CASE WHEN sessions.asker = excluded.asker THEN sessions.recap END";
        let [rules, memory, heard_rules, heard_memory] = briefing::columns(end.briefing.as_ref());
        connection.prepare_cached(sql)?.execute(params![
            conversation_id,
            agent_id,
            engine,
            session,
            seen,
            account,
            asker,
            rules,
            memory,
            heard_rules,
            heard_memory,
            end.at,
            end.summarize_at
        ])?;
    }
    touch(connection, &conversation_id, end.at)?;
    if part == Some(MeetingPart::Prepare) {
        // What was prepared is notes of the bot, not something said.
        if state == TurnState::Done {
            meetings::keep_notes(connection, turn, &end.text)?;
        }
        routines::leave_quietly(connection, turn)?;
        board::settle(connection, end.at)?;
    } else if quiet {
        // Nothing happened that anyone is to hear of.
        routines::leave_quietly(connection, turn)?;
        board::settle(connection, end.at)?;
    } else if silent {
        care::leave_silently(connection, turn)?;
        board::settle(connection, end.at)?;
    } else if !end.retried {
        board::settle(connection, end.at)?;
        automations::note_end(connection, turn, state, &asker, &end.text, end.at)?;
    }
    Ok(false)
}

/// Writes the whole of an answer. One without any text leaves no message behind.
pub(crate) fn close_answer(
    connection: &Connection,
    seq: Option<i64>,
    text: &str,
) -> rusqlite::Result<()> {
    if text.is_empty() {
        // One that did something or asks something stays.
        let sql = "DELETE FROM messages WHERE seq = ?1 AND card IS NULL
            AND seq NOT IN (SELECT message FROM steps WHERE message = ?1)
            AND seq NOT IN (SELECT message FROM approvals WHERE message = ?1)";
        connection.prepare_cached(sql)?.execute([seq])?;
    } else {
        let sql = "UPDATE messages SET text = ?2 WHERE seq = ?1";
        connection
            .prepare_cached(sql)?
            .execute(params![seq, text])?;
    }
    Ok(())
}

fn read_failure(
    row: &Row<'_>,
    first: usize,
    resets_at: usize,
) -> rusqlite::Result<Option<Failure>> {
    let Some(kind) = row.get(first)? else {
        return Ok(None);
    };
    Ok(Some(Failure {
        kind,
        message: row.get(first + 1)?,
        resets_at: row.get(resets_at)?,
    }))
}
