//! A flow done once for each item of a list: each item is a run of its own in a conversation of
//! its own, a few at a time, so that one that fails does not stop the others.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use super::{MOST_AT_ONCE, Opening, Plan, Stopping, mend::usable, run::open_run, stop, versions};
use crate::{
    BatchId, BatchState, BotTableId, ConversationId, FlowId, FlowRunId, MessageId, NewMessage,
    PersonId, ProjectId, Stand, Store, StoreError,
    access::owner_of_new,
    conversations::{author, insert, receive},
    items::{json, written},
};

/// Items one list may have.
pub const MOST_ITEMS: usize = 200;
/// Items of a list told with it: those under way and those that did not go well.
const MOST_TOLD: u32 = 20;

/// One item of a list, about to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemToDo {
    pub label: String,
    /// What is told of it.
    pub text: String,
    /// The row of a table it was read from, which may be gone when its time comes.
    pub row: Option<(BotTableId, u32)>,
}

/// A list about to be done.
#[derive(Debug, Clone)]
pub struct NewBatch {
    pub id: BatchId,
    pub flow_id: FlowId,
    pub person: PersonId,
    /// What the list is called.
    pub name: String,
    pub items: Vec<ItemToDo>,
    pub at_once: u32,
    /// The first item goes alone, and is shown before the others begin.
    pub first_alone: bool,
    pub at: i64,
}

/// An item of a list, as the screens show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchItem {
    pub label: String,
    pub state: Stand,
    /// Why it was passed over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    /// What is being done for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
}

/// A list being done, as the screens show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub id: BatchId,
    pub flow_id: FlowId,
    pub name: String,
    pub state: BatchState,
    pub total: u32,
    pub done: u32,
    pub passed: u32,
    pub failed: u32,
    /// How long one item takes, once some were done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_ms: Option<i64>,
    /// What the whole list should cost, judging by the items done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    pub at_once: u32,
    pub items: Vec<BatchItem>,
}

/// A list whose person is to be told how it stands.
#[derive(Debug, Clone)]
pub struct BatchNews {
    /// Of the first item.
    pub conversation_id: Option<ConversationId>,
    pub person: PersonId,
    pub name: String,
    pub state: BatchState,
    pub done: u32,
    pub total: u32,
}

