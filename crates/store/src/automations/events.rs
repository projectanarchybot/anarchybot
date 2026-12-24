//! What sets automations off that is no row of its own to be written: a watched page or price that
//! changed, spending that went over an amount and a meeting that ended. Each is noted in the change
//! that causes it, and the log keeps those that are found nowhere else.

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value};

use super::{
    Happening, MEETING_ENDED, OVER, PAGE_CHANGED, PRICE_UNDER, SPENT_OVER, listeners, note, offer,
};
use crate::{
    AutomationId, Item, MeetingId, RoutineId, StoreError, Watch, WatchKind, WatchState,
    items::{json, written},
    unkept,
};

/// How long what happened is kept for a look at the past.
const LOGGED_FOR: i64 = 31 * 24 * 60 * 60 * 1000;
const DAY: i64 = 24 * 60 * 60 * 1000;

/// Keeps what happened, unless it is of a conversation that keeps nothing. One of the same key is
/// kept once.
pub(super) fn log(
    connection: &Connection,
    happening: &Happening<'_>,
    automation: Option<&AutomationId>,
    data: &Map<String, Value>,
    at: i64,
) -> Result<(), StoreError> {
    if let Some(conversation) = happening.conversation
        && unkept::is_unkept(connection, conversation)?
    {
        return Ok(());
    }
    connection
        .prepare_cached("DELETE FROM event_log WHERE at < ?1")?
        .execute([at - LOGGED_FOR])?;
    let sql = "INSERT OR IGNORE INTO event_log (event, owner, automation, at, key, data)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
    connection.prepare_cached(sql)?.execute(params![
        happening.event,
        happening.owner,
        automation,
        at,
        happening.key,
        written(data)
    ])?;
    Ok(())
}

fn fields<const N: usize>(fields: [(&str, Value); N]) -> Map<String, Value> {
    fields
        .into_iter()
        .filter(|(_, value)| !value.is_null() && value != "")
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// An amount in cents as the number a person types.
pub(super) fn units(cents: i64) -> Value {
    #[allow(clippy::cast_precision_loss)]
    let units = cents as f64 / 100.0;
    units.into()
}

/// Tells of what a look at a watch found changed, against what the look before it had seen.
pub(crate) fn note_watch(
    connection: &Connection,
    routine: &RoutineId,
    seen: Option<&str>,
) -> Result<(), StoreError> {
    let Some(state) = seen.and_then(|seen| serde_json::from_str::<WatchState>(seen).ok()) else {
        return Ok(());
    };
    let sql = "SELECT name, person_id, watch, check_seen, check_first ->> 'of'
        FROM routines WHERE id = ?1 AND watch IS NOT NULL";
    let found = connection
        .prepare_cached(sql)?
        .query_row([routine], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                json::<Watch>(row, 2)?,
                row.get::<_, Option<WatchState>>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })
        .optional()?;
    let Some((name, person, Some(watch), before, address)) = found else {
        return Ok(());
    };
    let before = before.unwrap_or_default();
    let event = match watch.kind {
        WatchKind::Page if before.mark.is_some() && before.mark != state.mark => PAGE_CHANGED,
        WatchKind::Price if fell(&watch, &before, &state) => PRICE_UNDER,
        _ => return Ok(()),
    };
    let data = fields([
        ("watch", routine.as_str().into()),
        ("title", name.into()),
        ("address", address.into()),
        (
            "price",
            state
                .price
                .as_ref()
                .map_or(Value::Null, |price| units(price.cents)),
        ),
        (
            "before",
            before
                .price
                .as_ref()
                .map_or(Value::Null, |price| units(price.cents)),
        ),
        ("currency", state.price.map(|price| price.currency).into()),
    ]);
    // What the look before had seen moves only once this one is kept.
    let key = format!("{routine}:{}", before.looked);
    let happening = Happening {
        event,
        owner: Some(&person),
        conversation: None,
        key: Some(&key),
    };
    note(connection, &happening, state.looked, |_| Ok(Some(data)))
}

/// Lower than the look before in the same currency, or under what the watch waits for already at
/// its first look.
fn fell(watch: &Watch, before: &WatchState, now: &WatchState) -> bool {
    let Some(price) = &now.price else {
        return false;
    };
    match &before.price {
        Some(was) => was.currency == price.currency && price.cents < was.cents,
        None => watch
            .below
            .as_ref()
            .is_some_and(|below| below.currency == price.currency && price.cents < below.cents),
    }
}

/// Tells of the spending of the month of an expense, to each automation whose amount it went over:
/// once for each month, amount and currency.
pub(crate) fn note_spent(connection: &Connection, item: &Item, at: i64) -> Result<(), StoreError> {
    if item.kind != "expense" {
        return Ok(());
    }
    let Some(month) = item.day.as_deref().and_then(|day| day.get(..7)) else {
        return Ok(());
    };
    let listening = listeners(connection, "event = ?1 AND enabled", [SPENT_OVER])?;
    if listening.is_empty() {
        return Ok(());
    }
    // A day of leeway for who is behind the clock of the server; older months are not news.
    let sql = "SELECT ?1 >= strftime('%Y-%m', ?2 / 1000, 'unixepoch')";
    let recent: bool = connection.query_row(sql, params![month, at - DAY], |row| row.get(0))?;
    if !recent {
        return Ok(());
    }
    for listener in listening {
        let Some(over) = listener.with.get(OVER) else {
            continue;
        };
        for (currency, cents) in spent(connection, &listener.person_id, month)? {
            let data = fields([
                ("amount", units(cents)),
                ("currency", currency.as_str().into()),
                ("month", month.into()),
            ]);
            let key = format!("spent:{month}:{currency}:{over}");
            let happening = Happening {
                event: SPENT_OVER,
                owner: Some(&listener.person_id),
                conversation: item.conversation_id.as_ref(),
                key: Some(&key),
            };
            offer(connection, &listener, &happening, &data, at)?;
        }
    }
    Ok(())
}

/// What a person spent in a month (`YYYY-MM`), of each currency apart.
fn spent(
    connection: &Connection,
    person: &str,
    month: &str,
) -> rusqlite::Result<Vec<(String, i64)>> {
    let sql = "SELECT json_extract(data, '$.amount.currency'),
            sum(json_extract(data, '$.amount.cents'))
        FROM items WHERE (owner IS NULL OR owner = ?1) AND kind = 'expense'
            AND day BETWEEN ?2 || '-01' AND ?2 || '-31' AND data ->> '$.amount' IS NOT NULL
        GROUP BY 1";
    connection
        .prepare_cached(sql)?
        .query_map(params![person, month], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// Tells of a meeting that just ended, to whom its conversation is for.
pub(crate) fn note_meeting(
    connection: &Connection,
    id: &MeetingId,
    at: i64,
) -> Result<(), StoreError> {
    if listeners(connection, "event = ?1 AND enabled", [MEETING_ENDED])?.is_empty() {
        return Ok(());
    }
    let sql = "SELECT m.title, c.owner, m.conversation_id FROM meetings m
        JOIN conversations c ON c.id = m.conversation_id WHERE m.id = ?1";
    let (title, owner, conversation): (String, Option<String>, _) = connection
        .prepare_cached(sql)?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    let happening = Happening {
        event: MEETING_ENDED,
        owner: owner.as_deref(),
        conversation: Some(&conversation),
        key: Some(id.as_str()),
    };
    let data = fields([("title", title.into())]);
    note(connection, &happening, at, |_| Ok(Some(data)))
}
