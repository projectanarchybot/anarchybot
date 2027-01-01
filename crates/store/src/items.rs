//! The things of the assistant: one table for every kind, with the history of each change.
//!
//! Every read and write takes who is looking ([`Sight`]), and nothing of another person is found,
//! counted, restored or named: an id of theirs is an id that does not exist.

use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter, types::Value as Sql};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

mod views;

pub use views::{KindCount, ListChange, Money, MoneyMonth, Subscriptions};

use crate::{
    AgentId, BinKind, ConversationId, Happening, ITEM_DONE, ITEM_MADE, ItemId, PersonId, Priority,
    Stage, Store, StoreError,
    access::{OPEN_TO, SEEN},
    automations::{self, item_data},
    binned, board, documents,
    fuzzy::{self, Vocabulary},
    parts,
    search::query,
    teamwork,
};

/// Who is looking: a person reaches their own things and everybody's, `None` only everybody's.
pub type Sight = Option<PersonId>;

/// How long the history of the changes is kept.
const HISTORY_KEPT: i64 = 90 * 24 * 60 * 60 * 1000;
/// Changes of one item shown at most.
const HISTORY_SHOWN: u32 = 100;
/// Items the clock takes at a time, so that one pass never holds the writer long.
const DUE_AT_ONCE: u32 = 100;

pub(crate) const COLUMNS: &str =
    "id, kind, owner, list, title, text, data, day, due_at, zone, repeat,
    remind_at, insist, done_at, version, made_by, conversation_id, created_at, changed_at, stage,
    agent_id, position, steps_done, steps_total, reason, ring, priority, parent, waits_for,
    proposed";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: ItemId,
    pub kind: String,
    /// Absent: everybody's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<PersonId>,
    pub list: String,
    pub title: String,
    pub text: String,
    /// The fields of its kind.
    pub data: Map<String, Value>,
    /// `YYYY-MM-DD` in its zone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<String>,
    /// The instant, only when it has an hour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_at: Option<i64>,
    pub zone: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remind_at: Option<i64>,
    pub insist: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done_at: Option<i64>,
    pub version: u32,
    /// A person, or the name of the agent.
    pub made_by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    pub created_at: i64,
    pub changed_at: i64,
    /// Only of a task, as are the ones below.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<Stage>,
    /// Who does it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    /// Sorts the cards of a stage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
    /// Why the agent left it undone: a kind of failure, or `stopped`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Who the bot calls when its time comes, and not only tells.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ring: Option<PersonId>,
    /// Of a task. A part has that of its task.
    #[serde(default)]
    pub priority: Priority,
    /// The task this one is a part of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ItemId>,
    /// The part of the same task it waits for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<ItemId>,
    /// A part a bot suggested and the person has not taken yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
}

/// Steps of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Period {
    Day,
    Week,
    Month,
    Year,
}

/// How a thing repeats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repeat {
    pub every: Period,
    /// Of a week: 1 is Monday.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weekdays: Vec<u8>,
    /// Of a month or a year. A day past the end of a month is its last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month_day: Option<u8>,
    /// Of a year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<u8>,
    /// `HH:MM`, more than one a day. Empty: the hour the thing has, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub times: Vec<String>,
    /// The last day, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ItemFilter {
    pub kind: Option<String>,
    pub list: Option<String>,
    /// Words of the title or the notes.
    pub text: Option<String>,
    /// The first and last day, `YYYY-MM-DD`.
    pub from: Option<String>,
    pub to: Option<String>,
    pub done: Option<bool>,
    pub stage: Option<Stage>,
    pub agent_id: Option<AgentId>,
    /// Only what was done from this moment on.
    pub done_since: Option<i64>,
    /// The parts of tasks in place of the tasks and the rest, which leave the parts out.
    pub parts: bool,
    pub limit: u32,
    pub offset: u32,
}

/// Who makes a change, and from where.
#[derive(Debug, Clone)]
pub struct Author {
    /// A person, or the name of an agent.
    pub by: String,
    pub conversation_id: Option<ConversationId>,
}