impl Store {
    /// Begins a list, with the flow as it is now.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow, it waits to be accepted, a bot of it is not the
    /// person's to use, or the list is empty or too long.
    pub async fn start_batch(&self, batch: NewBatch) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if batch.items.is_empty() || batch.items.len() > MOST_ITEMS {
                return Err(StoreError::Refused(format!(
                    "a list has 1 to {MOST_ITEMS} items"
                )));
            }
            let sql = "SELECT 1 FROM flow_batches WHERE id = ?1";
            if connection.prepare_cached(sql)?.exists([&batch.id])? {
                return Ok(());
            }
            let sql = "SELECT project_id FROM flows WHERE id = ?1";
            let project_id: ProjectId = connection
                .query_row(sql, [&batch.flow_id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("flow"))?;
            let plan = versions::plan(connection, &batch.flow_id)?
                .ok_or_else(|| StoreError::Refused("the flow waits to be accepted".to_owned()))?;
            usable_by(connection, &plan, &batch.person)?;
            let sql = "INSERT INTO flow_batches (id, flow_id, project_id, person_id, name, plan,
                    at_once, first_alone, state, started_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
            connection.execute(
                sql,
                params![
                    batch.id,
                    batch.flow_id,
                    project_id,
                    batch.person,
                    batch.name,
                    written(&plan),
                    batch.at_once.clamp(1, MOST_AT_ONCE as u32),
                    batch.first_alone && batch.items.len() > 1,
                    BatchState::Running,
                    batch.at,
                ],
            )?;
            let sql = "INSERT INTO flow_batch_items (batch_id, position, label, text, table_id,
                    row_id, state)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
            let mut item = connection.prepare_cached(sql)?;
            for (position, one) in (0_u32..).zip(&batch.items) {
                let (table_id, row_id) = one.row.clone().unzip();
                item.execute(params![
                    batch.id,
                    position,
                    one.label,
                    one.text,
                    table_id,
                    row_id,
                    Stand::Wait
                ])?;
            }
            go(connection, &batch.id, batch.at)
        };
        self.writer.write(change).await
    }

    /// Stops a list and everything it is doing.
    ///
    /// # Errors
    ///
    /// Fails when there is no such list of the person.
    pub async fn stop_batch(
        &self,
        id: BatchId,
        by: PersonId,
        at: i64,
    ) -> Result<Stopping, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flow_batches SET state = ?3, ended_at = ?4, told = 1
                WHERE id = ?1 AND person_id = ?2";
            if connection.execute(sql, params![id, by, BatchState::Stopped, at])? == 0 {
                return Err(StoreError::NotFound("list"));
            }
            let sql = "SELECT run_id FROM flow_batch_items
                WHERE batch_id = ?1 AND state = ?2 AND run_id IS NOT NULL";
            let runs = connection
                .prepare_cached(sql)?
                .query_map(params![id, Stand::On], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<FlowRunId>>>()?;
            let mut stopping = Stopping::default();
            for run_id in runs {
                stop(connection, &run_id, at, &mut stopping)?;
            }
            let sql = "UPDATE flow_batch_items SET state = ?2, ended_at = ?3
                WHERE batch_id = ?1 AND state IN (?4, ?5)";
            connection.execute(sql, params![id, Stand::Stopped, at, Stand::Wait, Stand::On])?;
            Ok(stopping)
        };
        self.writer.write(change).await
    }

    /// Goes on with the other items of a list whose first one the person was shown.
    ///
    /// # Errors
    ///
    /// Fails when there is no such list of the person waiting for that.
    pub async fn go_batch(&self, id: BatchId, by: PersonId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flow_batches SET state = ?3, first_alone = 0
                WHERE id = ?1 AND person_id = ?2 AND state = ?4";
            let states = params![id, by, BatchState::Running, BatchState::Shown];
            if connection.execute(sql, states)? == 0 {
                return Err(StoreError::NotFound("list"));
            }
            go(connection, &id, at)
        };
        self.writer.write(change).await
    }

    /// The lists of a project a person has under way, and those that ended since `since`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn batches(
        &self,
        project_id: ProjectId,
        person: PersonId,
        since: i64,
    ) -> Result<Vec<Batch>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT b.id, b.flow_id, b.name, b.state, count(*),
                    count(*) FILTER (WHERE i.state = 'done'),
                    count(*) FILTER (WHERE i.state = 'off'),
                    count(*) FILTER (WHERE i.state = 'failed'),
                    CAST(avg(i.ended_at - i.started_at) FILTER (WHERE i.state = 'done') AS INTEGER),
                    (SELECT sum(t.cost_usd) FROM flow_runs r JOIN turns t ON t.run = r.id
                        WHERE r.batch = b.id AND r.state <> 'running'),
                    b.at_once
                FROM flow_batches b JOIN flow_batch_items i ON i.batch_id = b.id
                WHERE b.project_id = ?1 AND b.person_id = ?2
                    AND (b.ended_at IS NULL OR b.ended_at > ?3)
                GROUP BY b.id ORDER BY b.started_at DESC";
            let mut query = connection.prepare_cached(sql)?;
            let batches = query.query_map(params![project_id, person, since], |row| {
                read(connection, row)
            })?;
            Ok(batches.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The lists their person is to be told of. Each is given once.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_batch_news(&self) -> Result<Vec<BatchNews>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT (SELECT conversation_id FROM flow_batch_items
                        WHERE batch_id = b.id AND position = 0), b.person_id, b.name, b.state,
                    count(*) FILTER (WHERE i.state = 'done'), count(*)
                FROM flow_batches b JOIN flow_batch_items i ON i.batch_id = b.id
                WHERE NOT b.told GROUP BY b.id";
            let news = connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(BatchNews {
                        conversation_id: row.get(0)?,
                        person: row.get(1)?,
                        name: row.get(2)?,
                        state: row.get(3)?,
                        done: row.get(4)?,
                        total: row.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let sql = "UPDATE flow_batches SET told = 1 WHERE NOT told";
            connection.prepare_cached(sql)?.execute([])?;
            Ok(news)
        };
        self.writer.write(change).await
    }

    /// What the last run of a flow that was done cost.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_cost(&self, id: FlowId) -> Result<Option<f64>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT sum(cost_usd) FROM turns WHERE run = (SELECT id FROM flow_runs
                WHERE flow_id = ?1 AND state = 'done' ORDER BY rowid DESC LIMIT 1)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&id], |row| row.get(0))?)
        })
        .await
    }
}

