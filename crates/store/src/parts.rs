//! A task done in parts, and who takes a task that nobody was given.
//!
//! Parts are things like the others, one level only. The task shows how many are done, and, while
//! its parts are being done, stands where they put it.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, Author, ConversationId, Item, ItemId, NextCard, PersonId, ProjectId, Sight, Stage,
    Store, StoreError, access::used, board, care, items,
};

/// Parts a task may have.
pub(crate) const MOST_PARTS: u32 = 20;

/// Why a part that could not begin was left undone.
const UNTAKEN: &str = "nobody";

/// The condition of a part `c` that may begin now.
const READY: &str = "c.stage = 'todo' AND NOT c.working AND NOT c.proposed AND c.reason IS NULL
    AND (c.waits_for IS NULL
        OR EXISTS (SELECT 1 FROM items w WHERE w.id = c.waits_for AND w.stage = 'done'))";

/// Holds a part to the rules of parts, and gives it what its task says.
pub(crate) fn check(
    connection: &Connection,
    id: &ItemId,
    before: Option<&Item>,
    item: &mut Item,
) -> Result<(), StoreError> {
    let refused = |why: &str| Err(StoreError::Refused(why.to_owned()));
    if before.is_some_and(|before| before.parent != item.parent) {
        return refused("a part stays where it was made");
    }
    let Some(parent) = &item.parent else {
        item.waits_for = None;
        item.proposed = false;
        return Ok(());
    };
    let task = items::any(connection, parent)?;
    if task.stage.is_none() || task.parent.is_some() || task.repeat.is_some() || item.kind != "task"
    {
        return refused("only a task that does not repeat is done in parts, one level of them");
    }
    let sql = "SELECT count(*) FROM items WHERE parent = ?1 AND id <> ?2";
    let others: u32 = connection
        .prepare_cached(sql)?
        .query_row(params![parent, id], |row| row.get(0))?;
    if others >= MOST_PARTS {
        return refused("a task has at most 20 parts");
    }
    item.owner = task.owner;
    item.priority = task.priority;
    // What it waits for is a part of the same task, which waits for nothing that waits for this.
    let mut next = item.waits_for.clone();
    for _ in 0..=MOST_PARTS {
        let Some(waited) = next else {
            return Ok(());
        };
        let sql = "SELECT waits_for FROM items WHERE id = ?1 AND parent = ?2 AND id <> ?3";
        let found: Option<Option<ItemId>> = connection
            .prepare_cached(sql)?
            .query_row(params![waited, parent, id], |row| row.get(0))
            .optional()?;
        let Some(found) = found else {
            return refused("a part waits for another part of the same task");
        };
        next = found;
    }
    refused("parts cannot wait for one another in a circle")
}

/// Gives the parts of a task what it says of all of them.
pub(crate) fn spread(connection: &Connection, task: &Item) -> rusqlite::Result<()> {
    if task.parent.is_some() || task.stage.is_none() {
        return Ok(());
    }
    let sql = "UPDATE items SET priority = ?2, owner = ?3, version = version + 1
        WHERE parent = ?1 AND (priority <> ?2 OR owner IS NOT ?3)";
    connection
        .prepare_cached(sql)?
        .execute(params![task.id, task.priority, task.owner])?;
    Ok(())
}

/// Takes along what goes with a thing that is removed: its parts, and the waiting for it.
pub(crate) fn let_go(
    connection: &Connection,
    id: &ItemId,
    author: &Author,
    at: i64,
) -> Result<(), StoreError> {
    for part in of(connection, id)? {
        let before = items::any(connection, &part)?;
        items::apply(connection, &part, Some(before), None, author, at)?;
    }
    let sql = "UPDATE items SET waits_for = NULL WHERE waits_for = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    Ok(())
}

fn of(connection: &Connection, task: &ItemId) -> rusqlite::Result<Vec<ItemId>> {
    let sql = "SELECT id FROM items WHERE parent = ?1 ORDER BY seq";
    connection
        .prepare_cached(sql)?
        .query_map([task], |row| row.get(0))?
        .collect()
}

