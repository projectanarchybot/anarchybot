//! What the agents asked the person to allow, and what was answered. The first answer counts.

use rusqlite::{Connection, OptionalExtension, Params, Row, params};

use crate::{
    AgentId, Answer, Answered, Approval, ApprovalId, Asked, ConversationId, Exact, FlowRunId,
    MessageId, PersonId, RequestOrigin, Sight, StepKind, Store, StoreError, TELL_WAITING, TurnId,
    access::seen, asker, board, conversations::listed, flows, team,
};

const SELECT_ASKED: &str = "SELECT c.project_id, c.title, a.conversation_id, m.id, a.agent_id,
    a.asked_at, a.id, a.kind, a.target, a.command, a.reason, a.expires_at, a.answer, a.answered_at,
    a.person_id, a.each_time, a.cost, a.proof,
    (SELECT json_group_array(text) FROM
        (SELECT text FROM explanations WHERE approval_id = a.id ORDER BY place)),
    a.weight, a.said, a.worked,
    (SELECT o.name FROM routine_runs u JOIN routines o ON o.id = u.routine_id
        WHERE u.turn = a.turn LIMIT 1),
    (SELECT r.name FROM turns t JOIN flow_runs r ON r.id = t.run WHERE t.id = a.turn),
    (SELECT t.asker FROM turns t WHERE t.id = a.turn),
    a.weight = 'hold' AND EXISTS (SELECT 1 FROM chats)
    FROM approvals a JOIN conversations c ON c.id = a.conversation_id
    JOIN messages m ON m.seq = a.message";

/// A request being made.
#[derive(Debug, Clone)]
pub struct Ask {
    pub message_id: MessageId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    pub turn: TurnId,
    pub exact: Exact,
    /// Still without an answer.
    pub approval: Approval,
    /// The page a last button is on, as JPEG in base64.
    pub picture: Option<String>,
    /// Whether somebody who answers for an absent person may answer it.
    pub delegable: bool,
    pub at: i64,
}

/// What came of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    /// How the request stands now.
    pub asked: Asked,
    /// Whether this answer is the one that counted.
    pub counted: bool,
}

