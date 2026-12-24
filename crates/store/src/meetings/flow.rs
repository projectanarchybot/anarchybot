//! How a meeting goes: its beginning, the turns it puts in line and its end. Everything here is
//! one change of the database, made together with whatever caused it.

use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MOST_POINTS, MeetingStart, NewPoint,
    order::{self, Floor, Hand, Next, Topic},
    refused, seats,
};
use crate::{
    AgentId, Body, ConversationId, MeetingId, MeetingPart, MeetingState, PersonId, PointKind,
    StoreError, TurnId, TurnState, access::used, automations, items::written,
};

/// The longest thing a bot notes, in letters, and each answer it offers.
const NOTED: usize = 300;
const OPTION: usize = 40;
const OPTIONS: usize = 3;
/// What fits on the screen at once.
const BLOCKS: usize = 3;
/// The fewest and most turns a meeting takes when the person set no limit.
const LIMITS: (u32, u32) = (4, 40);

struct Going {
    id: MeetingId,
    conversation_id: ConversationId,
    chair: AgentId,
    person_id: String,
    alone: bool,
    asking: bool,
    held: bool,
    heard: bool,
    by_voice: bool,
    turns: u32,
    limit: Option<u32>,
    started_at: i64,
}

/// Gives the floor in every meeting that goes on and has nobody on it.
pub(crate) fn settle(connection: &Connection, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT id, conversation_id, chair, person_id, alone, asking, held, heard, by_voice,
        turns, turn_limit, ifnull(started_at, 0) FROM meetings WHERE state = 'going'";
    let going = connection
        .prepare_cached(sql)?
        .query_map([], |row| {
            Ok(Going {
                id: row.get(0)?,
                conversation_id: row.get(1)?,
                chair: row.get(2)?,
                person_id: row.get(3)?,
                alone: row.get(4)?,
                asking: row.get(5)?,
                held: row.get(6)?,
                heard: row.get(7)?,
                by_voice: row.get(8)?,
                turns: row.get(9)?,
                limit: row.get(10)?,
                started_at: row.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for meeting in going {
        // Some changes are made without a time: a pause is then compared with the beginning.
        let at = if at == 0 { meeting.started_at } else { at };
        advance(connection, meeting, at)?;
    }
    Ok(())
}

/// The latest turn that was given the floor.
struct Last {
    turn: i64,
    agent: AgentId,
    state: TurnState,
    part: MeetingPart,
    failure: Option<String>,
    /// Its bot cannot speak now.
    away: bool,
}

fn last(connection: &Connection, id: &MeetingId, at: i64) -> rusqlite::Result<Option<Last>> {
    let sql = "SELECT t.id, t.agent_id, t.state, t.meeting_part, t.failure,
            a.removed_at IS NOT NULL OR a.retired_at IS NOT NULL OR ifnull(a.paused_until > ?2, 0)
        FROM turns t JOIN agents a ON a.id = t.agent_id
        WHERE t.meeting = ?1 AND t.meeting_part <> 'prepare' ORDER BY t.id DESC LIMIT 1";
    connection
        .prepare_cached(sql)?
        .query_row(params![id, at], |row| {
            Ok(Last {
                turn: row.get(0)?,
                agent: row.get(1)?,
                state: row.get(2)?,
                part: row.get(3)?,
                failure: row.get(4)?,
                away: row.get(5)?,
            })
        })
        .optional()
}

/// What stops a meeting in order: a limit of spending or of the account.
fn over_limit(state: TurnState, failure: Option<&str>) -> bool {
    match state {
        TurnState::Limit => true,
        TurnState::Paused => matches!(failure, Some("kept" | "quota_exceeded")),
        TurnState::Failed => failure == Some("quota_exceeded"),
        _ => false,
    }
}

fn advance(connection: &Connection, mut meeting: Going, at: i64) -> Result<(), StoreError> {
    let id = meeting.id.clone();
    if let Some(last) = last(connection, &id, at)? {
        if over_limit(last.state, last.failure.as_deref()) {
            end(connection, &id, at)?;
            return Ok(());
        }
        match last.state {
            TurnState::Queued if last.away => {
                let sql = "UPDATE turns SET state = 'stopped', ended_at = ?2 WHERE id = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![last.turn, at])?;
            }
            // It speaks, or waits for the service to come back.
            TurnState::Queued | TurnState::Running | TurnState::Paused => return Ok(()),
            // Its yes is waited for only while somebody is there to give it.
            TurnState::Waiting if !meeting.alone && last.part == MeetingPart::Speak => {
                return Ok(());
            }
            TurnState::Failed if last.failure.as_deref() != Some("server_stopped") => {
                let sql = "UPDATE meeting_bots SET missed = 1
                    WHERE meeting_id = ?1 AND agent_id = ?2";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, last.agent])?;
            }
            _ => {}
        }
        if last.part == MeetingPart::Close {
            end(connection, &id, at)?;
            return Ok(());
        }
    }
    if (meeting.asking && !meeting.alone) || meeting.held {
        return Ok(());
    }
    let present = present(connection, &meeting, at)?;
    let limit = match meeting.limit {
        Some(limit) => limit,
        None => counted_limit(connection, &id)?,
    };
    loop {
        let topic = current(connection, &id)?;
        let floor = Floor {
            chair: meeting.chair.clone(),
            present: present.clone(),
            hands: hands(connection, &id, topic.as_ref().map(|topic| topic.0))?,
            heard: meeting.heard,
            topic: topic.as_ref().map(|(_, topic)| topic.clone()),
            turns: meeting.turns,
            limit,
        };
        match order::next(&floor) {
            Next::Speak(agent) => {
                give(connection, &meeting, &agent, MeetingPart::Speak)?;
                let topic = topic.map(|topic| topic.0);
                let sql = "DELETE FROM meeting_hands WHERE meeting_id = ?1 AND agent_id = ?2
                    AND (topic IS NULL OR topic IS ?3)";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, agent, topic])?;
                let sql = "UPDATE meeting_topics SET opened = 1 WHERE id = ?1";
                connection.prepare_cached(sql)?.execute([topic])?;
                // By voice, the next one waits until this one was heard.
                let sql = "UPDATE meetings SET turns = turns + 1, heard = 0, held = ?2
                    WHERE id = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, meeting.by_voice])?;
                return Ok(());
            }
            Next::Move => {
                let sql = "UPDATE meeting_topics SET done = 1 WHERE id = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute([topic.map(|topic| topic.0)])?;
            }
            Next::Close(agent) => {
                give(connection, &meeting, &agent, MeetingPart::Close)?;
                let sql = "UPDATE meetings SET turns = turns + 1, heard = 0, held = 0
                    WHERE id = ?1";
                connection.prepare_cached(sql)?.execute([&id])?;
                return Ok(());
            }
            Next::End => {
                end(connection, &id, at)?;
                return Ok(());
            }
        }
        meeting.heard = false;
    }
}

fn give(
    connection: &Connection,
    meeting: &Going,
    agent: &AgentId,
    part: MeetingPart,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO turns (conversation_id, agent_id, state, asker, meeting, meeting_part)
        VALUES (?1, ?2, 'queued', ?3, ?4, ?5)";
    connection.prepare_cached(sql)?.execute(params![
        meeting.conversation_id,
        agent,
        meeting.person_id,
        meeting.id,
        part
    ])?;
    Ok(())
}

/// Who sits in the meeting and can speak now: of the bots of who it is for alone.
fn present(connection: &Connection, meeting: &Going, at: i64) -> rusqlite::Result<Vec<AgentId>> {
    let used = used("a", "?4");
    let sql = format!(
        "SELECT b.agent_id FROM meeting_bots b
        JOIN agents a ON a.id = b.agent_id
        JOIN participants p ON p.conversation_id = ?2 AND p.agent_id = b.agent_id
        WHERE b.meeting_id = ?1 AND a.removed_at IS NULL AND a.retired_at IS NULL
            AND NOT ifnull(a.paused_until > ?3, 0) AND {used}
        ORDER BY b.position"
    );
    let of = params![meeting.id, meeting.conversation_id, at, meeting.person_id];
    connection
        .prepare_cached(&sql)?
        .query_map(of, |row| row.get(0))?
        .collect()
}

/// Twice the agenda, so that each topic may be answered, one turn for each who sits in it and the
/// record.
fn counted_limit(connection: &Connection, id: &MeetingId) -> rusqlite::Result<u32> {
    let sql = "SELECT 2 * (SELECT count(*) FROM meeting_topics WHERE meeting_id = ?1)
        + (SELECT count(*) FROM meeting_bots WHERE meeting_id = ?1) + 1";
    let counted: u32 = connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))?;
    Ok(counted.clamp(LIMITS.0, LIMITS.1))
}

