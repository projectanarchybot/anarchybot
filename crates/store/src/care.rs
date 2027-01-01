//! Looking after the bots: pausing, hiding and retiring them, holding a mission, and saying that
//! one has nothing to add.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ApprovalId, ConversationId, FlowRunId, ItemId, MessageId, PersonId, ProjectId,
    Removal, Store, StoreError, TurnId, access::seen, approvals, audience::turn_off_barred, board,
    conversations, recipes, routines, team, teamwork,
};

/// The order a line begins in, for a query that joins its card as `i`.
const LINE_ORDER: &str = "i.working DESC, i.priority DESC, l.place";
/// More than the question is ever about.
const MOST_RECORDS: u32 = 30;

/// One thing a bot did, as it was written down when it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// `routine`, `automation`, `thing`, `yes` or `request`.
    pub kind: String,
    pub id: String,
    pub name: String,
    pub detail: String,
    pub at: i64,
    /// The day it happened, as `2026-12-03`.
    pub day: String,
}

/// A card of the board whose turn in line has come.
#[derive(Debug, Clone)]
pub struct NextCard {
    pub person: PersonId,
    pub project: ProjectId,
    pub item: ItemId,
}

/// What pausing leaves for who runs the turns: it stops as when the person says so, and nothing
/// that waits for a yes is answered or lost.
#[derive(Debug, Default)]
pub struct Held {
    /// Turns to stop, each already back in line.
    pub running: Vec<TurnId>,
    /// Requests a running turn still listens for: it is told to come back later.
    pub asking: Vec<ApprovalId>,
    /// Where what was waiting now says otherwise.
    pub conversations: Vec<ConversationId>,
}

/// What retiring took along.
#[derive(Debug)]
pub struct Retired {
    pub removal: Removal,
    /// Conversations where a mission it was in changed.
    pub missions: Vec<ConversationId>,
}

/// The cards to begin that a query of who, where and which finds.
pub(crate) fn cards(connection: &Connection, sql: &str) -> rusqlite::Result<Vec<NextCard>> {
    connection
        .prepare_cached(sql)?
        .query_map([], |row| {
            Ok(NextCard {
                person: row.get(0)?,
                project: row.get(1)?,
                item: row.get(2)?,
            })
        })?
        .collect()
}

impl Store {
    /// Holds bots back until `until`, or lets them go on without one. What one was doing stops
    /// and is put back in line, where it stays until then.
    ///
    /// # Errors
    ///
    /// Fails when one of them is not there, and then none changes.
    pub async fn pause(
        &self,
        agents: Vec<AgentId>,
        until: Option<i64>,
    ) -> Result<Held, StoreError> {
        let change = move |connection: &Connection| {
            let mut held = Held::default();
            for agent in &agents {
                let sql = "UPDATE agents SET paused_until = ?2
                    WHERE id = ?1 AND removed_at IS NULL AND retired_at IS NULL";
                if connection.execute(sql, params![agent, until])? == 0 {
                    return Err(StoreError::NotFound("agent"));
                }
                conversations_of(connection, agent, &mut held.conversations)?;
                if until.is_some() {
                    hold(connection, "agent_id = ?1", agent.as_str(), &mut held)?;
                    recipes::leave_those_of(connection, agent)?;
                }
            }
            board::settle(connection, 0)?;
            Ok(held)
        };
        self.writer.write(change).await
    }