/// One change of an item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemChange {
    /// The version the change made.
    pub version: u32,
    /// Absent when it created the item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Item>,
    pub at: i64,
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
}

/// What to undo.
#[derive(Debug, Clone)]
pub enum Undo {
    /// The latest change of one item.
    Item(ItemId),
    /// Everything a conversation changed, as far as nothing else changed it since.
    Conversation(ConversationId),
    /// What it changed between two moments, as one run of an automation did.
    Span(ConversationId, i64, i64),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Undone {
    pub restored: Vec<ItemId>,
    /// Items of the conversation that others changed since, left as they are.
    pub left: usize,
}

/// What the clock keeps of an item whose reminder has come.
#[derive(Debug, Clone, PartialEq)]
pub struct DueItem {
    pub item: Item,
    /// Times this occurrence was already told.
    pub told: u32,
    pub first_told: Option<i64>,
}

/// Where the clock moves an item to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advance {
    pub day: Option<String>,
    pub due_at: Option<i64>,
    pub remind_at: Option<i64>,
    pub told: u32,
    pub first_told: Option<i64>,
    /// The time of the notice to send, when there is one.
    pub telling: Option<i64>,
    /// When it ended by itself, such as a medicine past its last day.
    pub done_at: Option<i64>,
}

impl Store {
    /// Puts a card where it was dragged to: `change` says what the item becomes, and it goes right
    /// above `before`, or to the end of its stage.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no item with one of the ids, `before` is in another stage, or
    /// `change` refuses.
    pub async fn move_item(
        &self,
        sight: Sight,
        id: ItemId,
        before: Option<ItemId>,
        author: Author,
        at: i64,
        change: impl FnOnce(Item) -> Result<Item, StoreError> + Send + 'static,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let current = seen(connection, sight.as_ref(), &id)?;
            let current = current.ok_or(StoreError::NotFound("item"))?;
            let mut after = change(current.clone())?;
            let next = match &before {
                Some(before) => {
                    let next = seen(connection, sight.as_ref(), before)?;
                    let next = next.filter(|next| next.stage == after.stage);
                    Some(next.ok_or(StoreError::NotFound("item"))?)
                }
                None => None,
            };
            after.position = board::place(connection, &after, next.as_ref())?;
            apply(connection, &id, Some(current), Some(after), &author, at)?;
            Ok(())
        };
        self.writer.write(write).await
    }

    /// The items that match, the dated ones first and by their dates.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn items(&self, sight: Sight, filter: ItemFilter) -> Result<Vec<Item>, StoreError> {
        self.read(move |connection| {
            let sight = sight.as_ref();
            let words = filter.text.as_deref().and_then(query);
            let text = filter.text.clone().filter(|_| filter.offset == 0);
            let mut found = match text {
                None => find(connection, sight, &filter, words.as_deref())?,
                Some(text) => {
                    let run = |words: &str| find(connection, sight, &filter, Some(words));
                    fuzzy::tolerant(connection, Vocabulary::Things, &text, run, |one, other| {
                        one.id == other.id
                    })?
                }
            };
            teamwork::hide_what_is_not_theirs(sight.cloned(), &mut found);
            Ok(found)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the person sees no item with this id.
    pub async fn item(&self, sight: Sight, id: ItemId) -> Result<Item, StoreError> {
        self.read(move |connection| {
            seen(connection, sight.as_ref(), &id)?.ok_or(StoreError::NotFound("item"))
        })
        .await
    }

    /// Creates, changes or removes items, all or nothing. `change` is given each one as it is,
    /// absent when new, and says what it is to be, absent to remove it. Returns them as they
    /// ended.
    ///
    /// # Errors
    ///
    /// Fails when an id is of an item the person does not see, when `change` refuses, or when the
    /// database cannot be written.
    pub async fn change_items(
        &self,
        sight: Sight,
        ids: Vec<ItemId>,
        author: Author,
        at: i64,
        mut change: impl FnMut(usize, Option<Item>) -> Result<Option<Item>, StoreError> + Send + 'static,
    ) -> Result<Vec<Option<Item>>, StoreError> {
        let write = move |connection: &Connection| {
            let mut ended = Vec::with_capacity(ids.len());
            for (index, id) in ids.iter().enumerate() {
                let before = seen(connection, sight.as_ref(), id)?;
                if before.is_none() && exists(connection, id)? {
                    return Err(StoreError::NotFound("item"));
                }
                let after = change(index, before.clone())?;
                let new = before.is_none();
                if let Some(task) = after.as_ref().and_then(|after| after.parent.as_ref())
                    && seen(connection, sight.as_ref(), task)?.is_none()
                {
                    return Err(StoreError::NotFound("item"));
                }
                let removed = before.clone().filter(|_| after.is_none());
                ended.push(apply(connection, id, before, after, &author, at)?);
                if let Some(item) = removed {
                    let by = sight.clone().or_else(|| item.owner.clone());
                    let by = by.unwrap_or_else(PersonId::owner);
                    binned::thing(connection, &item, &by)?;
                }
                // Whose it is, even while everybody sees it.
                if new && let Some(person) = &sight {
                    let sql = "UPDATE items SET author = ?2 WHERE id = ?1";
                    connection
                        .prepare_cached(sql)?
                        .execute(params![id, person])?;
                }
            }
            let sql = "DELETE FROM item_changes WHERE at < ?1";
            connection
                .prepare_cached(sql)?
                .execute([at - HISTORY_KEPT])?;
            documents::drop_forgotten(connection)?;
            Ok(ended)
        };
        self.writer.write(write).await
    }

    /// The changes of an item, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no item nor history with this id.
    pub async fn item_history(
        &self,
        sight: Sight,
        id: ItemId,
    ) -> Result<Vec<ItemChange>, StoreError> {
        self.read(move |connection| {
            let now = seen(connection, sight.as_ref(), &id)?;
            if now.is_none() && exists(connection, &id)? {
                return Err(StoreError::NotFound("item"));
            }
            let sql = format!(
                "SELECT version, before, at, author, conversation FROM item_changes
                WHERE item = ?2 AND {SEEN} ORDER BY seq DESC LIMIT ?3"
            );
            let changes = connection
                .prepare_cached(&sql)?
                .query_map(params![sight, id, HISTORY_SHOWN], |row| {
                    Ok(ItemChange {
                        version: row.get(0)?,
                        before: json(row, 1)?,
                        at: row.get(2)?,
                        by: row.get(3)?,
                        conversation_id: row.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if now.is_none() && changes.is_empty() {
                return Err(StoreError::NotFound("item"));
            }
            Ok(changes)
        })
        .await
    }

    /// Takes changes back, the latest first. `fix` adjusts each item before it is put back.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing of this item to undo, or the database cannot be written.
    pub async fn undo_items(
        &self,
        sight: Sight,
        what: Undo,
        fix: impl Fn(&mut Item) + Send + 'static,
    ) -> Result<Undone, StoreError> {
        let write = move |connection: &Connection| {
            let sight = sight.as_ref();
            let mut undone = Undone::default();
            match what {
                Undo::Item(id) => {
                    if !undo_latest(connection, sight, &id, None, &fix)? {
                        return Err(StoreError::NotFound("item"));
                    }
                    undone.restored.push(id);
                }
                Undo::Conversation(conversation) => {
                    let span = (&conversation, i64::MIN, i64::MAX);
                    undone = undo_span(connection, sight, span, &fix)?;
                }
                Undo::Span(conversation, from, to) => {
                    undone = undo_span(connection, sight, (&conversation, from, to), &fix)?;
                }
            }
            documents::drop_forgotten(connection)?;
            Ok(undone)
        };
        self.writer.write(write).await
    }

    /// When the clock next has something to do with the items: now, when a notice is still to be
    /// sent.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_item_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT CASE
                WHEN EXISTS (SELECT 1 FROM items WHERE telling IS NOT NULL) THEN 0
                ELSE (SELECT min(remind_at) FROM items WHERE remind_at IS NOT NULL) END";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// The items whose reminder time has come, the longest waiting first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn due_items(&self, at: i64) -> Result<Vec<DueItem>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {COLUMNS}, told, first_told FROM items WHERE remind_at <= ?1
                ORDER BY remind_at LIMIT ?2"
            );
            let due = connection
                .prepare_cached(&sql)?
                .query_map(params![at, DUE_AT_ONCE], |row| {
                    Ok(DueItem {
                        item: item_of(row)?,
                        told: row.get(30)?,
                        first_told: row.get(31)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(due)
        })
        .await
    }

    /// Moves an item in one change with the notice it gives, unless its reminder time is no longer
    /// `expected`: the person changed it meanwhile.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn advance_item(
        &self,
        id: ItemId,
        expected: i64,
        to: Advance,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let sql = "UPDATE items SET version = version + (day IS NOT ?3 OR ?9 IS NOT NULL),
                    day = ?3, due_at = ?4, remind_at = ?5, told = ?6, first_told = ?7,
                    telling = ifnull(?8, telling), done_at = ifnull(?9, done_at)
                WHERE id = ?1 AND remind_at = ?2";
            connection.prepare_cached(sql)?.execute(params![
                id,
                expected,
                to.day,
                to.due_at,
                to.remind_at,
                to.told,
                to.first_told,
                to.telling,
                to.done_at
            ])?;
            Ok(())
        };
        self.writer.write(write).await
    }

    /// The notices decided and not yet sent, with the time of each.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn items_to_tell(&self) -> Result<Vec<(Item, i64)>, StoreError> {
        self.read(|connection| {
            let sql = format!(
                "SELECT {COLUMNS}, telling FROM items WHERE telling IS NOT NULL ORDER BY telling"
            );
            let waiting = connection
                .prepare_cached(&sql)?
                .query_map([], |row| Ok((item_of(row)?, row.get(30)?)))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(waiting)
        })
        .await
    }

    /// Notes that the call for this time of a thing is made. `false` when it already was.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn item_rung(&self, id: ItemId, stamp: String) -> Result<bool, StoreError> {
        let write = move |connection: &Connection| {
            let sql = "UPDATE items SET rang = ?2 WHERE id = ?1 AND rang IS NOT ?2";
            let marked = connection
                .prepare_cached(sql)?
                .execute(params![id, stamp])?;
            Ok(marked > 0)
        };
        self.writer.write(write).await
    }

    /// Notes that the notice of this time was sent.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn item_told(&self, id: ItemId, telling: i64) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let sql = "UPDATE items SET telling = NULL WHERE id = ?1 AND telling = ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![id, telling])?;
            Ok(())
        };
        self.writer.write(write).await
    }
}

