//! What an automation would have done with what already happened: each event of a time passed
//! through what it asks for, without a bot and without doing anything.

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    AFTER, AutomationPlan, BOT_DONE, BOT_FAILED, BOT_WAITS, CALLED, Condition, FILE_ARRIVED,
    ITEM_DONE, ITEM_MADE, LONGEST_VALUE, MEETING_ENDED, NOTICE_ARRIVED, ONLY_LOGGED, OVER,
    SPENT_OVER, carries, events::units, holds, item_data,
};
use crate::{
    Item, PersonId, Store, StoreError,
    access::SEEN,
    items::{COLUMNS, item_of, json},
};

/// Events told one by one, the latest of all.
const TOLD: usize = 200;

/// What would have come of one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PastVerdict {
    Would,
    /// What it asks for is in the person's own words, which only a bot can judge.
    Maybe,
    No,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PastEntry {
    pub at: i64,
    pub title: String,
    pub verdict: PastVerdict,
}

/// The events of a time, and what would have come of them.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    #[serde(skip)]
    plan: AutomationPlan,
    pub total: u32,
    pub would: u32,
    pub maybe: u32,
    /// From when this is known, for what is only kept while somebody listens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// The latest first, once [`Tally::close`] was called.
    pub entries: Vec<PastEntry>,
}

/// What an event is called in a line of its own.
fn titled(data: &Map<String, Value>) -> String {
    ["title", "subject", "name", "address", "text"]
        .iter()
        .find_map(|name| data.get(*name)?.as_str())
        .unwrap_or_default()
        .to_owned()
}

impl Tally {
    #[must_use]
    pub fn new(plan: AutomationPlan) -> Self {
        Self {
            plan,
            total: 0,
            would: 0,
            maybe: 0,
            since: None,
            entries: Vec::new(),
        }
    }

    /// Passes an event through what the automation asks for. One of another kind, list or sender
    /// than it listens for is no event of its own.
    pub fn add(&mut self, at: i64, data: &Map<String, Value>) {
        if !carries(data, &self.plan.with) {
            return;
        }
        let verdict = match &self.plan.only_if {
            Some(Condition::Sentence { .. }) => PastVerdict::Maybe,
            condition if holds(data, condition.as_ref()) => PastVerdict::Would,
            _ => PastVerdict::No,
        };
        self.keep(at, titled(data), verdict);
    }

    pub fn keep(&mut self, at: i64, title: String, verdict: PastVerdict) {
        self.total += 1;
        match verdict {
            PastVerdict::Would => self.would += 1,
            PastVerdict::Maybe => self.maybe += 1,
            PastVerdict::No => {}
        }
        self.entries.push(PastEntry { at, title, verdict });
    }

    /// Puts the latest first and keeps only as many as are told.
    #[must_use]
    pub fn close(mut self) -> Self {
        self.entries
            .sort_by_key(|entry| std::cmp::Reverse(entry.at));
        self.entries.truncate(TOLD);
        self
    }
}

impl Store {
    /// What the database knows of the events a plan listens for between two moments, of what that
    /// person may see. E-mail, events of a calendar and times of things are not found here.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn past_events(
        &self,
        person: PersonId,
        plan: AutomationPlan,
        from: i64,
        to: i64,
    ) -> Result<Tally, StoreError> {
        self.read(move |connection| {
            let mut tally = Tally::new(plan);
            gather_past(connection, &person, from, to, &mut tally)?;
            Ok(tally)
        })
        .await
    }

    /// The things of a person with a day between two, `YYYY-MM-DD`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn dated_items(
        &self,
        person: PersonId,
        from: String,
        to: String,
    ) -> Result<Vec<Item>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {COLUMNS} FROM items WHERE day BETWEEN ?2 AND ?3 AND {SEEN} ORDER BY day"
            );
            Ok(connection
                .prepare_cached(&sql)?
                .query_map(params![person, from, to], item_of)?
                .collect::<Result<_, _>>()?)
        })
        .await
    }
}

