//! The tasks as cards of a board. A card given to an agent follows the turn of its conversation,
//! decided in the same change that moves the turn or the request, so that it holds across restarts.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConversationId, ITEM_DONE, Item, ItemId, May, NewMessage, PersonId, ProjectId, Sight,
    Stage, Store, StoreError, TurnState,
    access::may_bot,
    care,
    conversations::{insert, receive},
    flows, items, meetings, parts, teamwork,
};

/// The condition of a task `i` that its bot did itself, not one only marked done by hand.
pub(crate) const DELIVERED: &str = "EXISTS (SELECT 1 FROM turns d
    WHERE d.conversation_id = i.conversation_id AND d.agent_id = i.agent_id AND d.state = 'done')";
/// Why a task with nobody to take it was refused.
const NOBODY: &str = "nobody is free to take it";

/// The digits of the keys that sort the cards, in their order.
const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
/// Why a card came back when nothing failed.
pub(crate) const STOPPED: &str = "stopped";

/// A card about to be given to its agent.
#[derive(Debug, Clone)]
pub struct Start {
    pub id: ItemId,
    pub project_id: ProjectId,
    /// The one to make for the work.
    pub conversation_id: ConversationId,
    pub title: String,
    /// What is asked of the agent.
    pub message: NewMessage,
}