/// `words` is what the index is asked for the text of the filter.
fn find(
    connection: &Connection,
    sight: Option<&PersonId>,
    filter: &ItemFilter,
    words: Option<&str>,
) -> rusqlite::Result<Vec<Item>> {
    let mut sql = format!("SELECT {COLUMNS} FROM items WHERE {OPEN_TO}");
    let mut values = vec![sight.map_or(Sql::Null, |one| Sql::Text(one.to_string()))];
    let mut and = |condition: &str, value: Sql| {
        values.push(value);
        sql.push_str(" AND ");
        sql.push_str(&condition.replace('?', &format!("?{}", values.len())));
    };
    let text = |value: &String| Sql::Text(value.clone());
    if let Some(kind) = &filter.kind {
        and("kind = ?", text(kind));
    }
    if let Some(list) = &filter.list {
        and("list = ? COLLATE NOCASE", text(list));
    }
    if filter.text.is_some() {
        match words {
            Some(words) => and(
                "seq IN (SELECT rowid FROM item_words WHERE item_words MATCH ?)",
                Sql::Text(words.to_owned()),
            ),
            None => return Ok(Vec::new()),
        }
    }
    if let Some(from) = &filter.from {
        and("day >= ?", text(from));
    }
    if let Some(to) = &filter.to {
        and("day <= ?", text(to));
    }
    if let Some(done) = filter.done {
        and("(done_at IS NOT NULL) = ?", Sql::Integer(done.into()));
    }
    if let Some(stage) = filter.stage {
        and("stage = ?", Sql::Text(stage.as_str().to_owned()));
    }
    if let Some(agent) = &filter.agent_id {
        and("agent_id = ?", Sql::Text(agent.to_string()));
    }
    if let Some(since) = filter.done_since {
        and("done_at >= ?", Sql::Integer(since));
    }
    sql.push_str(if filter.parts {
        " AND parent IS NOT NULL"
    } else {
        " AND parent IS NULL"
    });
    // The cards of a stage go as they were placed, and parts in the order they were written.
    let order = match filter.stage {
        _ if filter.parts => "seq",
        Some(_) => "position, seq",
        None => "day IS NULL, day, due_at, seq DESC",
    };
    let limit = values.len() + 1;
    values.push(Sql::Integer(filter.limit.into()));
    values.push(Sql::Integer(filter.offset.into()));
    sql.push_str(&format!(
        " ORDER BY {order} LIMIT ?{limit} OFFSET ?{}",
        limit + 1
    ));
    connection
        .prepare(&sql)?
        .query_map(params_from_iter(values), item_of)?
        .collect()
}