fn gather_past(
    connection: &Connection,
    person: &PersonId,
    from: i64,
    to: i64,
    tally: &mut Tally,
) -> Result<(), StoreError> {
    let event = tally.plan.event.clone();
    let event = event.as_str();
    let values = params![person, from, to];
    match event {
        ITEM_MADE | ITEM_DONE => {
            let column = if event == ITEM_MADE {
                "created_at"
            } else {
                "done_at"
            };
            let sql = format!(
                "SELECT {COLUMNS} FROM items WHERE {column} BETWEEN ?2 AND ?3 AND {SEEN}
                    AND ifnull(conversation_id NOT IN unkept, 1)"
            );
            let mut statement = connection.prepare_cached(&sql)?;
            for item in statement.query_map(values, item_of)? {
                let item = item?;
                let at = match event {
                    ITEM_MADE => Some(item.created_at),
                    _ => item.done_at,
                };
                tally.add(at.unwrap_or(from), &item_data(&item));
            }
        }
        FILE_ARRIVED => each(
            connection,
            "SELECT a.at, json_object('file', a.id, 'title', a.name, 'type', a.kind)
            FROM attachments a JOIN conversations c ON c.id = a.conversation_id
            WHERE a.at BETWEEN ?2 AND ?3 AND ifnull(c.owner = ?1, 1) AND c.unkept_of IS NULL
                AND a.made IS NULL AND a.said_in IS NULL AND a.recorded IS NULL",
            values,
            tally,
        )?,
        BOT_DONE | BOT_FAILED => {
            let state = if event == BOT_DONE { "done" } else { "failed" };
            let sql = format!(
                "SELECT t.ended_at, json_object('bot', g.id, 'name', g.name, 'text',
                    substr(ifnull(m.text, ''), 1, {LONGEST_VALUE}))
                FROM turns t JOIN agents g ON g.id = t.agent_id
                    JOIN conversations c ON c.id = t.conversation_id
                    LEFT JOIN messages m ON m.seq = t.answer
                WHERE t.ended_at BETWEEN ?2 AND ?3 AND t.asker = ?1 AND t.state = '{state}'
                    AND t.asked = 0 AND t.silent = 0 AND t.quiet = 0 AND c.unkept_of IS NULL
                    AND NOT EXISTS (SELECT 1 FROM flow_runs f
                        WHERE f.id = t.run AND f.guard = 'test')"
            );
            each(connection, &sql, values, tally)?;
        }
        BOT_WAITS => {
            let after = tally.plan.with.get(AFTER);
            let patience = after.and_then(|after| after.parse().ok()).unwrap_or(30_i64);
            each(
                connection,
                "SELECT p.asked_at + ?4, json_object('bot', g.id, 'name', g.name, 'text', p.target)
                FROM approvals p JOIN turns t ON t.id = p.turn JOIN agents g ON g.id = p.agent_id
                WHERE p.asked_at + ?4 BETWEEN ?2 AND ?3 AND t.asker = ?1
                    AND ifnull(p.answered_at > p.asked_at + ?4, 1)",
                params![person, from, to, patience.saturating_mul(60_000)],
                tally,
            )?;
        }
        MEETING_ENDED => each(
            connection,
            "SELECT m.ended_at, json_object('title', m.title)
            FROM meetings m JOIN conversations c ON c.id = m.conversation_id
            WHERE m.ended_at BETWEEN ?2 AND ?3 AND ifnull(c.owner = ?1, 1)
                AND c.unkept_of IS NULL",
            values,
            tally,
        )?,
        // Only as far back as their text is kept.
        NOTICE_ARRIVED => each(
            connection,
            "SELECT at, json_object('app', app, 'title', title, 'text', text)
            FROM phone_notices WHERE person_id = ?1 AND at BETWEEN ?2 AND ?3",
            values,
            tally,
        )?,
        SPENT_OVER => spending(connection, person, from, to, tally)?,
        _ if ONLY_LOGGED.contains(&event) => logged(connection, person, from, to, tally)?,
        _ => {}
    }
    Ok(())
}

