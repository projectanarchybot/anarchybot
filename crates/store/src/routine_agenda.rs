//! The runs of the routines between two moments, for the calendar of what the bots did.

use rusqlite::params;

use crate::{
    AgentId, ProjectId, RoutineId, RoutineRun, Sight, Store, StoreError, When,
    access::seen,
    routines::{RUN_COLUMNS, RUN_TABLES, read_run},
};

/// The start of an answer is all a line of the calendar shows.
const LONGEST_GAVE: u32 = 200;

/// A run of a routine, with what it answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    pub routine_id: RoutineId,
    pub run: RoutineRun,
    /// The start of its answer, when the person sees the conversation it is in.
    pub gave: Option<String>,
}

/// What of a routine says when it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub id: RoutineId,
    pub name: String,
    /// The bots that do it, the first one first.
    pub bots: Vec<AgentId>,
    pub when: When,
    pub zone: String,
    pub until: Option<String>,
    pub per_day: Option<u32>,
    /// The next time by the clock. Absent for one that is off, or runs otherwise.
    pub next: Option<i64>,
}

impl Store {
    /// The routines of a project that `sight` sees, with the little a calendar needs of each.
    /// Those of a flow that waits run at no time.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn planned_routines(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<Vec<Planned>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT o.id, o.name, o.agent_id, o.schedule, o.zone, o.ends_on, o.per_day,
                    iif(f.paused, NULL, o.next_at),
                    (SELECT json_group_array(b.agent_id) FROM
                        (SELECT agent_id FROM routine_bots WHERE routine_id = o.id
                            ORDER BY position) b)
                FROM routines o LEFT JOIN flows f ON f.id = o.flow_id
                WHERE o.project_id = ?1 AND {} ORDER BY o.created_at, o.id",
                seen("o", 2)
            );
            let planned = connection
                .prepare_cached(&sql)?
                .query_map(params![project_id, sight], |row| {
                    let mut bots = vec![row.get::<_, AgentId>(2)?];
                    let others: String = row.get(8)?;
                    let others: Vec<String> = serde_json::from_str(&others).unwrap_or_default();
                    bots.extend(others.iter().filter_map(|one| one.parse().ok()));
                    Ok(Planned {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        bots,
                        when: row.get(3)?,
                        zone: row.get(4)?,
                        until: row.get(5)?,
                        per_day: row.get(6)?,
                        next: row.get(7)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(planned)
        })
        .await
    }

    /// The runs that began from `from` and before `to`, of the routines of a project that `sight`
    /// sees, the earliest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn ran_between(
        &self,
        project_id: ProjectId,
        sight: Sight,
        from: i64,
        to: i64,
    ) -> Result<Vec<Ran>, StoreError> {
        self.read(move |connection| {
            let of_project = format!("o.project_id = ?1 AND {}", seen("o", 2));
            let sql = format!(
                "{RUN_COLUMNS}, r.routine_id, (SELECT substr(x.text, 1, {LONGEST_GAVE})
                    FROM messages x JOIN conversations c ON c.id = x.conversation_id
                    WHERE x.seq = t.answer AND {conversation})
                {RUN_TABLES} JOIN routines o ON o.id = r.routine_id
                WHERE {of_project} AND r.at >= ?3 AND r.at < ?4
                UNION ALL SELECT q.at, 'done', q.took_ms, q.cost_usd, q.conversation_id,
                    q.message_id, 1, q.agent_id, q.routine_id, NULL
                FROM quiet_runs q JOIN routines o ON o.id = q.routine_id
                WHERE {of_project} AND q.at >= ?3 AND q.at < ?4
                ORDER BY 1",
                conversation = seen("c", 2),
            );
            let values = params![project_id, sight, from, to];
            let ran = connection
                .prepare_cached(&sql)?
                .query_map(values, |row| {
                    Ok(Ran {
                        run: read_run(row)?,
                        routine_id: row.get(8)?,
                        gave: row.get(9)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(ran)
        })
        .await
    }
}
