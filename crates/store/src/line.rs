//! Who goes next when a place to run frees. There is one queue, the turns themselves: this only
//! says in which order it is taken.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, Row, params};

use crate::{AgentId, ConversationId, TurnId, asker::AUTHOR};

/// What waited this long goes up one class.
const RISES_AFTER_MS: i64 = 10 * 60 * 1000;

/// When each person was last given a place, so that the places of a class turn among who asks.
#[derive(Debug, Default)]
pub(crate) struct Served {
    last: HashMap<String, u64>,
    given: u64,
}

/// Where one stands: its class, when its asker was last served, the priority of its task, and
/// when it came.
type Order = (i64, u64, u8, i64);

/// The turn taken out of the line.
pub(crate) struct Chosen {
    pub id: TurnId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    /// A teammate waits for it.
    pub asked: bool,
}

struct Running {
    conversation: String,
    agent: String,
    run: Option<String>,
    aside: i64,
    /// It waits for the person's yes, and takes no place of its bot.
    asking: bool,
}

/// What keeps a turn in line, read once for all of them.
struct Holds {
    running: Vec<Running>,
    agents: HashSet<String>,
    runs: HashSet<String>,
    /// Those waiting to be answered with another, for as long as that one waits.
    joined: HashSet<i64>,
}

/// The first turn in line that may start now: by class, then by whose turn it is among the people,
/// then the urgent task, then arrival.
pub(crate) fn choose(
    connection: &Connection,
    at: i64,
    of_one: u32,
    served: &mut Served,
) -> rusqlite::Result<Option<Chosen>> {
    sort_new(connection)?;
    let holds = holds(connection, at)?;
    let priority = priorities(connection)?;
    let sql = format!(
        "SELECT t.id, t.conversation_id, t.agent_id, t.asked, t.aside, t.rank,
            max(ifnull(t.queued_at, ?1), ifnull(t.resets_at, 0)),
            -- A step of a flow is asked for by who asked for the run.
            iif(t.run IS NULL, t.asker, ifnull((SELECT {AUTHOR}
                FROM flow_runs f JOIN messages m ON m.seq = f.request WHERE f.id = t.run), t.asker)),
            t.run
        FROM turns t INDEXED BY turns_in_line
        WHERE t.state = 'queued' AND (t.resets_at IS NULL OR t.resets_at <= ?1)"
    );
    let mut query = connection.prepare_cached(&sql)?;
    let mut rows = query.query([at])?;
    let mut best: Option<(Order, Chosen, String)> = None;
    while let Some(row) = rows.next()? {
        if !holds.lets(row, of_one)? {
            continue;
        }
        let id = row.get(0)?;
        let waited = at.saturating_sub(row.get(6)?).max(0);
        let asker = text(row, 7)?;
        let order = (
            (row.get::<_, i64>(5)? - waited / RISES_AFTER_MS).max(0),
            served.last.get(asker).copied().unwrap_or_default(),
            priority.get(text(row, 1)?).copied().unwrap_or(NORMAL),
            id,
        );
        if best.as_ref().is_none_or(|(best, ..)| order < *best) {
            let chosen = Chosen {
                id: TurnId(id),
                conversation_id: row.get(1)?,
                agent_id: row.get(2)?,
                asked: row.get(3)?,
            };
            best = Some((order, chosen, asker.to_owned()));
        }
    }
    Ok(best.map(|(_, chosen, asker)| {
        served.given += 1;
        served.last.insert(asker, served.given);
        chosen
    }))
}

/// Gives a class to what came in line since the last time.
fn sort_new(connection: &Connection) -> rusqlite::Result<()> {
    let sql = "UPDATE turns SET rank = CASE
            WHEN EXISTS (SELECT 1 FROM calls c
                WHERE c.conversation_id = turns.conversation_id AND c.ended_at IS NULL) THEN 0
            WHEN run IS NOT NULL THEN iif(EXISTS (SELECT 1 FROM flow_runs f
                WHERE f.id = turns.run AND f.routine_id IS NOT NULL), 3, 2)
            WHEN meeting IS NOT NULL THEN 1
            -- What was said last in the person's name says who asks.
            ELSE ifnull((SELECT CASE WHEN m.routine IS NOT NULL THEN 3
                    WHEN m.automation IS NOT NULL OR m.form IS NOT NULL THEN 2 ELSE 1 END
                FROM messages m WHERE m.conversation_id = turns.conversation_id
                    AND m.agent_id IS NULL ORDER BY m.seq DESC LIMIT 1), 1)
        END
        WHERE state = 'queued' AND rank IS NULL";
    connection.prepare_cached(sql)?.execute([])?;
    Ok(())
}