/// Looks at a task again after one of its parts may have changed: how many are done, and where it
/// stands. `of_part` says that a part did change, so that a task that lost its last one is cleared.
pub(crate) fn tally(
    connection: &Connection,
    id: &ItemId,
    of_part: bool,
    at: i64,
) -> Result<(), StoreError> {
    let sql = "SELECT stage, run_by IS NOT NULL, steps_done, steps_total FROM items
        WHERE id = ?1 AND parent IS NULL AND stage IS NOT NULL";
    let task = connection
        .prepare_cached(sql)?
        .query_row([id], |row| {
            Ok((
                row.get::<_, Stage>(0)?,
                row.get::<_, bool>(1)?,
                (row.get::<_, Option<u32>>(2)?, row.get::<_, Option<u32>>(3)?),
            ))
        })
        .optional()?;
    let Some((stage, running, shown)) = task else {
        return Ok(());
    };
    let sql = format!(
        "SELECT count(*), ifnull(sum(c.stage = 'done'), 0),
            ifnull(sum(c.working AND c.stage = 'waiting'), 0), ifnull(sum(c.working), 0),
            ifnull(sum({READY}), 0), max(c.reason)
        FROM items c WHERE c.parent = ?1 AND NOT c.proposed"
    );
    let (total, done, waiting, working, ready, reason) =
        connection.prepare_cached(&sql)?.query_row([id], |row| {
            Ok((
                row.get::<_, u32>(0)?,
                row.get::<_, u32>(1)?,
                row.get::<_, u32>(2)?,
                row.get::<_, u32>(3)?,
                row.get::<_, u32>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;
    if total == 0 && !of_part && !running {
        return Ok(());
    }
    let progress = (total > 0).then_some((done, total));
    if progress != shown.0.zip(shown.1) {
        let sql = "UPDATE items SET steps_done = ?2, steps_total = ?3, version = version + 1,
            changed_at = ?4 WHERE id = ?1";
        let (done, total) = (progress.map(|one| one.0), progress.map(|one| one.1));
        connection
            .prepare_cached(sql)?
            .execute(params![id, done, total, at])?;
    }
    // What the person says of the task stands until one of its parts changes.
    if !of_part && !running {
        return Ok(());
    }
    let (next, why) = if total > 0 && done == total {
        (Stage::Done, None)
    } else if !running {
        match stage {
            Stage::Done => (Stage::Todo, None),
            _ => return Ok(()),
        }
    } else if total == 0 {
        (Stage::Todo, None)
    } else if waiting > 0 {
        (Stage::Waiting, None)
    } else if working > 0 || ready > 0 {
        (Stage::Doing, None)
    } else {
        (
            Stage::Todo,
            Some(reason.as_deref().unwrap_or(board::STOPPED)),
        )
    };
    if next == stage {
        return Ok(());
    }
    board::shift(connection, id, next, why, at)?;
    if matches!(next, Stage::Done | Stage::Todo) {
        let sql = "UPDATE items SET run_by = NULL WHERE id = ?1";
        connection.prepare_cached(sql)?.execute([id])?;
        care::line_moved(connection, id, next == Stage::Done)?;
    }
    Ok(())
}

/// [`tally`] for every task whose parts are being done.
pub(crate) fn settle(connection: &Connection, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT id FROM items WHERE run_by IS NOT NULL";
    let running = connection
        .prepare_cached(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<ItemId>>>()?;
    for id in running {
        tally(connection, &id, false, at)?;
    }
    Ok(())
}

/// Sets the parts of a task going, for `person` in `project`. What came back undone is tried
/// again.
pub(crate) fn begin(
    connection: &Connection,
    id: &ItemId,
    person: &PersonId,
    project: &ProjectId,
    at: i64,
) -> Result<(), StoreError> {
    let sql = "UPDATE items SET reason = NULL WHERE parent = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    board::shift(connection, id, Stage::Doing, None, at)?;
    let sql = "UPDATE items SET run_by = ?2, run_in = ?3 WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![id, person, project])?;
    tally(connection, id, false, at)
}

/// Stops the parts of a task that the person took out of doing.
pub(crate) fn halt(connection: &Connection, id: &ItemId, at: i64) -> Result<(), StoreError> {
    let sql = "UPDATE items SET run_by = NULL WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    let sql = "SELECT id FROM items WHERE parent = ?1 AND working";
    let working = connection
        .prepare_cached(sql)?
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<ItemId>>>()?;
    for part in working {
        board::shift(connection, &part, Stage::Todo, Some(board::STOPPED), at)?;
    }
    Ok(())
}

fn ready(connection: &Connection) -> rusqlite::Result<Vec<NextCard>> {
    let sql = format!(
        "SELECT p.run_by, p.run_in, c.id FROM items p JOIN items c ON c.parent = p.id
        WHERE p.run_by IS NOT NULL AND {READY} ORDER BY c.priority DESC, c.seq"
    );
    connection
        .prepare_cached(&sql)?
        .query_map([], |row| {
            Ok(NextCard {
                person: row.get(0)?,
                project: row.get(1)?,
                item: row.get(2)?,
            })
        })?
        .collect()
}

/// The bots at work on a task or on a part of it, each with its conversation.
pub(crate) fn at_work(
    connection: &Connection,
    id: &ItemId,
) -> rusqlite::Result<Vec<(ConversationId, AgentId)>> {
    let sql = "SELECT conversation_id, agent_id FROM items
        WHERE (id = ?1 OR parent = ?1) AND working
            AND conversation_id IS NOT NULL AND agent_id IS NOT NULL";
    connection
        .prepare_cached(sql)?
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// Who takes a task nobody was given: of the bots `person` uses, the one with the least in line,
/// the oldest among equals. Decided here, never by a model.
pub(crate) fn pick(
    connection: &Connection,
    person: &PersonId,
    at: i64,
) -> Result<Option<AgentId>, StoreError> {
    let used = used("a", "?1");
    let sql = format!(
        "SELECT a.id FROM agents a
        WHERE a.removed_at IS NULL AND a.retired_at IS NULL AND ifnull(a.paused_until, 0) <= ?2
            AND {used} AND NOT EXISTS (SELECT 1 FROM hidden_bots h
                WHERE h.person = ?1 AND h.agent_id = a.id)
        ORDER BY (SELECT count(*) FROM items i
                WHERE i.agent_id = a.id AND i.stage <> 'done' AND NOT i.proposed)
            + (SELECT count(*) FROM turns t
                WHERE t.agent_id = a.id AND t.state IN ('queued', 'running')
                    AND NOT EXISTS (SELECT 1 FROM items c
                        WHERE c.conversation_id = t.conversation_id AND c.working)),
            a.created_at, a.rowid
        LIMIT 1"
    );
    Ok(connection
        .prepare_cached(&sql)?
        .query_row(params![person, at], |row| row.get(0))
        .optional()?)
}

impl Store {
    /// The bots at work on a task or its parts, when the person sees the task.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn at_work(
        &self,
        sight: Sight,
        id: ItemId,
    ) -> Result<Vec<(ConversationId, AgentId)>, StoreError> {
        self.read(move |connection| {
            if items::seen(connection, sight.as_ref(), &id)?.is_none() {
                return Ok(Vec::new());
            }
            Ok(at_work(connection, &id)?)
        })
        .await
    }

    /// The parts that may begin, the urgent first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn ready_parts(&self) -> Result<Vec<NextCard>, StoreError> {
        self.read(|connection| Ok(ready(connection)?)).await
    }

    /// Leaves a part that could not begin, so that its task does not wait for it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn leave_part(&self, id: ItemId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE items SET reason = ?2, version = version + 1, changed_at = ?3
                WHERE id = ?1 AND parent IS NOT NULL AND stage = 'todo'";
            connection
                .prepare_cached(sql)?
                .execute(params![id, UNTAKEN, at])?;
            settle(connection, at)
        };
        self.writer.write(change).await
    }
}

/// Whether a task is done in parts.
pub(crate) fn has_parts(connection: &Connection, id: &ItemId) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM items WHERE parent = ?1 AND NOT proposed)";
    connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))
}