impl Store {
    /// Keeps a request. An identical one still unanswered gives way to it, when it is of the same
    /// conversation. `None`, and nothing kept, when the same person already has that very request
    /// of the bot waiting in another one: its answer is for it alone.
    ///
    /// # Errors
    ///
    /// Fails when there is no such message.
    pub async fn ask(&self, ask: Ask) -> Result<Option<Asked>, StoreError> {
        let change = move |connection: &Connection| {
            let Ask {
                message_id,
                conversation_id,
                agent_id,
                turn,
                exact,
                approval,
                picture,
                delegable,
                at,
            } = ask;
            // Looked for in the change that would keep it, so that of two at once only one is.
            if waits_elsewhere(connection, &conversation_id, &agent_id, turn, &exact, at)? {
                return Ok(None);
            }
            let sql = "UPDATE approvals SET answer = 'expired', answered_at = ?6, told = 1
                WHERE conversation_id = ?1 AND agent_id = ?2 AND folder = ?3 AND tool = ?4
                    AND input = ?5 AND answer IS NULL";
            connection.prepare_cached(sql)?.execute(params![
                conversation_id,
                agent_id,
                exact.folder,
                exact.tool,
                exact.input,
                at
            ])?;
            let sql = "INSERT INTO approvals (id, message, conversation_id, agent_id, turn, folder,
                    tool, input, kind, target, command, reason, asked_at, expires_at, picture,
                    each_time, cost, proof, weight, delegable)
                SELECT ?1, seq, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
                    ?19, ?20
                FROM messages WHERE id = ?2";
            connection.prepare_cached(sql)?.execute(params![
                approval.id,
                message_id,
                conversation_id,
                agent_id,
                turn.0,
                exact.folder,
                exact.tool,
                exact.input,
                approval.kind,
                approval.target,
                approval.command,
                approval.reason,
                at,
                approval.expires_at,
                picture,
                approval.each_time,
                approval.cost,
                approval.proof,
                approval.weight,
                delegable,
            ])?;
            board::settle(connection, at)?;
            one(connection, &approval.id).map(Some)
        };
        self.writer.write(change).await
    }

    /// The picture of a request still waiting, and the conversation it is of.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn approval_picture(
        &self,
        id: ApprovalId,
    ) -> Result<Option<(ConversationId, String)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT conversation_id, picture FROM approvals
                WHERE id = ?1 AND picture IS NOT NULL";
            let found = connection
                .prepare_cached(sql)?
                .query_row(params![id], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            Ok(found)
        })
        .await
    }

    /// A request still waiting for its answer, with the turn that made it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting_request(
        &self,
        id: ApprovalId,
    ) -> Result<Option<(TurnId, Asked)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT turn FROM approvals WHERE id = ?1 AND answer IS NULL";
            let turn = connection
                .prepare_cached(sql)?
                .query_row([&id], |row| row.get(0).map(TurnId))
                .optional()?;
            turn.map(|turn| Ok((turn, one(connection, &id)?)))
                .transpose()
        })
        .await
    }

    /// The request a thumbs up on this message answers: an e-mail about to be sent, still
    /// waiting, and the latest thing its bot asked in the conversation with nothing else of it
    /// waiting. In doubt there is none, and the sign is only a sign.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn thumbed_request(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        now: i64,
    ) -> Result<Option<ApprovalId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT a.id FROM approvals a JOIN messages m ON m.seq = a.message
                WHERE a.conversation_id = ?1 AND m.id = ?2 AND a.answer IS NULL
                    AND a.expires_at > ?3 AND a.kind = ?4 AND a.target = 'mail_send'
                    AND NOT EXISTS (SELECT 1 FROM approvals o
                        WHERE o.conversation_id = ?1 AND o.agent_id = a.agent_id
                            AND o.rowid <> a.rowid
                            AND (o.answer IS NULL OR o.rowid > a.rowid))";
            let found = connection
                .prepare_cached(sql)?
                .query_row(
                    params![conversation_id, message_id, now, StepKind::Tool],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(found)
        })
        .await
    }

    /// The yes by which the person already allowed exactly this, now marked as started. A
    /// "yes, once" is spent by asking, and with `once` an "always" is no more than that, and one
    /// for the request of `turn` counts for nothing: what leaves is asked each time. So is what was started and not seen to end, until they say yes
    /// again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn allowed(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        exact: Exact,
        once: bool,
        standing: bool,
        turn: Option<TurnId>,
    ) -> Result<Option<ApprovalId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT id, answer FROM approvals a
                WHERE conversation_id = ?1 AND agent_id = ?2 AND tool = ?4 AND folder = ?3
                    AND input = ?5 AND NOT revoked AND (answer = 'always' AND NOT ?6 AND ?8
                        OR answer IN ('once', 'always') AND used = 0
                        OR answer = 'turn' AND turn = ?7 AND used = 0 AND NOT ?6)
                    AND NOT EXISTS (SELECT 1 FROM approvals x
                        WHERE x.conversation_id = ?1 AND x.agent_id = ?2 AND x.tool = ?4
                            AND x.folder = ?3 AND x.input = ?5 AND x.unfinished NOT IN (0, 1)
                            AND x.rowid >= a.rowid)
                ORDER BY answer LIMIT 1";
            let grant: Option<(ApprovalId, Answer)> = connection
                .prepare_cached(sql)?
                .query_row(
                    params![
                        conversation_id,
                        agent_id,
                        exact.folder,
                        exact.tool,
                        exact.input,
                        once,
                        turn.map(|turn| turn.0),
                        standing
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            if let Some((id, answer)) = &grant {
                if once || *answer == Answer::Once {
                    spend(connection, id)?;
                } else if *answer == Answer::Always {
                    // Having served the request it was given for, it is no longer an unused yes,
                    // which would serve one from outside too.
                    let sql = "UPDATE approvals SET used = 1, uses = max(uses, 0) + 1
                        WHERE id = ?1";
                    connection.prepare_cached(sql)?.execute([id])?;
                }
                start(connection, id)?;
            }
            Ok(grant.map(|(id, _)| id))
        };
        self.writer.write(change).await
    }

    /// What was allowed by this yes ran to its end, well or not. Returns the request as it
    /// stands.
    ///
    /// # Errors
    ///
    /// Fails when there is no such request, or the database cannot be written.
    pub async fn action_ended(&self, id: ApprovalId, worked: bool) -> Result<Asked, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE approvals SET unfinished = 0, worked = ?2 WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![id, worked])?;
            one(connection, &id)
        };
        self.writer.write(change).await
    }

    /// Keeps what the person wrote with the no they are about to give. Nothing, when the request
    /// was already answered.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn say_why(&self, id: ApprovalId, why: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE approvals SET said = ?2 WHERE id = ?1 AND answer IS NULL";
            connection.prepare_cached(sql)?.execute(params![id, why])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether the person said no, and why, to exactly this, and wrote nothing in the
    /// conversation since: it is not asked of them again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn refused_with_why(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        exact: Exact,
    ) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM approvals a
                WHERE a.conversation_id = ?1 AND a.agent_id = ?2 AND a.folder = ?3 AND a.tool = ?4
                    AND a.input = ?5 AND a.answer = 'refuse' AND a.said IS NOT NULL
                    AND NOT EXISTS (SELECT 1 FROM messages m WHERE m.conversation_id = ?1
                        AND m.agent_id IS NULL AND m.at > a.answered_at))";
            let found = connection.prepare_cached(sql)?.query_row(
                params![
                    conversation_id,
                    agent_id,
                    exact.folder,
                    exact.tool,
                    exact.input
                ],
                |row| row.get(0),
            )?;
            Ok(found)
        })
        .await
    }

    /// The bot heard as it happened that a request ran out of time: it is not told again.
    pub fn expiry_heard(&self, id: ApprovalId) {
        self.writer.write_later(move |connection| {
            let sql = "UPDATE approvals SET told = 1 WHERE id = ?1";
            connection.prepare_cached(sql)?.execute([&id])?;
            Ok(())
        });
    }

    /// Takes what an agent was allowed to do in a conversation, and was not seen to end, as
    /// cut short.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn actions_cut(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Result<(), StoreError> {
        let change =
            move |connection: &Connection| Ok(cut_short(connection, &conversation_id, &agent_id)?);
        self.writer.write(change).await
    }

    /// Answers a request. One whose time has passed stands as expired.
    ///
    /// `live` says that the turn that asked is still there and will hear it. Otherwise the agent
    /// goes back to the queue to be told. `by` is who of the people answered, the owner when
    /// absent.
    ///
    /// # Errors
    ///
    /// Fails when there is no such request.
    pub async fn answer(
        &self,
        id: ApprovalId,
        answer: Answer,
        by: Option<PersonId>,
        live: bool,
        at: i64,
    ) -> Result<Settled, StoreError> {
        let change = move |connection: &Connection| {
            let allows = matches!(answer, Answer::Once | Answer::Always | Answer::Turn);
            if allows && flows::undecided(connection, &id)? {
                return Err(StoreError::Refused("choose which way to go".to_owned()));
            }
            // One whose time had passed was answered by nobody.
            let sql = "UPDATE approvals SET answered_at = ?3,
                    answer = CASE WHEN expires_at > ?3 THEN ?2 ELSE 'expired' END,
                    person_id = CASE WHEN expires_at > ?3 THEN ?4 END
                WHERE id = ?1 AND answer IS NULL";
            let counted = connection
                .prepare_cached(sql)?
                .execute(params![id, answer, at, by])?
                > 0;
            let asked = one(connection, &id)?;
            if counted {
                if live {
                    // It hears the answer now, and what it may do it does now.
                    let sql = "UPDATE approvals SET told = 1 WHERE id = ?1";
                    connection.prepare_cached(sql)?.execute([&id])?;
                    // What holds for the rest of the request is not used up by this one.
                    if answer != Answer::Turn {
                        spend(connection, &id)?;
                    }
                    if allows {
                        start(connection, &id)?;
                    }
                } else if tells_waiting(&asked) {
                    // The server itself does what was allowed: no bot goes back to the queue.
                    let sql = "UPDATE approvals SET told = 1 WHERE id = ?1";
                    connection.prepare_cached(sql)?.execute([&id])?;
                } else {
                    release(connection, &asked, at)?;
                    if answer == Answer::Turn {
                        move_to_next_turn(connection, &id)?;
                    }
                }
                board::settle(connection, at)?;
            }
            Ok(Settled { asked, counted })
        };
        self.writer.write(change).await
    }

    /// Ends the requests whose time has passed. Returns them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn expire(&self, at: i64) -> Result<Vec<Asked>, StoreError> {
        let change = move |connection: &Connection| {
            let mut expired = many(
                connection,
                "a.answer IS NULL AND a.expires_at <= ?1 ORDER BY a.asked_at",
                [at],
            )?;
            for asked in &mut expired {
                let sql = "UPDATE approvals SET answer = 'expired', answered_at = ?2
                    WHERE id = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![asked.approval.id, at])?;
                if !tells_waiting(asked) {
                    give_up(connection, &asked.approval.id, at)?;
                }
                asked.approval.answer = Some(Answer::Expired);
                asked.answered_at = Some(at);
            }
            board::settle(connection, at)?;
            Ok(expired)
        };
        self.writer.write(change).await
    }

    /// When the next request expires.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_expiry(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT min(expires_at) FROM approvals WHERE answer IS NULL";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// Every request waiting for anybody, the oldest first. For the server alone: a person is
    /// shown [`Self::seen_requests`].
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting_requests(&self) -> Result<Vec<Asked>, StoreError> {
        self.read(|connection| {
            let which = "a.answer IS NULL AND c.unkept_of IS NULL ORDER BY a.asked_at";
            Ok(many(connection, which, [])?)
        })
        .await
    }

    /// One request, as it stands.
    ///
    /// # Errors
    ///
    /// Fails when there is none of that name.
    pub async fn request(&self, id: ApprovalId) -> Result<Asked, StoreError> {
        self.read(move |connection| one(connection, &id)).await
    }

    /// The requests waiting in the conversations a person sees, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn seen_requests(&self, sight: Sight) -> Result<Vec<Asked>, StoreError> {
        self.read(move |connection| {
            let seen = seen("c", 1);
            let which =
                format!("a.answer IS NULL AND c.unkept_of IS NULL AND {seen} ORDER BY a.asked_at");
            Ok(many(connection, &which, [sight])?)
        })
        .await
    }

    /// The latest requests no longer waiting, the newest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn settled_requests(
        &self,
        most: u32,
        sight: Sight,
    ) -> Result<Vec<Asked>, StoreError> {
        self.read(move |connection| {
            let seen = seen("c", 2);
            let which = format!(
                "a.answer IS NOT NULL AND c.unkept_of IS NULL AND {seen}
                ORDER BY a.answered_at DESC, a.rowid DESC LIMIT ?1"
            );
            Ok(many(connection, &which, params![most, sight])?)
        })
        .await
    }
}