/// The appointments, tasks, reminders and bills not done with a day from `first` to `last`,
/// the nearest first.
pub(crate) fn open_between(
    connection: &Connection,
    sight: Option<&PersonId>,
    first: &str,
    last: &str,
    most: u32,
) -> rusqlite::Result<Vec<Item>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM items
            WHERE day BETWEEN ?2 AND ?3 AND done_at IS NULL
                AND kind IN ('appointment', 'task', 'reminder', 'bill') AND {SEEN}
            ORDER BY day, due_at LIMIT ?4"
    );
    let sight = sight.map(PersonId::to_string);
    connection
        .prepare_cached(&sql)?
        .query_map(params![sight, first, last, most], item_of)?
        .collect()
}

pub(crate) fn seen(
    connection: &Connection,
    sight: Option<&PersonId>,
    id: &ItemId,
) -> Result<Option<Item>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM items WHERE id = ?2 AND {SEEN}");
    Ok(connection
        .prepare_cached(&sql)?
        .query_row(params![sight, id], item_of)
        .optional()?)
}

/// An item whoever it belongs to, for the server alone.
pub(crate) fn any(connection: &Connection, id: &ItemId) -> rusqlite::Result<Item> {
    let sql = format!("SELECT {COLUMNS} FROM items WHERE id = ?1");
    connection.prepare_cached(&sql)?.query_row([id], item_of)
}

