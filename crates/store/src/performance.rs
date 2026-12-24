//! How the bots are doing: what each delivered in a time, what was sent back, what it cost and
//! what is in line. All of it is counted from the tasks, the turns and the meetings already kept.
//!
//! A person is told only of the bots they use, and of those only what comes of tasks and
//! conversations they reach.

use rusqlite::{Connection, params};

use crate::{
    AgentId, ConversationId, PersonId, Sight, Store, StoreError, Tools,
    access::{SEEN, seen, used},
    agents,
    board::DELIVERED,
    spending::counted,
};

/// A time, and the one as long before it, which it is measured against.
#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub before: i64,
    pub from: i64,
    pub to: i64,
}

/// One thing delivered: a task, a part of one or a step of a flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkDone {
    pub agent_id: AgentId,
    pub at: i64,
    /// The day it was for, `YYYY-MM-DD` in `zone`, and the instant when it has an hour.
    pub day: Option<String>,
    pub due_at: Option<i64>,
    pub zone: String,
    /// What the bot spent working on it. Absent while not known.
    pub millis: Option<i64>,
}

/// A bot and what is counted of it that is not a delivery.
#[derive(Debug, Clone)]
pub struct BotWork {
    pub agent_id: AgentId,
    pub tools: Tools,
    /// Retired or removed: it is told only while it has something in the time.
    pub gone: bool,
    pub paused: bool,
    /// Tasks not done yet, and how many of them have not begun.
    pub line: u32,
    pub waiting: u32,
    /// Times the person sent a delivery back.
    pub redone: u32,
    /// What it cost. Absent while some turn of it has no price.
    pub cost_usd: Option<f64>,
    pub estimated: bool,
    /// It worked in the time.
    pub worked: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Deliveries {
    pub bots: Vec<BotWork>,
    /// Of the time and of the one before it.
    pub done: Vec<WorkDone>,
}

impl Store {
    /// What the bots `person` uses did in a time, only those in `team` when it is given. `money`
    /// says whose turns are counted: without a person, all of them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn deliveries(
        &self,
        person: PersonId,
        team: Option<ConversationId>,
        money: Sight,
        span: Span,
    ) -> Result<Deliveries, StoreError> {
        self.read(move |connection| {
            let mut bots = bots(connection, &person, team.as_ref())?;
            let mut done = done(connection, &person, span)?;
            // The days are told of the same bots.
            done.retain(|work| bots.iter().any(|bot| bot.agent_id == work.agent_id));
            count(connection, &person, span, &mut bots)?;
            spent(connection, money.as_ref(), span, &mut bots)?;
            Ok(Deliveries { bots, done })
        })
        .await
    }
}