impl Store {
    /// Another number whenever a card changed stage.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn board_rev(&self) -> Result<u32, StoreError> {
        self.read(|connection| {
            let sql = "SELECT rev FROM board";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// Gives a task to its agent: a conversation where the task is the request, and the card
    /// follows it from now on. `asker` is the person who gave it, who has to see it, and who is
    /// free takes a task nobody was given. Returns the agent, or none for a task done in parts,
    /// whose parts are set going instead.
    ///
    /// # Errors
    ///
    /// Fails when there is no such task, it has no agent, or it is already being done.
    pub async fn start_item(
        &self,
        sight: Sight,
        start: Start,
    ) -> Result<Option<AgentId>, StoreError> {
        let write = move |connection: &Connection| {
            let refused = |why: &str| StoreError::Refused(why.to_owned());
            let sql = "SELECT agent_id, stage IS NOT NULL AND repeat IS NULL, working
                FROM items WHERE id = ?2 AND (owner IS NULL OR owner = ?1)";
            let card = connection
                .query_row(sql, params![sight, start.id], |row| {
                    Ok((
                        row.get::<_, Option<AgentId>>(0)?,
                        row.get::<_, bool>(1)?,
                        row.get::<_, bool>(2)?,
                    ))
                })
                .optional()?;
            let (agent, given, working) = card.ok_or(StoreError::NotFound("item"))?;
            if !given {
                return Err(refused(
                    "only a task that does not repeat is given to an agent",
                ));
            }
            if working {
                return Err(refused("the task is already being done"));
            }
            let at = start.message.at;
            let person = sight.clone().unwrap_or_else(PersonId::owner);
            redone(connection, &start.id, at)?;
            let sql = "UPDATE split_rows SET asks = NULL WHERE item = ?1";
            connection.execute(sql, [&start.id])?;
            if parts::has_parts(connection, &start.id)? {
                parts::begin(connection, &start.id, &person, &start.project_id, at)?;
                return Ok(None);
            }
            let listed = teamwork::bots_with(connection, &person, &start.id)?;
            let agent = match agent.or_else(|| listed.first().cloned()) {
                Some(agent) => {
                    if sight.is_some() && may_bot(connection, &person, &agent)? == May::Nothing {
                        return Err(StoreError::NotFound("agent"));
                    }
                    agent
                }
                None => {
                    let agent =
                        parts::pick(connection, &person, at)?.ok_or_else(|| refused(NOBODY))?;
                    let sql = "UPDATE items SET agent_id = ?2 WHERE id = ?1";
                    connection.execute(sql, params![start.id, agent])?;
                    agent
                }
            };
            insert(
                connection,
                &start.conversation_id,
                &start.project_id,
                &start.title,
                at,
                sight.as_ref(),
            )?;
            let asker = sight.as_ref().map_or("", |person| person.as_str());
            let mut answering = vec![agent.clone()];
            answering.extend(listed.into_iter().filter(|one| *one != agent));
            receive(
                connection,
                &start.conversation_id,
                &start.message,
                &answering,
                asker,
            )?;
            let position = after(&last(connection, Stage::Doing)?);
            let sql = "UPDATE items SET conversation_id = ?2, stage = 'doing', working = 1,
                    reason = NULL, done_at = NULL, position = ?3, version = version + 1,
                    changed_at = ?4
                WHERE id = ?1";
            connection.execute(sql, params![start.id, start.conversation_id, position, at])?;
            parts::settle(connection, at)?;
            Ok(Some(agent))
        };
        self.writer.write(write).await
    }
}

/// Keeps what goes together on a card as one change is written: `done` and the time it was done,
/// no reminder of what is done, a place in the stage it enters, and nothing left of the agent's
/// work once a hand moves it.
pub(crate) fn follow(
    connection: &Connection,
    id: &ItemId,
    before: Option<&Item>,
    item: &mut Item,
    at: i64,
) -> Result<(), StoreError> {
    let Some(stage) = item.stage else {
        return Ok(());
    };
    let was = before.and_then(|before| before.stage);
    if was != Some(stage) {
        item.done_at = (stage == Stage::Done).then(|| item.done_at.unwrap_or(at));
    } else if before.is_some_and(|before| before.done_at.is_some() != item.done_at.is_some()) {
        item.stage = Some(match item.done_at {
            Some(_) => Stage::Done,
            None => Stage::Todo,
        });
    }
    if item.done_at.is_some() {
        item.remind_at = None;
    }
    if was == item.stage {
        return Ok(());
    }
    item.reason = None;
    if was == Some(Stage::Done) {
        redone(connection, id, at)?;
    }
    // A part taken back by hand waits to be asked for again.
    if item.parent.is_some() && before.is_some() && item.stage == Some(Stage::Todo) {
        item.reason = Some(STOPPED.to_owned());
    }
    let sql = "UPDATE items SET working = 0 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    parts::halt(connection, id, at)?;
    // Unless whoever moved it said where.
    if before.is_none_or(|before| before.position == item.position) {
        item.position = place(connection, item, None)?;
    }
    Ok(())
}

/// The key of a card right above `next`, or at the end of its stage.
pub(crate) fn place(
    connection: &Connection,
    item: &Item,
    next: Option<&Item>,
) -> Result<Option<String>, StoreError> {
    let Some(stage) = item.stage else {
        return Ok(None);
    };
    let Some(next) = next.and_then(|next| next.position.as_deref()) else {
        return Ok(Some(after(&last(connection, stage)?)));
    };
    let sql = "SELECT ifnull(max(position), '') FROM items
        WHERE stage = ?1 AND position < ?2 AND id <> ?3";
    let previous: String = connection
        .prepare_cached(sql)?
        .query_row(params![stage, next, item.id], |row| row.get(0))?;
    Ok(Some(between(&previous, next)))
}

/// Takes a card out of an agent's hands when it goes, or when its conversation does.
pub(crate) fn release(connection: &Connection, agent: &AgentId, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT id FROM items WHERE working AND agent_id = ?1 AND run_by IS NULL";
    let working = connection
        .prepare_cached(sql)?
        .query_map([agent], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<ItemId>>>()?;
    for id in working {
        shift(connection, &id, Stage::Todo, Some(STOPPED), at)?;
    }
    // What it delivered stays its own, so that how it did is still told.
    let sql = "UPDATE items SET agent_id = NULL WHERE agent_id = ?1 AND stage IS NOT 'done'";
    connection.prepare_cached(sql)?.execute([agent])?;
    Ok(())
}

/// Looks at everything that follows a turn, flows and cards. Called in the same transaction as
/// whatever moved a turn or a request, and harmless to call again.
pub(crate) fn settle(connection: &Connection, at: i64) -> Result<(), StoreError> {
    flows::settle(connection, at)?;
    meetings::settle(connection, at)?;
    let sql = "SELECT i.id, i.stage, t.state, t.failure,
            EXISTS (SELECT 1 FROM approvals a
                WHERE a.conversation_id = i.conversation_id AND a.answer IS NULL),
            EXISTS (SELECT 1 FROM turns WHERE conversation_id = i.conversation_id
                AND state IN ('queued', 'running', 'paused')),
            EXISTS (SELECT 1 FROM split_rows r WHERE r.item = i.id AND r.asks IS NOT NULL)
        FROM items i LEFT JOIN turns t ON t.id = (SELECT max(id) FROM turns
            WHERE conversation_id = i.conversation_id AND agent_id = i.agent_id AND asked = 0)
        WHERE i.working AND i.run_by IS NULL";
    let cards = connection
        .prepare_cached(sql)?
        .query_map([], |row| {
            Ok((
                row.get::<_, ItemId>(0)?,
                row.get::<_, Stage>(1)?,
                row.get::<_, Option<TurnState>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, bool>(4)?,
                row.get::<_, bool>(5)?,
                row.get::<_, bool>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, stage, turn, failure, asks, busy, missing) in cards {
        let (next, reason) = match turn {
            _ if asks => (Stage::Waiting, None),
            Some(TurnState::Queued | TurnState::Running | TurnState::Paused) => {
                (Stage::Doing, None)
            }
            Some(TurnState::Waiting | TurnState::Limit) => (Stage::Waiting, None),
            // Its answer asked for what only the person can say.
            Some(TurnState::Done) if missing && !busy => (Stage::Waiting, None),
            // A teammate it asked still works on its part.
            Some(TurnState::Done) if busy => (Stage::Doing, None),
            Some(TurnState::Done) => (Stage::Done, None),
            Some(TurnState::Failed) => (Stage::Todo, Some(failure.as_deref().unwrap_or(STOPPED))),
            Some(TurnState::Stopped) | None => (Stage::Todo, Some(STOPPED)),
        };
        // With others on it, a bot that ended well hands its part in.
        if next == Stage::Done && teamwork::bots_hand_in(connection, &id, at)? {
            continue;
        }
        if next != stage {
            shift(connection, &id, next, reason, at)?;
            if matches!(next, Stage::Done | Stage::Todo) {
                care::line_moved(connection, &id, next == Stage::Done)?;
            }
        }
    }
    parts::settle(connection, at)
}

/// Notes that a task a bot delivered was taken back to be done again, before it is written.
fn redone(connection: &Connection, id: &ItemId, at: i64) -> rusqlite::Result<()> {
    let sql = format!(
        "INSERT INTO redone (item, agent_id, owner, at)
        SELECT i.id, i.agent_id, i.owner, ?2 FROM items i
        WHERE i.id = ?1 AND i.stage = 'done' AND {DELIVERED}"
    );
    connection.prepare_cached(&sql)?.execute(params![id, at])?;
    Ok(())
}

/// Moves a card as its agent's work goes. Out of doing and waiting, it stops following.
pub(crate) fn shift(
    connection: &Connection,
    id: &ItemId,
    stage: Stage,
    reason: Option<&str>,
    at: i64,
) -> Result<(), StoreError> {
    let position = after(&last(connection, stage)?);
    let sql = "UPDATE items SET stage = ?2, reason = ?3, position = ?4,
            done_at = iif(?2 = 'done', ?5, NULL),
            remind_at = iif(?2 = 'done', NULL, remind_at),
            working = ?2 IN ('doing', 'waiting'), version = version + 1, changed_at = ?5
        WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![id, stage, reason, position, at])?;
    if stage == Stage::Done {
        let item = items::any(connection, id)?;
        let conversation = item.conversation_id.clone();
        items::note_item(connection, ITEM_DONE, &item, conversation.as_ref(), at)?;
    }
    Ok(())
}

/// The greatest key of a stage, empty when it has none.
fn last(connection: &Connection, stage: Stage) -> rusqlite::Result<String> {
    let sql = "SELECT ifnull(max(position), '') FROM items WHERE stage = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([stage], |row| row.get(0))
}

fn digit(byte: u8) -> usize {
    DIGITS.iter().position(|one| *one == byte).unwrap_or(0)
}

/// A key after another, growing by a character only every 35 times. No key ends in the first
/// digit, so that there is always room before it.
fn after(key: &str) -> String {
    let mut next = key.to_owned();
    match next.pop().map(|end| (end, digit(end as u8))) {
        None => next.push('i'),
        Some((_, value)) if value + 1 < DIGITS.len() => next.push(char::from(DIGITS[value + 1])),
        Some((end, _)) => {
            next.push(end);
            next.push('1');
        }
    }
    next
}

/// A key between two, `low` empty for the start and below `high`.
fn between(low: &str, high: &str) -> String {
    let mut low = low.bytes();
    // Absent once the key is already below `high`.
    let mut high = Some(high.bytes());
    let mut key = String::new();
    loop {
        let floor = low.next().map_or(0, digit);
        let ceiling = high
            .as_mut()
            .and_then(Iterator::next)
            .map_or(DIGITS.len(), digit);
        let middle = usize::midpoint(floor, ceiling);
        if middle > floor {
            key.push(char::from(DIGITS[middle]));
            return key;
        }
        key.push(char::from(DIGITS[floor]));
        if ceiling > floor {
            high = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_always_fits_between_any_two_and_after_the_last() {
        let mut keys = vec![after("")];
        let mut seed = 7_usize;
        for _ in 0..2_000 {
            // Any place, the two ends included.
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let at = (seed >> 8) % (keys.len() + 1);
            let low = at.checked_sub(1).map_or("", |before| keys[before].as_str());
            let key = match keys.get(at) {
                Some(high) => between(low, high),
                None => after(low),
            };
            assert!(low < key.as_str(), "{low} {key}");
            assert!(keys.get(at).is_none_or(|high| key < *high), "{low} {key}");
            assert!(!key.ends_with('0'), "{key}");
            keys.insert(at, key);
        }
        // Halving the same gap again and again.
        let low = "a".to_owned();
        let mut high = "b".to_owned();
        for _ in 0..200 {
            let key = between(&low, &high);
            assert!(low < key && key < high, "{key}");
            high = key;
        }
    }
}