fn exists(connection: &Connection, id: &ItemId) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM items WHERE id = ?1)";
    connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))
}

pub(crate) fn apply(
    connection: &Connection,
    id: &ItemId,
    before: Option<Item>,
    after: Option<Item>,
    author: &Author,
    at: i64,
) -> Result<Option<Item>, StoreError> {
    let closing = before
        .as_ref()
        .is_some_and(|before| before.done_at.is_none());
    if closing
        && after
            .as_ref()
            .is_some_and(|after| after.done_at.is_some() || after.stage == Some(Stage::Done))
    {
        teamwork::may_close(connection, id, &author.by)?;
    }
    let after = match after {
        Some(mut after) => {
            parts::check(connection, id, before.as_ref(), &mut after)?;
            board::follow(connection, id, before.as_ref(), &mut after, at)?;
            Some(after)
        }
        None => {
            parts::let_go(connection, id, author, at)?;
            None
        }
    };
    let after = after.map(|mut after| {
        after.id = id.clone();
        after.version = before.as_ref().map_or(1, |before| before.version + 1);
        after.created_at = before.as_ref().map_or(at, |before| before.created_at);
        after.changed_at = at;
        after
    });
    let version = match (&before, &after) {
        (None, None) => return Err(StoreError::NotFound("item")),
        (Some(before), Some(after)) => {
            // Saving what did not change is no change.
            let unchanged = Item {
                version: before.version,
                changed_at: before.changed_at,
                ..after.clone()
            };
            if unchanged == *before {
                return Ok(Some(before.clone()));
            }
            write_item(connection, after)?;
            let moved = (before.remind_at, before.due_at, &before.day)
                != (after.remind_at, after.due_at, &after.day);
            if moved {
                reset_clock(connection, id)?;
            }
            after.version
        }
        (None, Some(after)) => {
            write_item(connection, after)?;
            after.version
        }
        (Some(before), None) => {
            delete_item(connection, id)?;
            before.version + 1
        }
    };
    if let Some(after) = &after {
        let made = before.is_none();
        let done = before
            .as_ref()
            .is_some_and(|before| before.done_at.is_none())
            && after.done_at.is_some();
        if made || done {
            let event = if made { ITEM_MADE } else { ITEM_DONE };
            note_item(
                connection,
                event,
                after,
                author.conversation_id.as_ref(),
                at,
            )?;
        }
    }
    if let Some(after) = &after {
        parts::spread(connection, after)?;
        automations::note_spent(connection, after, at)?;
    }
    let part_of = before
        .as_ref()
        .or(after.as_ref())
        .and_then(|item| item.parent.clone());
    // A task with parts shows how many are done, whatever changed one of them.
    let tallied = part_of.as_ref().unwrap_or(id);
    let owner = before.as_ref().or(after.as_ref());
    let sql = "INSERT INTO item_changes
        (item, version, owner, before, at, author, conversation)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
    connection.prepare_cached(sql)?.execute(params![
        id,
        version,
        owner.and_then(|item| item.owner.as_ref()),
        before.as_ref().map(written),
        at,
        author.by,
        author.conversation_id
    ])?;
    parts::tally(connection, tallied, part_of.is_some(), at)?;
    Ok(match after {
        Some(_) if tallied == id => Some(any(connection, id)?),
        after => after,
    })
}