/// The events of a query of their moment and what they carry.
fn each(
    connection: &Connection,
    sql: &str,
    values: impl rusqlite::Params,
    tally: &mut Tally,
) -> rusqlite::Result<()> {
    let mut statement = connection.prepare_cached(sql)?;
    let mut rows = statement.query(values)?;
    while let Some(row) = rows.next()? {
        tally.add(row.get(0)?, &json(row, 1)?.unwrap_or_default());
    }
    Ok(())
}

/// The moment the spending of each month went over the amount.
fn spending(
    connection: &Connection,
    person: &PersonId,
    from: i64,
    to: i64,
    tally: &mut Tally,
) -> rusqlite::Result<()> {
    let over = tally.plan.with.get(OVER);
    let Some(over) = over.and_then(|over| over.trim().parse::<f64>().ok()) else {
        return Ok(());
    };
    let sql = "SELECT substr(day, 1, 7), json_extract(data, '$.amount.currency'),
            json_extract(data, '$.amount.cents'), created_at
        FROM items WHERE kind = 'expense' AND (owner IS NULL OR owner = ?1)
            AND day >= strftime('%Y-%m-01', ?2 / 1000, 'unixepoch')
            AND day <= strftime('%Y-%m-31', ?3 / 1000, 'unixepoch')
            AND data ->> '$.amount' IS NOT NULL
        ORDER BY 1, 2, created_at";
    let mut statement = connection.prepare_cached(sql)?;
    let mut rows = statement.query(params![person, from, to])?;
    let mut summed: Option<(String, String)> = None;
    let mut total = 0_i64;
    let mut told = false;
    while let Some(row) = rows.next()? {
        let of: (String, String) = (row.get(0)?, row.get(1)?);
        if summed.as_ref() != Some(&of) {
            (total, told) = (0, false);
        }
        total = total.saturating_add(row.get(2)?);
        let amount = units(total);
        let at: i64 = row.get(3)?;
        if !told && amount.as_f64().is_some_and(|amount| amount > over) {
            told = true;
            if (from..=to).contains(&at) {
                let data = [
                    ("amount", amount),
                    ("currency", of.1.as_str().into()),
                    ("month", of.0.as_str().into()),
                    ("title", of.0.as_str().into()),
                ];
                let data = data.map(|(name, value)| (name.to_owned(), value));
                tally.add(at, &data.into_iter().collect());
            }
        }
        summed = Some(of);
    }
    Ok(())
}

/// Those kept nowhere but in the log, which begins when something first listened for them.
fn logged(
    connection: &Connection,
    person: &PersonId,
    from: i64,
    to: i64,
    tally: &mut Tally,
) -> rusqlite::Result<()> {
    let event = tally.plan.event.clone();
    // A call reaches one address: what came to another automation is not its own.
    let called = (event == CALLED).then(|| tally.plan.id.clone());
    let sql = "SELECT min(at) FROM (
            SELECT min(at) AS at FROM event_log WHERE event = ?1 AND ifnull(owner = ?2, 1)
                AND ifnull(automation = ?3, 1)
            UNION ALL
            SELECT min(since) FROM automations WHERE person_id = ?2 AND event = ?1 AND enabled
                AND ifnull(id = ?3, 1))";
    let since: Option<i64> = connection
        .prepare_cached(sql)?
        .query_row(params![event, person, called], |row| row.get(0))?;
    // What nobody ever listened for is known from now on, not from always.
    tally.since = Some(since.unwrap_or(to));
    each(
        connection,
        "SELECT at, data FROM event_log WHERE event = ?1 AND at BETWEEN ?2 AND ?3
            AND ifnull(owner = ?4, 1) AND ifnull(automation = ?5, 1)",
        params![event, from, to, person, called],
        tally,
    )
}