    /// Since when every bot is paused, or nothing while they work.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bots_paused_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| Ok(paused_at(connection)?)).await
    }

    /// Every conversation there is, by the name of its folder of attached files.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversation_ids(&self) -> Result<Vec<String>, StoreError> {
        self.read(|connection| {
            let ids = connection
                .prepare("SELECT id FROM conversations")?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(ids)
        })
        .await
    }

    /// Pauses every bot at once. What one was doing stops and is put back in line.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn pause_all(&self, at: i64) -> Result<Held, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE settings SET bots_paused_at = coalesce(bots_paused_at, ?1)";
            connection.execute(sql, [at])?;
            let mut held = Held::default();
            // No bot has an empty id: this is every one of them.
            hold(connection, "agent_id <> ?1", "", &mut held)?;
            held.conversations = in_line(connection)?;
            Ok(held)
        };
        self.writer.write(change).await
    }

    /// Lets every bot work again, and returns the conversations that have something in line. The
    /// time it lasted does not count against the deadline of a step of a mission.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn resume_all(&self, at: i64) -> Result<Vec<ConversationId>, StoreError> {
        let change = move |connection: &Connection| {
            let Some(since) = paused_at(connection)? else {
                return Ok(Vec::new());
            };
            // A run the person holds counts its own time, from when it was held.
            let sql = "UPDATE flow_run_steps SET extra = extra + max(0, ?1 - max(?2, entered_at))
                FROM flow_runs r WHERE r.id = flow_run_steps.run_id AND r.state = 'running'
                    AND NOT r.paused AND flow_run_steps.state = 'on'";
            connection.execute(sql, [at, since])?;
            connection.execute("UPDATE settings SET bots_paused_at = NULL", [])?;
            Ok(in_line(connection)?)
        };
        self.writer.write(change).await
    }

    /// Holds a mission where it is, or lets it go on.
    ///
    /// # Errors
    ///
    /// Fails when no run of that id is going on.
    pub async fn pause_run(
        &self,
        run: FlowRunId,
        paused: bool,
        at: i64,
    ) -> Result<Held, StoreError> {
        let change = move |connection: &Connection| {
            // What the person holds does not count against the deadline of a step.
            if !paused {
                let sql = "UPDATE flow_run_steps SET extra = extra + max(0, ?2 - r.held_at)
                    FROM flow_runs r WHERE r.id = flow_run_steps.run_id AND r.id = ?1
                        AND r.held_at IS NOT NULL AND flow_run_steps.state = 'on'";
                connection.execute(sql, params![run, at])?;
            }
            let sql = "UPDATE flow_runs SET paused = ?2,
                    held_at = iif(?2, coalesce(held_at, ?3), NULL)
                WHERE id = ?1 AND state = 'running' RETURNING conversation_id";
            let conversation = connection
                .query_row(sql, params![run, paused, at], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("run"))?;
            let mut held = Held {
                conversations: vec![conversation],
                ..Held::default()
            };
            if paused {
                hold(connection, "run = ?1", run.as_str(), &mut held)?;
            }
            Ok(held)
        };
        self.writer.write(change).await
    }

    /// Lets go every bot whose pause is over, and says whether there was any.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn end_pauses(&self, at: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE agents SET paused_until = NULL WHERE paused_until <= ?1";
            Ok(connection.execute(sql, [at])? > 0)
        };
        self.writer.write(change).await
    }

    /// Takes bots out of the lists of a person, or puts them back. They go on working.
    ///
    /// # Errors
    ///
    /// Fails when one of them is not there.
    pub async fn hide(
        &self,
        person: PersonId,
        agents: Vec<AgentId>,
        hidden: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            for agent in &agents {
                let sql = if hidden {
                    "INSERT INTO hidden_bots (person, agent_id)
                        SELECT ?1, id FROM agents WHERE id = ?2 ON CONFLICT DO NOTHING"
                } else {
                    "DELETE FROM hidden_bots WHERE person = ?1 AND agent_id = ?2"
                };
                connection.execute(sql, params![person, agent])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// How many routines a bot keeps that `person` sees.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routines_kept(&self, agent: AgentId, person: PersonId) -> Result<u32, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT count(*) FROM routines r WHERE agent_id = ?2 AND {}",
                seen("r", 1)
            );
            Ok(connection.query_row(&sql, params![person, agent], |row| row.get(0))?)
        })
        .await
    }

    /// Retires a bot: it takes no more turns, and its conversations stay. `heir` takes its
    /// routines and what is left of its flows; without one, they are turned off and its missions
    /// stop.
    ///
    /// # Errors
    ///
    /// Fails when the bot or the heir is not at work.
    pub async fn retire(
        &self,
        agent: AgentId,
        heir: Option<AgentId>,
        at: i64,
    ) -> Result<Retired, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE agents SET retired_at = ?2, paused_until = NULL
                WHERE id = ?1 AND removed_at IS NULL AND retired_at IS NULL";
            if connection.execute(sql, params![agent, at])? == 0 {
                return Err(StoreError::NotFound("agent"));
            }
            let missions = match &heir {
                Some(heir) => bequeath(connection, &agent, heir)?,
                None => switch_off(connection, &agent, at)?,
            };
            // What went to the heir for who does not use it stays off.
            turn_off_barred(connection)?;
            let sql = "SELECT conversation_id FROM turns WHERE agent_id = ?1 AND state = 'queued'";
            let left_line = ids(connection, sql, &agent)?;
            let sql = "UPDATE turns SET state = 'stopped', ended_at = ?2
                WHERE agent_id = ?1 AND state IN ('queued', 'waiting', 'limit', 'paused')";
            connection.execute(sql, params![agent, at])?;
            approvals::cancel(connection, None, &agent, at)?;
            teamwork::bot_left(connection, &agent, at)?;
            board::release(connection, &agent, at)?;
            board::settle(connection, at)?;
            let sql = "SELECT id FROM turns WHERE agent_id = ?1 AND state = 'running'";
            let running: Vec<i64> = ids(connection, sql, &agent)?;
            Ok(Retired {
                removal: Removal {
                    running: running.into_iter().map(TurnId).collect(),
                    left_line,
                },
                missions,
            })
        };
        self.writer.write(change).await
    }

    /// Puts a retired bot back to work. What was turned off with it stays off.
    ///
    /// # Errors
    ///
    /// Fails when it is not retired.
    pub async fn unretire(&self, agent: AgentId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE agents SET retired_at = NULL
                WHERE id = ?1 AND removed_at IS NULL AND retired_at IS NOT NULL";
            match connection.execute(sql, [&agent])? {
                0 => Err(StoreError::NotFound("agent")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// What the records say a bot did lately and why, newest first: only what `person` may see
    /// on the screens.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn records(
        &self,
        agent: AgentId,
        person: PersonId,
    ) -> Result<Vec<Record>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT k, i, n, d, at, date(at / 1000, 'unixepoch') FROM (
                SELECT 'routine' AS k, o.id AS i, o.name AS n, o.task AS d, r.at AS at FROM routine_runs r
                    JOIN routines o ON o.id = r.routine_id
                    WHERE r.agent_id = ?1 AND o.person_id = ?2
                UNION ALL
                SELECT 'automation', a.id, a.name,
                        'on since ' || date(a.created_at / 1000, 'unixepoch'), f.started_at
                    FROM flow_runs f JOIN automations a ON a.id = f.flow_id
                    WHERE a.person_id = ?2 AND EXISTS (SELECT 1 FROM flow_run_steps s
                        WHERE s.run_id = f.id AND s.agent_id = ?1)
                UNION ALL
                SELECT 'thing', c.item, coalesce(i.title, json_extract(c.before, '$.title'), ''),
                        iif(c.before IS NULL, 'created', iif(i.id IS NULL, 'removed', 'changed')),
                        c.at
                    FROM item_changes c LEFT JOIN items i ON i.id = c.item
                    WHERE c.author = (SELECT name FROM agents WHERE id = ?1)
                        AND (c.owner IS NULL OR c.owner = ?2)
                UNION ALL
                SELECT 'yes', p.id, p.tool || ' ' || p.target, ifnull(p.answer, 'not answered'),
                        p.asked_at
                    FROM approvals p JOIN conversations v ON v.id = p.conversation_id
                    WHERE p.agent_id = ?1 AND (v.unkept_of IS NULL OR v.unkept_of = ?2) AND {seen}
                UNION ALL
                SELECT 'request', m.id, substr(m.text, 1, 200), '', m.at
                    FROM turns t
                    JOIN conversations v ON v.id = t.conversation_id
                    JOIN messages m ON m.seq = (SELECT max(seq) FROM messages
                        WHERE conversation_id = t.conversation_id AND seq <= t.seen
                            AND agent_id IS NULL AND routine IS NULL AND form IS NULL)
                    WHERE t.agent_id = ?1 AND t.run IS NULL AND t.asked = 0
                        AND (v.unkept_of IS NULL OR v.unkept_of = ?2) AND {seen}
            ) ORDER BY at DESC LIMIT ?3",
                seen = seen("v", 2)
            );
            let mut query = connection.prepare_cached(&sql)?;
            let records = query.query_map(params![agent, person, MOST_RECORDS], |row| {
                Ok(Record {
                    kind: row.get(0)?,
                    id: row.get(1)?,
                    name: row.get(2)?,
                    detail: row.get(3)?,
                    at: row.get(4)?,
                    day: row.get(5)?,
                })
            })?;
            Ok(records.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Has these cards begin one after the other, in this order, in place of what the person had
    /// in line.
    ///
    /// # Errors
    ///
    /// Fails when one of them is not a task of this person's to give a bot, and nothing changes.
    pub async fn line_up(
        &self,
        person: PersonId,
        project: ProjectId,
        items: Vec<ItemId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM board_line WHERE person = ?1", [&person])?;
            for (place, item) in (0_u32..).zip(&items) {
                let sql = "INSERT INTO board_line (item, person, project, place)
                    SELECT id, ?2, ?3, ?4 FROM items WHERE id = ?1
                        AND (owner IS NULL OR owner = ?2) AND agent_id IS NOT NULL
                        AND stage IS NOT NULL AND repeat IS NULL";
                if connection.execute(sql, params![item, person, project, place])? == 0 {
                    return Err(StoreError::Refused(
                        "only a task given to a bot can wait in line".to_owned(),
                    ));
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The cards a person has in line, in the order they will begin: the one being done, then the
    /// urgent ones.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn board_line(&self, person: PersonId) -> Result<Vec<ItemId>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT l.item FROM board_line l JOIN items i ON i.id = l.item
                WHERE l.person = ?1 ORDER BY {LINE_ORDER}"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let items = query.query_map([&person], |row| row.get(0))?;
            Ok(items.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The first card of each line that has not begun, the urgent first. What a bot is doing is
    /// never cut.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn next_cards(&self) -> Result<Vec<NextCard>, StoreError> {
        let change = move |connection: &Connection| {
            // One the person finished by hand has had its turn.
            connection.execute(
                "DELETE FROM board_line WHERE item IN
                    (SELECT id FROM items WHERE stage = 'done')",
                [],
            )?;
            let sql = "SELECT l.person, l.project, l.item FROM board_line l
                JOIN items i ON i.id = l.item
                WHERE i.stage = 'todo' AND NOT i.working AND l.item =
                    (SELECT first.item FROM board_line first JOIN items c ON c.id = first.item
                        WHERE first.person = l.person
                        ORDER BY c.working DESC, c.priority DESC, first.place LIMIT 1)";
            Ok(cards(connection, sql)?)
        };
        self.writer.write(change).await
    }

    /// Whether this bot ever did something that came of more than what was just asked of it:
    /// a routine, an automation, a change of a thing or something said yes to.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn has_causes(&self, agent: AgentId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM routine_runs WHERE agent_id = ?1)
                OR EXISTS (SELECT 1 FROM approvals WHERE agent_id = ?1)
                OR EXISTS (SELECT 1 FROM flow_run_steps s JOIN flow_runs f ON f.id = s.run_id
                    JOIN automations a ON a.id = f.flow_id WHERE s.agent_id = ?1)
                OR EXISTS (SELECT 1 FROM item_changes
                    WHERE author = (SELECT name FROM agents WHERE id = ?1))";
            Ok(connection.query_row(sql, [&agent], |row| row.get(0))?)
        })
        .await
    }

    /// Whether another bot already answered what the person last said where this turn answers.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn answered_by_another(&self, turn: TurnId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM turns t JOIN messages m
                    ON m.conversation_id = t.conversation_id
                WHERE t.id = ?1 AND t.run IS NULL AND t.asked = 0
                    AND m.agent_id <> t.agent_id AND m.text <> ''
                    AND m.seq > (SELECT max(seq) FROM messages
                        WHERE conversation_id = t.conversation_id AND agent_id IS NULL
                            AND routine IS NULL))";
            Ok(connection.query_row(sql, [turn.0], |row| row.get(0))?)
        })
        .await
    }

    /// Marks a turn as having nothing to add, and returns the message it was writing.
    ///
    /// # Errors
    ///
    /// Fails when the turn has no answer.
    pub async fn stay_silent(&self, turn: TurnId) -> Result<MessageId, StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE turns SET silent = 1 WHERE id = ?1", [turn.0])?;
            let sql = "SELECT m.id FROM turns t JOIN messages m ON m.seq = t.answer
                WHERE t.id = ?1";
            connection
                .query_row(sql, [turn.0], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("running turn"))
        };
        self.writer.write(change).await
    }
}