/// The first topic that is not done.
fn current(connection: &Connection, id: &MeetingId) -> rusqlite::Result<Option<(i64, Topic)>> {
    let sql = "SELECT id, agent_id, opened FROM meeting_topics
        WHERE meeting_id = ?1 AND NOT done ORDER BY position, id LIMIT 1";
    connection
        .prepare_cached(sql)?
        .query_row([id], |row| {
            let topic = Topic {
                owner: row.get(1)?,
                opened: row.get(2)?,
            };
            Ok((row.get(0)?, topic))
        })
        .optional()
}

fn hands(
    connection: &Connection,
    id: &MeetingId,
    topic: Option<i64>,
) -> rusqlite::Result<Vec<Hand>> {
    let sql = "SELECT agent_id, named FROM meeting_hands
        WHERE meeting_id = ?1 AND (topic IS NULL OR topic IS ?2) ORDER BY named DESC, seq";
    connection
        .prepare_cached(sql)?
        .query_map(params![id, topic], |row| {
            Ok(Hand {
                agent: row.get(0)?,
                named: row.get(1)?,
            })
        })?
        .collect()
}

/// Stops the turns of a meeting that did not start. Returns those running, which only the engine
/// can stop.
fn stop_turns(
    connection: &Connection,
    id: &MeetingId,
    parts: &str,
    at: i64,
) -> rusqlite::Result<Vec<TurnId>> {
    let sql = "UPDATE turns SET state = 'stopped', ended_at = ?2
        WHERE meeting = ?1 AND meeting_part IN (SELECT value FROM json_each(?3))
            AND state IN ('queued', 'waiting', 'limit', 'paused')";
    connection
        .prepare_cached(sql)?
        .execute(params![id, at, parts])?;
    let sql = "SELECT id FROM turns WHERE meeting = ?1 AND state = 'running'
        AND meeting_part IN (SELECT value FROM json_each(?2))";
    connection
        .prepare_cached(sql)?
        .query_map(params![id, parts], |row| row.get(0).map(TurnId))?
        .collect()
}

