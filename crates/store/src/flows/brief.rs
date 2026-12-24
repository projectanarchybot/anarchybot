//! What the turn of a step is given.

use rusqlite::{Connection, OptionalExtension, params};

use super::{Way, machine};
use crate::{FlowRunId, Guard, Stand, TurnId, items::json};

/// What the turn of a step is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepBrief {
    pub flow: String,
    /// What the person asked, which opened the run.
    pub request: String,
    /// What the steps on the way here delivered: who did one and the last thing they said.
    /// Nobody named is the person.
    pub delivered: Vec<(Option<String>, String)>,
    pub task: String,
    /// What the person added when letting it go on.
    pub added: Option<String>,
    /// The ways to choose from, when the bot has to choose one.
    pub ways: Vec<Way>,
    /// Set for the run of an automation.
    pub guard: Option<Guard>,
    /// What has to be so for anything to be done, told to the first step.
    pub condition: Option<String>,
    /// It may send back what it received to be corrected.
    pub back: bool,
    /// It is being done again because of this.
    pub returned: Option<Returned>,
    /// The list whose item it is done for.
    pub each: Option<String>,
    /// It is past its deadline.
    pub late: bool,
}

/// Why a step is done again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Returned {
    /// The bot that sent it back.
    pub by: Option<String>,
    pub wrong: String,
    /// What it had delivered.
    pub previous: Option<String>,
}

pub(crate) fn brief(connection: &Connection, turn: TurnId) -> rusqlite::Result<Option<StepBrief>> {
    let sql = "SELECT r.id, r.name, m.text, s.task, s.added, t.run_step, s.ways,
            r.guard, iif(t.run_step = 0, r.condition, NULL), s.back IS NOT NULL, s.returned,
            (SELECT name FROM agents WHERE id = s.returned_by),
            (SELECT text FROM messages WHERE seq = (SELECT answer FROM turns
                WHERE run = r.id AND run_step = s.position AND state = 'done' AND id <= s.since
                ORDER BY id DESC LIMIT 1)),
            (SELECT name FROM flow_batches WHERE id = r.batch), s.late_at IS NOT NULL
        FROM turns t JOIN flow_runs r ON r.id = t.run
        JOIN flow_run_steps s ON s.run_id = r.id AND s.position = t.run_step
        JOIN messages m ON m.seq = r.request WHERE t.id = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| {
            let run_id: FlowRunId = row.get(0)?;
            let ways: Vec<Way> = json(row, 6)?.unwrap_or_default();
            let wrong: Option<String> = row.get(10)?;
            let returned = match wrong {
                Some(wrong) => Some(Returned {
                    wrong,
                    by: row.get(11)?,
                    previous: row.get(12)?,
                }),
                None => None,
            };
            Ok(StepBrief {
                flow: row.get(1)?,
                request: row.get(2)?,
                task: row.get(3)?,
                added: row.get(4)?,
                delivered: delivered(connection, &run_id, row.get(5)?)?,
                ways: if machine::chooses(&ways) {
                    ways
                } else {
                    Vec::new()
                },
                guard: row.get(7)?,
                condition: row.get(8)?,
                back: row.get(9)?,
                returned,
                each: row.get(13)?,
                late: row.get(14)?,
            })
        })
        .optional()
}

/// What each step that leads to `position` delivered. Those of ways not taken never ran, and
/// those beside it are none of its business.
fn delivered(
    connection: &Connection,
    run_id: &FlowRunId,
    position: u32,
) -> rusqlite::Result<Vec<(Option<String>, String)>> {
    // A turn that never started is a request, which delivers nothing.
    let sql = "SELECT s.ways, s.state, a.name, m.text, s.said FROM flow_run_steps s
        LEFT JOIN agents a ON a.id = s.agent_id
        LEFT JOIN messages m ON m.seq = (SELECT answer FROM turns
            WHERE run = s.run_id AND run_step = s.position AND state = 'done'
                AND started_at IS NOT NULL
            ORDER BY id DESC LIMIT 1)
        WHERE s.run_id = ?1 ORDER BY s.position";
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query(params![run_id])?;
    let mut steps = Vec::new();
    while let Some(row) = rows.next()? {
        let ways: Vec<Way> = json(row, 0)?.unwrap_or_default();
        let done = row.get::<_, Stand>(1)? == Stand::Done;
        let text: Option<String> = row.get(3)?;
        let said: Option<String> = row.get(4)?;
        steps.push((ways, done, row.get::<_, Option<String>>(2)?, text, said));
    }
    let ways: Vec<&[Way]> = steps.iter().map(|step| step.0.as_slice()).collect();
    let position = position as usize;
    let leads = machine::leading_to(&ways, position);
    let mut delivered = Vec::new();
    for ((_, done, name, text, said), leads) in steps.into_iter().zip(leads).take(position) {
        if !(done && leads) {
            continue;
        }
        if let Some(text) = text {
            delivered.push((name, text));
        }
        if let Some(said) = said {
            delivered.push((None, said));
        }
    }
    Ok(delivered)
}
