//! What one run did and what of it comes back, so that it can be taken back as a whole, once.
//!
//! What a run did is what its conversation changed while it ran: the history of the things, what
//! left the folders of the bots, the settings and what was learned.

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::Value;

use crate::{
    AutomationId, Back, ConversationId, PersonId, Store, StoreError, access::SEEN, items::json,
};

/// One thing a run did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunEntry {
    /// As in the list of all that bots did: the record it comes from and its name there.
    pub id: String,
    pub kind: String,
    pub title: String,
    /// Of a thing: its kind, where it is and its amount.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<Value>,
    pub back: Back,
}

/// When and where a run did what it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSpan {
    pub conversation_id: ConversationId,
    pub from: i64,
    pub to: i64,
}

/// A run that ended, and all it did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunBack {
    pub seq: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undone_at: Option<i64>,
    #[serde(skip)]
    pub span: RunSpan,
    pub entries: Vec<RunEntry>,
}

const RUNS: &str = "SELECT r.seq, r.undone_at, f.conversation_id, f.started_at, f.ended_at
    FROM automation_runs r JOIN automations a ON a.id = r.automation
        JOIN flow_runs f ON f.id = r.run
    WHERE a.person_id = ?1 AND a.id = ?2 AND r.state <> 'skipped' AND f.ended_at IS NOT NULL
        AND ifnull(r.seq = ?3, 1)
    ORDER BY r.seq DESC LIMIT ?4";

impl Store {
    /// The runs of an automation of a person that ended and are still shown, the latest first, or
    /// only the run `seq`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn runs_back(
        &self,
        person: PersonId,
        id: AutomationId,
        seq: Option<i64>,
    ) -> Result<Vec<RunBack>, StoreError> {
        self.read(move |connection| {
            let mut runs = connection
                .prepare_cached(RUNS)?
                .query_map(params![person, id, seq, super::SHOWN], |row| {
                    Ok(RunBack {
                        seq: row.get(0)?,
                        undone_at: row.get(1)?,
                        span: RunSpan {
                            conversation_id: row.get(2)?,
                            from: row.get(3)?,
                            to: row.get(4)?,
                        },
                        entries: Vec::new(),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for run in &mut runs {
                run.entries = entries(connection, &person, &run.span)?;
            }
            Ok(runs)
        })
        .await
    }

    /// Marks a run of the person as taken back. `false` when it already was.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn mark_undone(
        &self,
        person: PersonId,
        id: AutomationId,
        seq: i64,
        at: i64,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE automation_runs SET undone_at = ?4
                WHERE seq = ?3 AND automation = ?2 AND undone_at IS NULL
                    AND EXISTS (SELECT 1 FROM automations WHERE id = ?2 AND person_id = ?1)";
            Ok(connection.execute(sql, params![person, id, seq, at])? > 0)
        };
        self.writer.write(change).await
    }
}

fn entries(
    connection: &Connection,
    person: &PersonId,
    span: &RunSpan,
) -> Result<Vec<RunEntry>, StoreError> {
    let mut entries = things(connection, person, span)?;
    entries.extend(others(connection, person, span)?);
    Ok(entries)
}

/// The things the run changed: those it made first, as they are what it is called by, and the
/// latest first.
fn things(
    connection: &Connection,
    person: &PersonId,
    span: &RunSpan,
) -> Result<Vec<RunEntry>, StoreError> {
    // Of each: whether the run made it, whether nothing else changed it since, and as it is or
    // last was.
    let sql = format!(
        "SELECT c.item, max(c.version), min(c.before IS NULL),
            (SELECT ifnull(x.conversation = ?2 AND x.at BETWEEN ?3 AND ?4, 0) FROM item_changes x
                WHERE x.item = c.item ORDER BY x.seq DESC LIMIT 1),
            (SELECT json_object('title', i.title, 'kind', i.kind, 'list', i.list,
                'data', json(i.data)) FROM items i WHERE i.id = c.item),
            (SELECT x.before FROM item_changes x WHERE x.item = c.item AND x.before IS NOT NULL
                ORDER BY x.seq DESC LIMIT 1)
        FROM item_changes c
        WHERE c.conversation = ?2 AND c.at BETWEEN ?3 AND ?4 AND {SEEN}
        GROUP BY c.item ORDER BY min(c.before IS NULL) DESC, max(c.seq) DESC"
    );
    let values = params![person, span.conversation_id, span.from, span.to];
    let found = connection
        .prepare_cached(&sql)?
        .query_map(values, |row| {
            let now: Option<Value> = json(row, 4)?;
            let made: bool = row.get(2)?;
            let ours: bool = row.get(3)?;
            let kind = match (made, now.is_some()) {
                (true, _) => "noted",
                (false, false) => "dropped",
                (false, true) => "changed",
            };
            let thing = now.map_or_else(|| json(row, 5), |now| Ok(Some(now)))?;
            let thing = thing.unwrap_or_default();
            let text = |name: &str| thing[name].as_str().map(str::to_owned);
            Ok(RunEntry {
                id: format!(
                    "item:{}:{}",
                    row.get::<_, String>(0)?,
                    row.get::<_, u32>(1)?
                ),
                kind: kind.to_owned(),
                title: text("title").unwrap_or_default(),
                item_kind: text("kind"),
                list: text("list").filter(|list| !list.is_empty()),
                amount: thing["data"].get("amount").cloned(),
                back: if ours { Back::Undo } else { Back::Changed },
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(found)
}

/// What the run did that is no change of a thing.
fn others(
    connection: &Connection,
    person: &PersonId,
    span: &RunSpan,
) -> Result<Vec<RunEntry>, StoreError> {
    let sql = "SELECT 'deed:' || seq, kind, title,
            CASE WHEN undone_at IS NOT NULL THEN 'undone' WHEN back IS NULL THEN 'never'
                ELSE 'undo' END, at
        FROM deeds WHERE person = ?1 AND turn IN (SELECT id FROM turns
            WHERE conversation_id = ?2 AND started_at BETWEEN ?3 AND ?4)
        UNION ALL
        SELECT 'adjust:' || id, 'adjusted', ifnull(name, setting),
            CASE WHEN undone_at IS NOT NULL THEN 'undone' ELSE 'undo' END, at
        FROM adjustments WHERE person = ?1 AND conversation_id = ?2 AND at BETWEEN ?3 AND ?4
            AND before IS NOT NULL AND after IS NOT NULL
        UNION ALL
        SELECT 'note:' || id, 'learned', text, 'forget', at
        FROM memory_notes WHERE owner = ?1 AND conversation_id = ?2 AND at BETWEEN ?3 AND ?4
            AND archived_at IS NULL AND origin <> 'imported'
        ORDER BY 5 DESC";
    let values = params![person, span.conversation_id, span.from, span.to];
    let found = connection
        .prepare_cached(sql)?
        .query_map(values, |row| {
            Ok(RunEntry {
                id: row.get(0)?,
                kind: row.get(1)?,
                title: row.get(2)?,
                item_kind: None,
                list: None,
                amount: None,
                back: Back::from_name(row.get_ref(3)?.as_str()?),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(found)
}