const EVERY_PART: &str = r#"["prepare", "speak", "close"]"#;

fn end(connection: &Connection, id: &MeetingId, at: i64) -> Result<Vec<TurnId>, StoreError> {
    let running = stop_turns(connection, id, EVERY_PART, at)?;
    let sql = "DELETE FROM meeting_hands WHERE meeting_id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    let sql = "UPDATE meetings SET state = 'ended', ended_at = max(?2, ifnull(started_at, 0)),
            held = 0, asking = 0, heard = 0,
            last_message = (SELECT ifnull(max(seq), 0) FROM messages
                WHERE conversation_id = meetings.conversation_id)
        WHERE id = ?1 AND state = 'going'";
    if connection.prepare_cached(sql)?.execute(params![id, at])? > 0 {
        automations::note_meeting(connection, id, at)?;
    }
    Ok(running)
}

pub(super) fn start(
    connection: &Connection,
    starting: &MeetingStart,
) -> Result<Vec<TurnId>, StoreError> {
    let MeetingStart {
        id,
        person,
        at,
        alone,
        by_voice,
        next,
    } = starting;
    let sql = "SELECT EXISTS (SELECT 1 FROM meetings g WHERE g.conversation_id = m.conversation_id
            AND g.state = 'going'),
            m.every <> 'once' AND m.routine_id IS NOT NULL
        FROM meetings m WHERE m.id = ?1 AND m.state = 'planned'";
    let (busy, repeats): (bool, bool) = connection
        .prepare_cached(sql)?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or(StoreError::NotFound("meeting"))?;
    if busy {
        return Err(refused("this group is already in a meeting"));
    }
    // Who is not ready is not waited for.
    let sql = "UPDATE meeting_bots SET missed = 1 WHERE meeting_id = ?1 AND agent_id IN
        (SELECT agent_id FROM turns WHERE meeting = ?1 AND meeting_part = 'prepare'
            AND state <> 'done') AND notes IS NULL";
    connection.prepare_cached(sql)?.execute([id])?;
    let running = stop_turns(connection, id, r#"["prepare"]"#, *at)?;
    let sql = "UPDATE meetings SET state = 'going', alone = ?2, by_voice = ?3, started_at = ?4,
            person_id = ?5, held = 0,
            first_message = (SELECT ifnull(max(seq), 0) FROM messages
                WHERE conversation_id = meetings.conversation_id)
        WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![id, alone, by_voice, at, person])?;
    call_the_late(connection, id, *at)?;
    if repeats {
        plan_next(connection, id, &next.0, &next.1)?;
    }
    settle(connection, *at)?;
    Ok(running)
}