fn holds(connection: &Connection, at: i64) -> rusqlite::Result<Holds> {
    let sql = "SELECT conversation_id, agent_id, run, aside, EXISTS (
            SELECT 1 FROM approvals a WHERE a.turn = turns.id AND a.answer IS NULL)
        FROM turns WHERE state = 'running'";
    let running = connection
        .prepare_cached(sql)?
        .query_map([], |row| {
            Ok(Running {
                conversation: row.get(0)?,
                agent: row.get(1)?,
                run: row.get(2)?,
                aside: row.get(3)?,
                asking: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    // The one place that says whether a bot may start: not while it is paused or retired, nor a
    // step of a mission that is held.
    let sql = "SELECT id FROM agents WHERE paused_until > ?1 OR retired_at IS NOT NULL";
    let agents = connection
        .prepare_cached(sql)?
        .query_map(params![at], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let sql = "SELECT f.id FROM turns t INDEXED BY turns_in_line JOIN flow_runs f ON f.id = t.run
        WHERE t.state = 'queued' AND f.paused";
    let runs = connection
        .prepare_cached(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let sql = "SELECT t.id FROM turns t INDEXED BY turns_joined JOIN turns l ON l.id = t.joined
        WHERE t.joined IS NOT NULL AND t.state = 'queued' AND l.state = 'queued'";
    let joined = connection
        .prepare_cached(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Holds {
        running,
        agents,
        runs,
        joined,
    })
}

impl Holds {
    /// Whether a row of the line may start beside what runs. What a teammate waits for starts
    /// beside it, but never beside who is speaking. What was left to be done beside a talk starts
    /// at once, and so does a step of a flow beside one of the same run that another bot is on.
    fn lets(&self, row: &Row<'_>, of_one: u32) -> rusqlite::Result<bool> {
        let conversation = text(row, 1)?;
        let agent = text(row, 2)?;
        let asked: bool = row.get(3)?;
        let aside: i64 = row.get(4)?;
        let run = row.get_ref(8)?.as_str_or_null()?;
        if self.joined.contains(&row.get::<_, i64>(0)?)
            || self.agents.contains(agent)
            || run.is_some_and(|run| self.runs.contains(run))
        {
            return Ok(false);
        }
        let speaking = aside != 2
            && self.running.iter().any(|other| {
                other.conversation == conversation
                    && other.aside < 2
                    && !(run.is_some() && other.run.as_deref() == run && other.agent != agent)
                    && (other.aside == 0 || other.agent == agent || !asked)
            });
        // Not counting those that wait for the person nor what a teammate waits for.
        let of_its_bot = || {
            let busy = self
                .running
                .iter()
                .filter(|other| other.agent == agent && other.aside < 2 && !other.asking);
            u32::try_from(busy.count()).unwrap_or(u32::MAX)
        };
        Ok(!speaking && (asked || of_its_bot() < of_one))
    }
}

/// Urgent, normal and what has no hurry, as the order takes them.
const NORMAL: u8 = 1;

/// The priority of the tasks being worked on, by conversation.
fn priorities(connection: &Connection) -> rusqlite::Result<HashMap<String, u8>> {
    let sql = "SELECT conversation_id, max(priority) FROM items
        WHERE working AND conversation_id IS NOT NULL GROUP BY conversation_id";
    connection
        .prepare_cached(sql)?
        .query_map([], |row| {
            let order = match text(row, 1)? {
                "urgent" => 0,
                "low" => 2,
                _ => NORMAL,
            };
            Ok((row.get(0)?, order))
        })?
        .collect()
}

/// A text of a row, read without copying it.
fn text<'a>(row: &'a Row<'_>, column: usize) -> rusqlite::Result<&'a str> {
    Ok(row.get_ref(column)?.as_str()?)
}