fn bots(
    connection: &Connection,
    person: &PersonId,
    team: Option<&ConversationId>,
) -> Result<Vec<BotWork>, StoreError> {
    let used = used("a", "?1");
    let sql = format!(
        "SELECT a.id, a.removed_at IS NOT NULL OR a.retired_at IS NOT NULL,
            a.paused_until IS NOT NULL
        FROM agents a
        WHERE {used} AND (?2 IS NULL OR EXISTS (SELECT 1 FROM participants p
            WHERE p.conversation_id = ?2 AND p.agent_id = a.id))
        ORDER BY a.created_at, a.rowid"
    );
    let found = connection
        .prepare_cached(&sql)?
        .query_map(params![person, team], |row| {
            Ok((
                row.get::<_, AgentId>(0)?,
                row.get::<_, bool>(1)?,
                row.get::<_, bool>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut bots = Vec::with_capacity(found.len());
    for (agent_id, gone, paused) in found {
        let tools = agents::agent(connection, &agent_id)?.profile.tools;
        bots.push(BotWork {
            agent_id,
            tools,
            gone,
            paused,
            line: 0,
            waiting: 0,
            redone: 0,
            cost_usd: Some(0.0),
            estimated: false,
            worked: false,
        });
    }
    Ok(bots)
}

/// The tasks and parts its bot delivered, and the steps of flows, since the time before.
fn done(connection: &Connection, person: &PersonId, span: Span) -> rusqlite::Result<Vec<WorkDone>> {
    let seen_task = seen("i", 1);
    let seen_talk = seen("c", 1);
    let sql = format!(
        "SELECT i.agent_id, i.done_at, i.day, i.due_at, i.zone,
            (SELECT sum(t.ended_at - t.started_at) FROM turns t
                WHERE t.conversation_id = i.conversation_id AND t.agent_id = i.agent_id)
        FROM items i
        WHERE i.done_at >= ?2 AND i.done_at < ?3 AND i.stage = 'done' AND {seen_task}
            AND {DELIVERED}
        UNION ALL
        SELECT t.agent_id, max(t.ended_at), NULL, NULL, 'UTC', sum(t.ended_at - t.started_at)
        FROM turns t JOIN conversations c ON c.id = t.conversation_id
        WHERE t.ended_at >= ?2 AND t.ended_at < ?3 AND t.run IS NOT NULL AND t.state = 'done'
            AND {seen_talk}
        GROUP BY t.run, t.run_step, t.agent_id"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params![person, span.before, span.to], |row| {
            Ok(WorkDone {
                agent_id: row.get(0)?,
                at: row.get(1)?,
                day: row.get(2)?,
                due_at: row.get(3)?,
                zone: row.get(4)?,
                millis: row.get(5)?,
            })
        })?
        .collect()
}

/// What is in line for each, and how often the person sent a delivery back.
fn count(
    connection: &Connection,
    person: &PersonId,
    span: Span,
    bots: &mut [BotWork],
) -> rusqlite::Result<()> {
    let sql = format!(
        "SELECT agent_id, count(*), sum(stage = 'todo') FROM items
        WHERE stage <> 'done' AND agent_id IS NOT NULL AND NOT proposed AND {SEEN}
        GROUP BY agent_id"
    );
    each(connection, &sql, params![person], bots, |row, bot| {
        bot.line = row.get(1)?;
        bot.waiting = row.get(2)?;
        Ok(())
    })?;
    let sql = format!(
        "SELECT agent_id, count(*) FROM redone
        WHERE at >= ?2 AND at < ?3 AND {SEEN} GROUP BY agent_id"
    );
    let range = params![person, span.from, span.to];
    each(connection, &sql, range, bots, |row, bot| {
        bot.redone = row.get(1)?;
        Ok(())
    })
}

fn spent(
    connection: &Connection,
    money: Option<&PersonId>,
    span: Span,
    bots: &mut [BotWork],
) -> rusqlite::Result<()> {
    let counted = counted(1);
    let sql = format!(
        "SELECT agent_id, sum(cost_usd), max(cost_estimated), count(*) - count(cost_usd)
        FROM turns WHERE ended_at >= ?2 AND ended_at < ?3 AND started_at IS NOT NULL AND {counted}
        GROUP BY agent_id"
    );
    let range = params![money, span.from, span.to];
    each(connection, &sql, range, bots, |row, bot| {
        let unpriced: u32 = row.get(3)?;
        bot.cost_usd = row.get::<_, Option<f64>>(1)?.filter(|_| unpriced == 0);
        bot.estimated = row.get(2)?;
        bot.worked = true;
        Ok(())
    })
}

/// Hands each row of a count, by bot, to the bot it is of.
fn each(
    connection: &Connection,
    sql: &str,
    values: impl rusqlite::Params,
    bots: &mut [BotWork],
    take: impl Fn(&rusqlite::Row<'_>, &mut BotWork) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query(values)?;
    while let Some(row) = rows.next()? {
        let agent: AgentId = row.get(0)?;
        if let Some(bot) = bots.iter_mut().find(|bot| bot.agent_id == agent) {
            take(row, bot)?;
        }
    }
    Ok(())
}