/// Whoever has a task of the time before that is past its day asks to speak of it.
fn call_the_late(connection: &Connection, id: &MeetingId, at: i64) -> rusqlite::Result<()> {
    let sql = "INSERT INTO meeting_hands (meeting_id, agent_id, topic, named)
        SELECT m.id, p.agent_id, c.id, 0 FROM meetings m
        JOIN meeting_topics c ON c.meeting_id = m.id AND c.recap
        JOIN meetings b ON b.id = (SELECT id FROM meetings
            WHERE conversation_id = m.conversation_id AND state = 'ended' AND noted IS NULL
            ORDER BY ended_at DESC LIMIT 1)
        JOIN meeting_points p ON p.meeting_id = b.id AND p.confirmed
        JOIN items i ON i.id = p.id
        JOIN meeting_bots s ON s.meeting_id = m.id AND s.agent_id = p.agent_id
        WHERE m.id = ?1 AND i.done_at IS NULL AND i.day < date(?2 / 1000, 'unixepoch')
        GROUP BY p.agent_id ORDER BY min(p.seq)";
    connection.prepare_cached(sql)?.execute(params![id, at])?;
    Ok(())
}

/// Marks the one that comes after a meeting that comes back, with the same agenda.
fn plan_next(
    connection: &Connection,
    id: &MeetingId,
    next: &MeetingId,
    recap: &str,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO meetings (id, conversation_id, title, chair, person_id, state,
            to_board, every, weekday, at_hour, zone, routine_id, turn_limit)
        SELECT ?2, conversation_id, title, chair, person_id, 'planned', to_board, every, weekday,
            at_hour, zone, routine_id, turn_limit FROM meetings WHERE id = ?1";
    connection.prepare_cached(sql)?.execute(params![id, next])?;
    let sql = "INSERT INTO meeting_bots (meeting_id, agent_id, position)
        SELECT ?2, agent_id, position FROM meeting_bots WHERE meeting_id = ?1";
    connection.prepare_cached(sql)?.execute(params![id, next])?;
    let sql = "INSERT INTO meeting_topics (meeting_id, position, title, agent_id, minutes, recap)
        SELECT ?2, position, title, agent_id, minutes, recap FROM meeting_topics
        WHERE meeting_id = ?1 ORDER BY position, id";
    connection.prepare_cached(sql)?.execute(params![id, next])?;
    let sql = "INSERT INTO meeting_topics (meeting_id, position, title, agent_id, minutes, recap)
        SELECT id, -1, ?2, chair, 1, 1 FROM meetings WHERE id = ?1 AND NOT EXISTS
            (SELECT 1 FROM meeting_topics WHERE meeting_id = ?1 AND recap)";
    connection
        .prepare_cached(sql)?
        .execute(params![next, recap])?;
    Ok(())
}

fn require_going(connection: &Connection, id: &MeetingId) -> Result<(), StoreError> {
    let sql = "SELECT 1 FROM meetings WHERE id = ?1 AND state = ?2";
    connection
        .prepare_cached(sql)?
        .query_row(params![id, MeetingState::Going], |_| Ok(()))
        .optional()?
        .ok_or(StoreError::NotFound("meeting going on"))
}