/// Tells the automations of what happened to a thing.
pub(crate) fn note_item(
    connection: &Connection,
    event: &str,
    item: &Item,
    conversation: Option<&ConversationId>,
    at: i64,
) -> Result<(), StoreError> {
    let happening = Happening {
        event,
        owner: item.owner.as_ref().map(PersonId::as_str),
        conversation,
        key: None,
    };
    automations::note(connection, &happening, at, |_| Ok(Some(item_data(item))))
}

/// A conversation and the moments between which it made changes.
type Span<'a> = (&'a ConversationId, i64, i64);

/// Puts back everything the span changed, as far as nothing else changed it since.
fn undo_span(
    connection: &Connection,
    sight: Option<&PersonId>,
    span: Span<'_>,
    fix: &impl Fn(&mut Item),
) -> Result<Undone, StoreError> {
    let sql = format!(
        "SELECT item FROM item_changes WHERE conversation = ?2 AND at BETWEEN ?3 AND ?4 AND {SEEN}
        GROUP BY item ORDER BY max(seq) DESC"
    );
    let items = connection
        .prepare_cached(&sql)?
        .query_map(params![sight, span.0, span.1, span.2], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<ItemId>>>()?;
    let mut undone = Undone::default();
    for id in items {
        let mut any = false;
        while undo_latest(connection, sight, &id, Some(span), fix)? {
            any = true;
        }
        if any {
            undone.restored.push(id);
        } else {
            undone.left += 1;
        }
    }
    Ok(undone)
}

/// Undoes the latest change of an item, only when it is within `of` if that is given.
fn undo_latest(
    connection: &Connection,
    sight: Option<&PersonId>,
    id: &ItemId,
    of: Option<Span<'_>>,
    fix: &impl Fn(&mut Item),
) -> Result<bool, StoreError> {
    let current = seen(connection, sight, id)?;
    if current.is_none() && exists(connection, id)? {
        return Ok(false);
    }
    let sql = format!(
        "SELECT seq, before, conversation, {SEEN}, at FROM item_changes
        WHERE item = ?2 ORDER BY seq DESC LIMIT 1"
    );
    let latest = connection
        .prepare_cached(&sql)?
        .query_row(params![sight, id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                json::<Item>(row, 1)?,
                row.get::<_, Option<ConversationId>>(2)?,
                row.get::<_, Option<bool>>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .optional()?;
    let Some((seq, before, conversation, Some(true), at)) = latest else {
        return Ok(false);
    };
    if of.is_some_and(|(of, from, to)| conversation.as_ref() != Some(of) || at < from || at > to) {
        return Ok(false);
    }
    let part_of = current
        .as_ref()
        .and_then(|item| item.parent.clone())
        .or_else(|| before.as_ref().and_then(|item| item.parent.clone()));
    match before {
        None => delete_item(connection, id)?,
        Some(mut before) => {
            // It is back, however it was asked: the bin no longer has it.
            if current.is_none() {
                binned::drop_entry(connection, BinKind::Thing, id.as_str())?;
            }
            // Never an older number again: whoever holds the current one must notice.
            before.version = current.map_or(before.version, |current| current.version) + 1;
            fix(&mut before);
            write_item(connection, &before)?;
            documents::take_back(connection, id)?;
            reset_clock(connection, id)?;
        }
    }
    let sql = "DELETE FROM item_changes WHERE seq = ?1";
    connection.prepare_cached(sql)?.execute([seq])?;
    let task = part_of.as_ref().unwrap_or(id);
    parts::tally(connection, task, part_of.is_some(), at)?;
    Ok(true)
}

/// Undoes the removal of a thing, and of the parts that went with it.
pub(crate) fn bring_back(
    connection: &Connection,
    person: &PersonId,
    id: &ItemId,
    fix: &impl Fn(&mut Item),
) -> Result<(), StoreError> {
    let sql = "SELECT at FROM item_changes WHERE item = ?1 ORDER BY seq DESC LIMIT 1";
    let at: Option<i64> = connection
        .query_row(sql, [id], |row| row.get(0))
        .optional()?;
    if !undo_latest(connection, Some(person), id, None, fix)? {
        return Err(StoreError::NotFound("item"));
    }
    let sql = "SELECT item FROM item_changes c
        WHERE at = ?1 AND before ->> 'parent' = ?2
            AND NOT EXISTS (SELECT 1 FROM items WHERE id = c.item)";
    let parts = connection
        .prepare(sql)?
        .query_map(params![at, id], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<ItemId>>>()?;
    for part in parts {
        undo_latest(connection, Some(person), &part, None, fix)?;
    }
    documents::drop_forgotten(connection)?;
    Ok(())
}

/// Deletes the history of a thing that is gone and of the parts that went with it, and with it
/// any way back to them.
pub(crate) fn forget(connection: &Connection, id: &ItemId) -> Result<(), StoreError> {
    let sql = "DELETE FROM item_changes
        WHERE (item = ?1 OR before ->> 'parent' = ?1)
            AND NOT EXISTS (SELECT 1 FROM items WHERE id = item_changes.item)";
    connection.execute(sql, [id])?;
    documents::drop_forgotten(connection)?;
    Ok(())
}

fn write_item(connection: &Connection, item: &Item) -> rusqlite::Result<()> {
    let sql = format!(
        "INSERT INTO items ({COLUMNS})
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
            ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30)
        ON CONFLICT (id) DO UPDATE SET kind = ?2, owner = ?3, list = ?4, title = ?5, text = ?6,
            data = ?7, day = ?8, due_at = ?9, zone = ?10, repeat = ?11, remind_at = ?12,
            insist = ?13, done_at = ?14, version = ?15, made_by = ?16, conversation_id = ?17,
            created_at = ?18, changed_at = ?19, stage = ?20, agent_id = ?21, position = ?22,
            steps_done = ?23, steps_total = ?24, reason = ?25, ring = ?26, priority = ?27,
            parent = ?28, waits_for = ?29, proposed = ?30"
    );
    connection.prepare_cached(&sql)?.execute(params![
        item.id,
        item.kind,
        item.owner,
        item.list,
        item.title,
        item.text,
        written(&item.data),
        item.day,
        item.due_at,
        item.zone,
        item.repeat.as_ref().map(written),
        item.remind_at,
        item.insist,
        item.done_at,
        item.version,
        item.made_by,
        item.conversation_id,
        item.created_at,
        item.changed_at,
        item.stage,
        item.agent_id,
        item.position,
        item.progress.map(|progress| progress.done),
        item.progress.map(|progress| progress.total),
        item.reason,
        item.ring,
        item.priority,
        item.parent,
        item.waits_for,
        item.proposed
    ])?;
    Ok(())
}

pub(crate) fn delete_item(connection: &Connection, id: &ItemId) -> rusqlite::Result<()> {
    documents::set_aside(connection, id)?;
    let sql = "DELETE FROM items WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    Ok(())
}

/// A new time to be reminded starts the telling over.
fn reset_clock(connection: &Connection, id: &ItemId) -> rusqlite::Result<()> {
    let sql = "UPDATE items SET told = 0, first_told = NULL, telling = NULL, rang = NULL
        WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    Ok(())
}

pub(crate) fn item_of(row: &Row<'_>) -> rusqlite::Result<Item> {
    Ok(Item {
        id: row.get(0)?,
        kind: row.get(1)?,
        owner: row.get(2)?,
        list: row.get(3)?,
        title: row.get(4)?,
        text: row.get(5)?,
        data: json(row, 6)?.unwrap_or_default(),
        day: row.get(7)?,
        due_at: row.get(8)?,
        zone: row.get(9)?,
        repeat: json(row, 10)?,
        remind_at: row.get(11)?,
        insist: row.get(12)?,
        done_at: row.get(13)?,
        version: row.get(14)?,
        made_by: row.get(15)?,
        conversation_id: row.get(16)?,
        created_at: row.get(17)?,
        changed_at: row.get(18)?,
        stage: row.get(19)?,
        agent_id: row.get(20)?,
        position: row.get(21)?,
        progress: row
            .get::<_, Option<u32>>(22)?
            .zip(row.get(23)?)
            .map(|(done, total)| Progress { done, total }),
        reason: row.get(24)?,
        ring: row.get(25)?,
        priority: row.get(26)?,
        parent: row.get(27)?,
        waits_for: row.get(28)?,
        proposed: row.get(29)?,
    })
}

pub(crate) fn written(value: &impl Serialize) -> String {
    // Only maps with keys that are not text fail, and there are none here.
    serde_json::to_string(value).unwrap_or_default()
}

pub(crate) fn json<T: serde::de::DeserializeOwned>(
    row: &Row<'_>,
    column: usize,
) -> rusqlite::Result<Option<T>> {
    let text: Option<String> = row.get(column)?;
    text.map(|text| {
        serde_json::from_str(&text).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                column,
                rusqlite::types::Type::Text,
                error.into(),
            )
        })
    })
    .transpose()
}

/// The only row of a statement that reads two columns, where there is one.
pub(crate) fn pair<A: rusqlite::types::FromSql, B: rusqlite::types::FromSql>(
    connection: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> rusqlite::Result<Option<(A, B)>> {
    let mut statement = connection.prepare_cached(sql)?;
    let row = statement.query_row(params, |row| Ok((row.get(0)?, row.get(1)?)));
    row.optional()
}