/// What a card of a line came to: done, the next may begin; stopped or failed, nothing after it
/// does.
pub(crate) fn line_moved(
    connection: &Connection,
    item: &ItemId,
    done: bool,
) -> rusqlite::Result<()> {
    let sql = if done {
        "DELETE FROM board_line WHERE item = ?1"
    } else {
        "DELETE FROM board_line WHERE person = (SELECT person FROM board_line WHERE item = ?1)"
    };
    connection.prepare_cached(sql)?.execute([item])?;
    Ok(())
}

/// Takes away the answer of a turn that had nothing to add.
pub(crate) fn leave_silently(connection: &Connection, turn: TurnId) -> rusqlite::Result<()> {
    let sql = "DELETE FROM messages WHERE seq IN (SELECT answer FROM turns WHERE id = ?1)";
    connection.execute(sql, [turn.0])?;
    // The number of what was taken is given again: nothing may count it as read.
    let sql = "UPDATE turns SET seen = (SELECT ifnull(max(seq), 0) FROM messages
        WHERE conversation_id = turns.conversation_id) WHERE id = ?1";
    connection.execute(sql, [turn.0])?;
    Ok(())
}

fn ids<T: rusqlite::types::FromSql>(
    connection: &Connection,
    sql: &str,
    agent: &AgentId,
) -> rusqlite::Result<Vec<T>> {
    let mut query = connection.prepare_cached(sql)?;
    query.query_map([agent], |row| row.get(0))?.collect()
}