pub(super) fn wrap_up(
    connection: &Connection,
    id: &MeetingId,
    at: i64,
) -> Result<Vec<TurnId>, StoreError> {
    require_going(connection, id)?;
    let sql = "SELECT EXISTS (SELECT 1 FROM turns WHERE meeting = ?1 AND meeting_part = 'close'
        AND state IN ('queued', 'running'))";
    let closing: bool = connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))?;
    if closing {
        return Ok(end(connection, id, at)?);
    }
    let sql = "UPDATE meeting_topics SET done = 1 WHERE meeting_id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    let sql = "DELETE FROM meeting_hands WHERE meeting_id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    let sql = "UPDATE meetings SET asking = 0, held = 0, heard = 0 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    let running = stop_turns(connection, id, r#"["speak"]"#, at)?;
    settle(connection, at)?;
    Ok(running)
}

pub(super) fn pass(
    connection: &Connection,
    id: &MeetingId,
    at: i64,
) -> Result<Vec<TurnId>, StoreError> {
    require_going(connection, id)?;
    let running = stop_turns(connection, id, r#"["speak"]"#, at)?;
    let sql = "UPDATE meetings SET asking = 0, held = 0 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    settle(connection, at)?;
    Ok(running)
}

pub(super) fn heard(
    connection: &Connection,
    id: &MeetingId,
    named: &[AgentId],
    at: i64,
) -> Result<(), StoreError> {
    let sql = "UPDATE meetings SET heard = 1, asking = 0, held = 0
        WHERE id = ?1 AND state = 'going'";
    if connection.prepare_cached(sql)?.execute([id])? == 0 {
        return Ok(());
    }
    let seated = seats(connection, id)?;
    let sql = "INSERT INTO meeting_hands (meeting_id, agent_id, named) VALUES (?1, ?2, 1)";
    let mut insert = connection.prepare_cached(sql)?;
    for agent in named.iter().filter(|agent| seated.contains(agent)) {
        insert.execute(params![id, agent])?;
    }
    settle(connection, at)
}

pub(super) fn listen(
    connection: &Connection,
    conversation_id: &ConversationId,
    heard: bool,
    at: i64,
) -> Result<(), StoreError> {
    let sql = "UPDATE meetings SET by_voice = ?2, held = 0
        WHERE conversation_id = ?1 AND state = 'going'";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, heard])?;
    settle(connection, at)
}

/// Puts a turn of a meeting back in line, after it was cut or its request answered. Returns
/// `false` for one the meeting no longer waits for, which goes on as any turn.
pub(crate) fn take_up(
    connection: &Connection,
    from: TurnId,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<bool> {
    let sql = "INSERT INTO turns (conversation_id, agent_id, state, asker, meeting, meeting_part)
        SELECT ?2, ?3, 'queued', m.person_id, m.id, t.meeting_part
        FROM turns t JOIN meetings m ON m.id = t.meeting
        WHERE t.id = ?1 AND m.state = iif(t.meeting_part = 'prepare', 'planned', 'going')
            AND NOT EXISTS (SELECT 1 FROM turns o WHERE o.meeting = m.id
                AND o.meeting_part <> 'prepare' AND o.state IN ('queued', 'running')
                AND t.meeting_part <> 'prepare')";
    let added =
        connection
            .prepare_cached(sql)?
            .execute(params![from.0, conversation_id, agent_id])?;
    Ok(added > 0)
}

/// Keeps what a bot prepared, a few lines of it.
pub(crate) fn keep_notes(
    connection: &Connection,
    turn: TurnId,
    text: &str,
) -> rusqlite::Result<()> {
    let sql = "UPDATE meeting_bots SET notes = substr(?2, 1, 1000)
        WHERE (meeting_id, agent_id) = (SELECT meeting, agent_id FROM turns WHERE id = ?1)
            AND ?2 <> ''";
    connection
        .prepare_cached(sql)?
        .execute(params![turn.0, text.trim()])?;
    Ok(())
}

pub(super) fn of_turn(
    connection: &Connection,
    turn: TurnId,
) -> rusqlite::Result<Option<(MeetingId, ConversationId, MeetingPart)>> {
    let sql = "SELECT meeting, conversation_id, meeting_part FROM turns
        WHERE id = ?1 AND meeting IS NOT NULL";
    connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()
}

/// The meeting going on that a turn speaks in.
fn speaking(connection: &Connection, turn: TurnId) -> Result<MeetingId, StoreError> {
    match of_turn(connection, turn)? {
        Some((meeting, _, MeetingPart::Speak | MeetingPart::Close)) => {
            require_going(connection, &meeting)?;
            Ok(meeting)
        }
        _ => Err(StoreError::NotFound("meeting going on")),
    }
}

pub(super) fn note(
    connection: &Connection,
    turn: TurnId,
    point: &NewPoint,
) -> Result<(), StoreError> {
    let id = speaking(connection, turn)?;
    let text = point.text.trim();
    if text.is_empty() || text.chars().count() > NOTED {
        return Err(refused("write it in one short sentence, up to 300 letters"));
    }
    // Whose it is: a bot of the meeting, or else someone from outside who reads its group.
    let (mut owner, mut person): (Option<AgentId>, Option<PersonId>) = (None, None);
    if let Some(name) = point
        .whose
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        let sql = "SELECT a.id FROM meeting_bots b JOIN agents a ON a.id = b.agent_id
            WHERE b.meeting_id = ?1 AND a.name = ?2 COLLATE NOCASE";
        owner = connection
            .prepare_cached(sql)?
            .query_row(params![id, name], |row| row.get(0))
            .optional()?;
        if owner.is_none() {
            let sql = "SELECT p.id FROM meetings m
                JOIN people p ON p.guest_of = m.conversation_id
                WHERE m.id = ?1 AND p.removed_at IS NULL AND p.name = ?2 COLLATE NOCASE";
            person = connection
                .prepare_cached(sql)?
                .query_row(params![id, name], |row| row.get(0))
                .optional()?;
            if person.is_none() {
                return Err(refused("nobody of this meeting has that name"));
            }
        }
    }
    if let Some(due) = &point.due {
        let sql = "SELECT date(?1) IS ?1";
        if !connection
            .prepare_cached(sql)?
            .query_row([due], |row| row.get::<_, bool>(0))?
        {
            return Err(refused("write the day as YYYY-MM-DD"));
        }
    }
    let options: Vec<&str> = match point.kind {
        PointKind::Open => point.options.iter().map(|option| option.trim()).collect(),
        PointKind::Decided | PointKind::Task => Vec::new(),
    };
    let fits = |option: &&str| !option.is_empty() && option.chars().count() <= OPTION;
    if options.len() > OPTIONS || !options.iter().all(fits) {
        return Err(refused("offer at most 3 short answers"));
    }
    let sql = "SELECT count(*), ifnull(max(kind = ?2 AND text = ?3), 0)
        FROM meeting_points WHERE meeting_id = ?1";
    let (count, repeated): (u32, bool) = connection
        .prepare_cached(sql)?
        .query_row(params![id, point.kind, text], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    if repeated {
        return Ok(());
    }
    if count >= MOST_POINTS {
        return Err(StoreError::NoRoom("notes in this meeting"));
    }
    let options = (!options.is_empty()).then(|| written(&options));
    let sql = "INSERT INTO meeting_points (id, meeting_id, kind, text, agent_id, due, topic,
            options, person_id)
        VALUES (?2, ?1, ?3, ?4, ?5, ?6, ifnull((SELECT title FROM meeting_topics
            WHERE meeting_id = ?1 AND NOT done ORDER BY position, id LIMIT 1),
            (SELECT title FROM meetings WHERE id = ?1)), ?7, ?8)";
    // The id of a task is the one its item of the board will have.
    let item = crate::ItemId::random();
    connection.prepare_cached(sql)?.execute(params![
        id, item, point.kind, text, owner, point.due, options, person
    ])?;
    if point.kind == PointKind::Open {
        let sql = "UPDATE meetings SET asking = 1 WHERE id = ?1 AND NOT alone";
        connection.prepare_cached(sql)?.execute([&id])?;
    }
    Ok(())
}

pub(super) fn raise(
    connection: &Connection,
    turn: TurnId,
    topic: Option<u32>,
) -> Result<(), StoreError> {
    let id = speaking(connection, turn)?;
    let wanted = match topic {
        Some(number) => {
            let sql = "SELECT id FROM meeting_topics WHERE meeting_id = ?1
                ORDER BY position, id LIMIT 1 OFFSET ?2";
            let found: Option<i64> = connection
                .prepare_cached(sql)?
                .query_row(params![id, number.saturating_sub(1)], |row| row.get(0))
                .optional()?;
            let found = found.ok_or_else(|| refused("there is no topic of that number"))?;
            let sql = "SELECT done FROM meeting_topics WHERE id = ?1";
            if connection
                .prepare_cached(sql)?
                .query_row([found], |row| row.get::<_, bool>(0))?
            {
                return Err(refused("that topic is over"));
            }
            found
        }
        None => match current(connection, &id)? {
            Some((current, _)) => current,
            None => return Err(refused("the agenda is over")),
        },
    };
    // One hand of a bot for each topic.
    let sql = "INSERT INTO meeting_hands (meeting_id, agent_id, topic, named)
        SELECT ?1, agent_id, ?3, 0 FROM turns WHERE id = ?2 AND NOT EXISTS
            (SELECT 1 FROM meeting_hands h WHERE h.meeting_id = ?1 AND h.topic = ?3
                AND h.agent_id = turns.agent_id)";
    connection
        .prepare_cached(sql)?
        .execute(params![id, turn.0, wanted])?;
    Ok(())
}

pub(super) fn show(
    connection: &Connection,
    turn: TurnId,
    blocks: &[Body],
) -> Result<(), StoreError> {
    let id = speaking(connection, turn)?;
    if blocks.is_empty() || blocks.len() > BLOCKS {
        return Err(refused("show 1 to 3 blocks"));
    }
    for block in blocks {
        if !matches!(
            block,
            Body::Table { .. } | Body::Chart { .. } | Body::Numbers { .. }
        ) {
            return Err(refused(
                "only a table, a chart or numbers fit on the screen",
            ));
        }
        block.check().map_err(StoreError::Refused)?;
    }
    let sql = "UPDATE meetings SET shown = ?2 WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![id, written(&blocks)])?;
    Ok(())
}

pub(super) fn prepare(connection: &Connection, at: i64, ahead: i64) -> Result<bool, StoreError> {
    let sql = "SELECT m.id, r.next_at FROM meetings m JOIN routines r ON r.id = m.routine_id
        WHERE m.state = 'planned' AND r.enabled AND r.next_at > ?1 AND r.next_at <= ?1 + ?2
            AND m.prepared_for IS NOT r.next_at";
    let due = connection
        .prepare_cached(sql)?
        .query_map(params![at, ahead], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(MeetingId, i64)>>>()?;
    let mut put = false;
    for (id, next_at) in due {
        let sql = "UPDATE meeting_bots SET notes = NULL, missed = 0 WHERE meeting_id = ?1";
        connection.prepare_cached(sql)?.execute([&id])?;
        // Only those with a topic have something to prepare.
        let sql = "INSERT INTO turns
                (conversation_id, agent_id, state, asker, meeting, meeting_part)
            SELECT m.conversation_id, b.agent_id, 'queued', m.person_id, m.id, 'prepare'
            FROM meetings m JOIN meeting_bots b ON b.meeting_id = m.id
            JOIN agents a ON a.id = b.agent_id AND a.removed_at IS NULL AND a.retired_at IS NULL
            WHERE m.id = ?1 AND EXISTS (SELECT 1 FROM meeting_topics t
                WHERE t.meeting_id = m.id AND t.agent_id = b.agent_id)
            ORDER BY b.position";
        put |= connection.prepare_cached(sql)?.execute([&id])? > 0;
        let sql = "UPDATE meetings SET prepared_for = ?2 WHERE id = ?1";
        connection
            .prepare_cached(sql)?
            .execute(params![id, next_at])?;
    }
    Ok(put)
}