fn read(connection: &Connection, row: &Row<'_>) -> rusqlite::Result<Batch> {
    let id: BatchId = row.get(0)?;
    let state: BatchState = row.get(3)?;
    let total: u32 = row.get(4)?;
    let done: u32 = row.get(5)?;
    let passed: u32 = row.get(6)?;
    let failed: u32 = row.get(7)?;
    let spent: Option<f64> = row.get(9)?;
    let finished = done + passed + failed;
    let sql = "SELECT i.label, i.state, i.why, i.conversation_id,
            (SELECT coalesce(s.title, s.task) FROM flow_run_steps s
                WHERE s.run_id = i.run_id AND s.state = 'on' ORDER BY s.position LIMIT 1)
        FROM flow_batch_items i WHERE i.batch_id = ?1
            AND (i.state IN ('on', 'off', 'failed') OR i.position = 0 AND ?2)
        ORDER BY i.state <> 'on', i.position LIMIT ?3";
    let items = connection
        .prepare_cached(sql)?
        .query_map(params![id, state == BatchState::Shown, MOST_TOLD], |row| {
            Ok(BatchItem {
                label: row.get(0)?,
                state: row.get(1)?,
                why: row.get(2)?,
                conversation_id: row.get(3)?,
                step: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Batch {
        flow_id: row.get(1)?,
        name: row.get(2)?,
        state,
        total,
        done,
        passed,
        failed,
        item_ms: row.get(8)?,
        cost_usd: spent
            .filter(|_| finished > 0)
            .map(|spent| spent / f64::from(finished) * f64::from(total)),
        at_once: row.get(10)?,
        items,
        id,
    })
}

/// Looks at every list under way. Called whenever a run may have ended.
pub(super) fn advance(connection: &Connection, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT id FROM flow_batches WHERE state = ?1";
    let under_way = connection
        .prepare_cached(sql)?
        .query_map([BatchState::Running], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<BatchId>>>()?;
    for id in under_way {
        go(connection, &id, at)?;
    }
    Ok(())
}

/// Notes what ended of a list and begins what there is room for.
fn go(connection: &Connection, id: &BatchId, at: i64) -> Result<(), StoreError> {
    let at = match at {
        1.. => at,
        _ => connection.query_row("SELECT unixepoch() * 1000", [], |row| row.get(0))?,
    };
    note_ended(connection, id, at)?;
    // A run may end as it opens, which makes room again.
    loop {
        begin(connection, id, at)?;
        if note_ended(connection, id, at)? == 0 {
            break;
        }
    }
    let sql = "UPDATE flow_batches SET state = ?2, ended_at = ?3, told = 0
        WHERE id = ?1 AND state = ?4 AND NOT EXISTS (SELECT 1 FROM flow_batch_items
            WHERE batch_id = ?1 AND state IN (?5, ?6))";
    connection.prepare_cached(sql)?.execute(params![
        id,
        BatchState::Done,
        at,
        BatchState::Running,
        Stand::Wait,
        Stand::On
    ])?;
    Ok(())
}

/// Says how the items whose run ended went, and how many they are.
fn note_ended(connection: &Connection, id: &BatchId, at: i64) -> rusqlite::Result<usize> {
    let sql = "UPDATE flow_batch_items AS i SET state = CASE WHEN r.why IS NOT NULL THEN 'off'
                WHEN r.state = 'done' THEN 'done' WHEN r.state = 'failed' THEN 'failed'
                ELSE 'stopped' END,
            why = r.why, ended_at = ?2
        FROM flow_runs r WHERE r.id = i.run_id AND i.batch_id = ?1 AND i.state = 'on'
            AND r.state <> 'running'";
    let ended = connection.prepare_cached(sql)?.execute(params![id, at])?;
    // The conversation of an item was removed, and its run with it.
    let sql = "UPDATE flow_batch_items SET state = 'failed', ended_at = ?2
        WHERE batch_id = ?1 AND state = 'on' AND run_id IS NULL";
    let lost = connection.prepare_cached(sql)?.execute(params![id, at])?;
    Ok(ended + lost)
}

/// What every item of a list is done with.
struct Listed {
    flow_id: FlowId,
    project_id: ProjectId,
    person: PersonId,
    plan: Plan,
}

/// Opens the runs there is room for. The first item of a list that is shown goes alone, and the
/// list then waits for the person.
fn begin(connection: &Connection, id: &BatchId, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT flow_id, project_id, person_id, plan, at_once, first_alone,
            (SELECT count(*) FROM flow_batch_items WHERE batch_id = ?1 AND state = 'on'),
            (SELECT state FROM flow_batch_items WHERE batch_id = ?1 AND position = 0)
        FROM flow_batches WHERE id = ?1 AND state = ?2";
    let found = connection
        .prepare_cached(sql)?
        .query_row(params![id, BatchState::Running], |row| {
            let listed = Listed {
                flow_id: row.get(0)?,
                project_id: row.get(1)?,
                person: row.get(2)?,
                plan: json(row, 3)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?,
            };
            Ok((
                listed,
                row.get::<_, u32>(4)?,
                row.get::<_, bool>(5)?,
                row.get::<_, u32>(6)?,
                row.get::<_, Stand>(7)?,
            ))
        })
        .optional()?;
    let Some((listed, at_once, first_alone, on, first)) = found else {
        return Ok(());
    };
    let room = match first {
        Stand::Wait if first_alone => 1,
        Stand::On if first_alone => 0,
        _ if first_alone => {
            let sql = "UPDATE flow_batches SET state = ?2, told = 0 WHERE id = ?1";
            connection.execute(sql, params![id, BatchState::Shown])?;
            return Ok(());
        }
        _ => at_once.saturating_sub(on),
    };
    let mut opened = 0;
    while opened < room {
        let sql = "SELECT i.position, i.label, i.text, i.table_id IS NULL OR EXISTS
                (SELECT 1 FROM bot_rows w WHERE w.table_id = i.table_id AND w.id = i.row_id)
            FROM flow_batch_items i WHERE i.batch_id = ?1 AND i.state = 'wait'
            ORDER BY i.position LIMIT 1";
        let next = connection
            .prepare_cached(sql)?
            .query_row([id], |row| {
                Ok((
                    row.get::<_, u32>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            })
            .optional()?;
        let Some((position, label, text, there)) = next else {
            break;
        };
        if !there {
            passed_over(connection, id, position, Stand::Off, "removed", at)?;
            continue;
        }
        match open(connection, id, &listed, position, &label, &text, at) {
            Ok(()) => opened += 1,
            Err(StoreError::NotFound("agent")) => {
                passed_over(connection, id, position, Stand::Failed, "bot", at)?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn passed_over(
    connection: &Connection,
    id: &BatchId,
    position: u32,
    state: Stand,
    why: &str,
    at: i64,
) -> rusqlite::Result<()> {
    let sql = "UPDATE flow_batch_items SET state = ?3, why = ?4, ended_at = ?5
        WHERE batch_id = ?1 AND position = ?2";
    connection
        .prepare_cached(sql)?
        .execute(params![id, position, state, why, at])?;
    Ok(())
}

/// Opens the run of one item, in a conversation of its own.
fn open(
    connection: &Connection,
    id: &BatchId,
    listed: &Listed,
    position: u32,
    label: &str,
    text: &str,
    at: i64,
) -> Result<(), StoreError> {
    usable_by(connection, &listed.plan, &listed.person)?;
    let run_id = FlowRunId::random();
    let conversation_id = ConversationId::random();
    let message = NewMessage {
        id: MessageId::random(),
        at,
        text: text.to_owned(),
        answered: None,
        by: Some(listed.person.clone()).filter(|person| *person != PersonId::owner()),
        quotes: Vec::new(),
        uses: Vec::new(),
    };
    let title = format!("{} · {label}", listed.plan.name);
    insert(
        connection,
        &conversation_id,
        &listed.project_id,
        &title,
        at,
        owner_of_new(connection, &listed.person)?.as_ref(),
    )?;
    receive(
        connection,
        &conversation_id,
        &message,
        &[],
        author(&message),
    )?;
    open_run(
        connection,
        &Opening {
            run_id: &run_id,
            flow_id: &listed.flow_id,
            name: &listed.plan.name,
            conversation_id: &conversation_id,
            request: &message,
            routine_id: None,
            steps: &listed.plan.steps,
            on_fail: listed.plan.on_fail,
            batch: Some(id),
            guard: None,
            condition: None,
        },
    )?;
    let sql = "UPDATE flow_batch_items SET state = ?3, run_id = ?4, conversation_id = ?5,
            started_at = ?6
        WHERE batch_id = ?1 AND position = ?2";
    connection.prepare_cached(sql)?.execute(params![
        id,
        position,
        Stand::On,
        run_id,
        conversation_id,
        at
    ])?;
    Ok(())
}

/// Fails when a bot of the plan is not the person's to give work to.
fn usable_by(connection: &Connection, plan: &Plan, person: &PersonId) -> Result<(), StoreError> {
    plan.steps
        .iter()
        .filter_map(|step| step.agent_id.as_ref())
        .try_for_each(|agent_id| usable(connection, agent_id, person))
}