fn conversations_of(
    connection: &Connection,
    agent: &AgentId,
    into: &mut Vec<ConversationId>,
) -> rusqlite::Result<()> {
    let sql = "SELECT DISTINCT conversation_id FROM turns
        WHERE agent_id = ?1 AND state IN ('queued', 'running')";
    into.extend(ids::<ConversationId>(connection, sql, agent)?);
    Ok(())
}

/// A turn that runs where `filter` says.
struct Running {
    id: TurnId,
    conversation_id: ConversationId,
    agent_id: AgentId,
    /// A teammate waits for it, which hears that it stopped instead.
    asked: bool,
}

fn paused_at(connection: &Connection) -> rusqlite::Result<Option<i64>> {
    let sql = "SELECT bots_paused_at FROM settings";
    connection.query_row(sql, [], |row| row.get(0))
}

/// Where a turn waits for its bot.
fn in_line(connection: &Connection) -> rusqlite::Result<Vec<ConversationId>> {
    let sql = "SELECT DISTINCT conversation_id FROM turns WHERE state IN ('queued', 'running')";
    connection
        .prepare_cached(sql)?
        .query_map([], |row| row.get(0))?
        .collect()
}

/// Stops what runs and puts it back in line. One that waits for a yes is left to say so by
/// itself, keeping the request open.
fn hold(connection: &Connection, filter: &str, of: &str, held: &mut Held) -> rusqlite::Result<()> {
    let sql = format!(
        "SELECT id, conversation_id, agent_id, asked FROM turns
            WHERE state = 'running' AND {filter}"
    );
    let mut query = connection.prepare(&sql)?;
    let running: Vec<Running> = query
        .query_map([of], |row| {
            Ok(Running {
                id: TurnId(row.get(0)?),
                conversation_id: row.get(1)?,
                agent_id: row.get(2)?,
                asked: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for turn in running {
        let sql = "SELECT id FROM approvals WHERE turn = ?1 AND answer IS NULL";
        let mut query = connection.prepare_cached(sql)?;
        let asking: Vec<ApprovalId> = query
            .query_map([turn.id.0], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if asking.is_empty() {
            if !turn.asked {
                team::again(connection, turn.id, &turn.conversation_id, &turn.agent_id)?;
            }
            held.running.push(turn.id);
        }
        held.asking.extend(asking);
    }
    Ok(())
}

/// Hands the routines and what is left of the flows of one bot to another.
fn bequeath(
    connection: &Connection,
    agent: &AgentId,
    heir: &AgentId,
) -> Result<Vec<ConversationId>, StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM agents
        WHERE id = ?1 AND removed_at IS NULL AND retired_at IS NULL)";
    if !connection.query_row(sql, [heir], |row| row.get::<_, bool>(0))? {
        return Err(StoreError::NotFound("agent"));
    }
    let sql = "SELECT DISTINCT r.conversation_id FROM flow_runs r
        JOIN flow_run_steps s ON s.run_id = r.id
        WHERE r.state = 'running' AND s.agent_id = ?1";
    let missions: Vec<ConversationId> = ids(connection, sql, agent)?;
    for conversation in &missions {
        conversations::join(connection, conversation, heir)?;
    }
    for sql in [
        // A routine of several keeps the heir once.
        "DELETE FROM routine_bots WHERE agent_id = ?1 AND routine_id IN
            (SELECT id FROM routines WHERE agent_id = ?2
                UNION SELECT routine_id FROM routine_bots WHERE agent_id = ?2)",
        "DELETE FROM routine_bots WHERE agent_id = ?2
            AND routine_id IN (SELECT id FROM routines WHERE agent_id = ?1)",
        "UPDATE routine_bots SET agent_id = ?2 WHERE agent_id = ?1",
        "UPDATE routines SET agent_id = ?2 WHERE agent_id = ?1",
        "UPDATE flow_steps SET agent_id = ?2 WHERE agent_id = ?1",
        "UPDATE automations SET steps = replace(steps, json_quote(?1), json_quote(?2))",
        "UPDATE flow_run_steps SET agent_id = ?2 WHERE agent_id = ?1
            AND run_id IN (SELECT id FROM flow_runs WHERE state = 'running')",
        // The step it was on begins again with the heir.
        "INSERT INTO turns (conversation_id, agent_id, state, run, run_step)
            SELECT conversation_id, ?2, 'queued', run, run_step FROM turns
            WHERE agent_id = ?1 AND state IN ('queued', 'running', 'limit', 'paused')
                AND run IN (SELECT id FROM flow_runs WHERE state = 'running')",
    ] {
        let mut statement = connection.prepare(sql)?;
        match statement.parameter_count() {
            1 => statement.execute([agent])?,
            _ => statement.execute(params![agent, heir])?,
        };
    }
    // The turns it leaves no longer move the run.
    let sql = "UPDATE turns SET run = NULL WHERE agent_id = ?1
        AND state IN ('queued', 'running', 'limit', 'paused')";
    connection.execute(sql, [agent])?;
    Ok(missions)
}

/// Turns off what only this bot did, and stops the missions it still had a step in.
fn switch_off(
    connection: &Connection,
    agent: &AgentId,
    at: i64,
) -> Result<Vec<ConversationId>, StoreError> {
    let sql = "SELECT DISTINCT r.conversation_id FROM flow_runs r
        JOIN flow_run_steps s ON s.run_id = r.id
        WHERE r.state = 'running' AND s.agent_id = ?1 AND s.state IN ('wait', 'on')";
    let missions = ids(connection, sql, agent)?;
    let sql = "UPDATE flow_runs SET state = 'stopped', ended_at = ?2 WHERE state = 'running'
        AND id IN (SELECT r.id FROM flow_runs r JOIN flow_run_steps s ON s.run_id = r.id
            WHERE s.agent_id = ?1 AND s.state IN ('wait', 'on'))";
    connection.execute(sql, params![agent, at])?;
    routines::leave_shared(connection, agent)?;
    for sql in [
        "UPDATE routines SET enabled = 0, off_reason = 'retired', next_at = NULL
            WHERE agent_id = ?1 AND enabled",
        "UPDATE automations SET enabled = 0 WHERE instr(steps, json_quote(?1)) > 0",
    ] {
        connection.execute(sql, [agent])?;
    }
    Ok(missions)
}