/// Whether whom `turn` answers has this very request of the bot waiting in another conversation.
fn waits_elsewhere(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    turn: TurnId,
    exact: &Exact,
    at: i64,
) -> rusqlite::Result<bool> {
    let person = asker::now(connection, turn)?;
    if person == asker::NOBODY {
        return Ok(false);
    }
    let sql = "SELECT turn FROM approvals
        WHERE agent_id = ?1 AND conversation_id <> ?2 AND folder = ?3 AND tool = ?4
            AND input = ?5 AND answer IS NULL AND expires_at > ?6 AND turn IS NOT NULL";
    let turns = connection
        .prepare_cached(sql)?
        .query_map(
            params![
                agent_id,
                conversation_id,
                exact.folder,
                exact.tool,
                exact.input,
                at
            ],
            |row| row.get(0).map(TurnId),
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for other in turns {
        if asker::now(connection, other)? == person {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Requests of other conversations told to a bot at once.
const MOST_TOLD: usize = 5;

/// What the bot asked in other conversations that still waits, as `tool target`, for whom `turn`
/// answers: what that same person asked and may see. Nothing for a guest or for who only looks.
pub(crate) fn waiting_elsewhere(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    turn: TurnId,
    at: i64,
) -> rusqlite::Result<Vec<String>> {
    let person = asker::now(connection, turn)?;
    let seen = seen("c", 1);
    let sql = format!(
        "SELECT a.turn, a.tool || ' ' || ifnull(a.command, a.target)
        FROM approvals a JOIN conversations c ON c.id = a.conversation_id
        WHERE a.answer IS NULL AND a.agent_id = ?2 AND a.conversation_id <> ?3
            AND a.expires_at > ?4 AND a.turn IS NOT NULL AND c.unkept_of IS NULL AND {seen}
            AND EXISTS (SELECT 1 FROM people p WHERE p.id = ?1 AND p.guest_of IS NULL
                AND p.role <> 'viewer')
        ORDER BY a.asked_at DESC, a.rowid DESC"
    );
    let found = connection
        .prepare_cached(&sql)?
        .query_map(params![person, agent_id, conversation_id, at], |row| {
            Ok((TurnId(row.get(0)?), row.get(1)?))
        })?
        .collect::<rusqlite::Result<Vec<(TurnId, String)>>>()?;
    let mut told = Vec::new();
    for (other, line) in found {
        if told.len() < MOST_TOLD && asker::now(connection, other)? == person {
            told.push(line);
        }
    }
    Ok(told)
}

/// The latest request of a message.
pub(crate) fn latest_of(
    connection: &Connection,
    message: i64,
) -> rusqlite::Result<Option<Approval>> {
    // One that still waits comes before what was answered after it was asked.
    let which = "a.message = ?1 ORDER BY a.answer IS NULL DESC, a.rowid DESC LIMIT 1";
    let found = many(connection, which, [message])?;
    Ok(found.into_iter().next().map(|asked| asked.approval))
}

/// The waiting requests nobody was told of, which now count as told.
pub(crate) fn take_unannounced(connection: &Connection) -> rusqlite::Result<Vec<Asked>> {
    let waiting = many(connection, "a.announced = 0 AND a.answer IS NULL", [])?;
    let sql = "UPDATE approvals SET announced = 1 WHERE announced = 0";
    connection.prepare_cached(sql)?.execute([])?;
    Ok(waiting)
}

/// Ends the requests an agent is waiting on in a conversation, or everywhere.
pub(crate) fn cancel(
    connection: &Connection,
    conversation_id: Option<&ConversationId>,
    agent_id: &AgentId,
    at: i64,
) -> rusqlite::Result<Vec<Asked>> {
    let which = "a.answer IS NULL AND a.agent_id = ?1 AND ifnull(a.conversation_id = ?2, 1)";
    let cancelled = many(connection, which, params![agent_id, conversation_id])?;
    expire_now(connection, cancelled, at)
}

/// As [`cancel`], of only the requests of what the agent says by itself.
pub(crate) fn cancel_talk(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    at: i64,
) -> rusqlite::Result<Vec<Asked>> {
    let which = "a.answer IS NULL AND a.turn IN (SELECT id FROM turns
        WHERE conversation_id = ?1 AND agent_id = ?2 AND asked = 0)";
    let cancelled = many(connection, which, params![conversation_id, agent_id])?;
    expire_now(connection, cancelled, at)
}

/// Ends the requests of the turns of a run of a flow, or of one of its steps.
pub(crate) fn cancel_run(
    connection: &Connection,
    run_id: &FlowRunId,
    step: Option<u32>,
    at: i64,
) -> rusqlite::Result<Vec<Asked>> {
    let which = "a.answer IS NULL AND a.turn IN
        (SELECT id FROM turns WHERE run = ?1 AND ifnull(run_step = ?2, 1))";
    let cancelled = many(connection, which, params![run_id, step])?;
    expire_now(connection, cancelled, at)
}

/// Ends requests that no answer can reach any more.
fn expire_now(
    connection: &Connection,
    mut cancelled: Vec<Asked>,
    at: i64,
) -> rusqlite::Result<Vec<Asked>> {
    let sql = "UPDATE approvals SET answer = 'expired', answered_at = ?2, told = 1 WHERE id = ?1";
    for asked in &mut cancelled {
        connection
            .prepare_cached(sql)?
            .execute(params![asked.approval.id, at])?;
        asked.approval.answer = Some(Answer::Expired);
        asked.answered_at = Some(at);
    }
    Ok(cancelled)
}

/// What the person answered and the agent has not heard, which it now has.
pub(crate) fn tell(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<Vec<Answered>> {
    let sql = "SELECT tool, ifnull(command, target), answer, said FROM approvals
        WHERE conversation_id = ?1 AND agent_id = ?2 AND told = 0 AND answer IS NOT NULL
            AND kind <> 'step'
        ORDER BY answered_at";
    let answered = connection
        .prepare_cached(sql)?
        .query_map(params![conversation_id, agent_id], |row| {
            Ok(Answered {
                tool: row.get(0)?,
                target: row.get(1)?,
                answer: row.get(2)?,
                why: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !answered.is_empty() {
        let sql = "UPDATE approvals SET told = 1
            WHERE conversation_id = ?1 AND agent_id = ?2 AND answer IS NOT NULL";
        connection
            .prepare_cached(sql)?
            .execute(params![conversation_id, agent_id])?;
    }
    Ok(answered)
}

/// A yes not used holds only for the turn that was told of it: one for good goes on by itself
/// only for the person's own requests.
pub(crate) fn forget_unused(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<()> {
    let sql = "UPDATE approvals SET used = 1
        WHERE conversation_id = ?1 AND agent_id = ?2 AND answer IN ('once', 'always') AND told = 1";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, agent_id])?;
    Ok(())
}

/// What was allowed for one request holds in the turn that goes on with it.
fn move_to_next_turn(connection: &Connection, id: &ApprovalId) -> rusqlite::Result<()> {
    let sql = "UPDATE approvals SET turn = ifnull((SELECT max(t.id) FROM turns t
            WHERE t.conversation_id = approvals.conversation_id AND t.agent_id = approvals.agent_id
                AND t.state = 'queued'), turn)
        WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    Ok(())
}

/// A yes for one request ends with the turn that answers it, whatever way it ends.
pub(crate) fn end_request(connection: &Connection, turn: TurnId) -> rusqlite::Result<()> {
    let sql = "UPDATE approvals SET used = 1 WHERE turn = ?1 AND answer = 'turn'";
    connection.prepare_cached(sql)?.execute([turn.0])?;
    Ok(())
}

/// Marks what was allowed as started, in the same change that lets it run.
fn start(connection: &Connection, id: &ApprovalId) -> rusqlite::Result<()> {
    let sql = "UPDATE approvals SET unfinished = 1 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    Ok(())
}

pub(crate) fn cut_short(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<()> {
    let sql = "UPDATE approvals SET unfinished = 2
        WHERE conversation_id = ?1 AND agent_id = ?2 AND unfinished = 1";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, agent_id])?;
    Ok(())
}

/// What an agent was allowed to do in a conversation and may not have finished, as `tool target`,
/// which it is told of in this turn.
pub(crate) fn take_unfinished(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    turn: TurnId,
) -> rusqlite::Result<Vec<String>> {
    let sql = "UPDATE approvals SET unfinished = ?3
        WHERE conversation_id = ?1 AND agent_id = ?2 AND unfinished = 2
        RETURNING tool || ' ' || ifnull(command, target)";
    connection
        .prepare_cached(sql)?
        .query_map(params![conversation_id, agent_id, -turn.0], |row| {
            row.get(0)
        })?
        .collect()
}

fn spend(connection: &Connection, id: &ApprovalId) -> rusqlite::Result<()> {
    let sql = "UPDATE approvals SET used = 1 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    Ok(())
}

/// Whether it is the request that holds the messages for who waits.
fn tells_waiting(asked: &Asked) -> bool {
    asked.approval.kind == StepKind::Tool && asked.approval.target == TELL_WAITING
}

/// Sends the agent of an answered request back to work, or ends its waiting.
fn release(connection: &Connection, asked: &Asked, at: i64) -> rusqlite::Result<()> {
    give_up(connection, &asked.approval.id, at)?;
    let answer = asked.approval.answer;
    // A step the person did not let begin ends there, without a word from the agent.
    let dropped = asked.approval.kind == StepKind::Step && answer == Some(Answer::Refuse);
    if answer != Some(Answer::Expired) && !dropped {
        if flows::settled_by_answer(connection, &asked.approval.id, at)? {
            return Ok(());
        }
        let sql = "SELECT turn FROM approvals WHERE id = ?1";
        let turn = connection
            .prepare_cached(sql)?
            .query_row([&asked.approval.id], |row| row.get(0).map(TurnId))?;
        team::again(connection, turn, &asked.conversation_id, &asked.agent_id)?;
    }
    Ok(())
}

/// Ends the turns that were waiting with a request: those of its agent in its conversation, but
/// only of the same step of a flow, and none of a flow when the request is of something else.
fn give_up(connection: &Connection, id: &ApprovalId, at: i64) -> rusqlite::Result<()> {
    let sql = "UPDATE turns SET state = 'stopped', ended_at = ?2
        FROM (SELECT a.conversation_id, a.agent_id, t.run, t.run_step FROM approvals a
            LEFT JOIN turns t ON t.id = a.turn WHERE a.id = ?1) AS asked
        WHERE turns.conversation_id = asked.conversation_id AND turns.agent_id = asked.agent_id
            AND turns.state = 'waiting' AND turns.run IS asked.run
            AND turns.run_step IS asked.run_step";
    connection.prepare_cached(sql)?.execute(params![id, at])?;
    Ok(())
}

pub(crate) fn one(connection: &Connection, id: &ApprovalId) -> Result<Asked, StoreError> {
    let found = many(connection, "a.id = ?1", [id])?;
    found
        .into_iter()
        .next()
        .ok_or(StoreError::NotFound("request"))
}

pub(crate) fn many(
    connection: &Connection,
    which: &str,
    params: impl Params,
) -> rusqlite::Result<Vec<Asked>> {
    connection
        .prepare_cached(&format!("{SELECT_ASKED} WHERE {which}"))?
        .query_map(params, read_asked)?
        .collect()
}

fn read_asked(row: &Row<'_>) -> rusqlite::Result<Asked> {
    let kind = row.get(7)?;
    let origin = origin_of(row)?;
    let mut command: Option<String> = row.get(9)?;
    let mut change = None;
    // A change of the program is kept where a command is, and told apart.
    if kind == StepKind::Adjust {
        change = command
            .take()
            .and_then(|written| serde_json::from_str(&written).ok());
    }
    Ok(Asked {
        project_id: row.get(0)?,
        title: row.get(1)?,
        conversation_id: row.get(2)?,
        message_id: row.get(3)?,
        agent_id: row.get(4)?,
        at: row.get(5)?,
        approval: Approval {
            id: row.get(6)?,
            kind,
            target: row.get(8)?,
            command,
            change,
            reason: row.get(10)?,
            expires_at: row.get(11)?,
            answer: row.get(12)?,
            by: row.get(14)?,
            each_time: row.get(15)?,
            cost: row.get(16)?,
            proof: row.get(17)?,
            explained: listed(row, 18)?,
            weight: row.get(19)?,
            why: row.get(20)?,
            worked: row.get(21)?,
            origin,
            coded: row.get::<_, bool>(25)? && !kind.by_hand(),
        },
        answered_at: row.get(13)?,
    })
}

/// What a request came from: a flow before the routine that may have begun it, and else whom the
/// turn answered.
fn origin_of(row: &Row<'_>) -> rusqlite::Result<Option<RequestOrigin>> {
    let routine: Option<String> = row.get(22)?;
    let flow: Option<String> = row.get(23)?;
    if let Some(name) = flow {
        return Ok(Some(RequestOrigin::Flow { name }));
    }
    if let Some(name) = routine {
        return Ok(Some(RequestOrigin::Routine { name }));
    }
    let asker: Option<String> = row.get(24)?;
    let at = row.get(5)?;
    let person = asker.and_then(|asker| asker.parse::<PersonId>().ok());
    Ok(person.map(|person| RequestOrigin::Person { person, at }))
}
