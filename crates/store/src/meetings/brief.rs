//! What a bot is given when a turn of a meeting is its own: the agenda, what was decided, its
//! notes and what was just said. Never the whole meeting.

use rusqlite::{Connection, OptionalExtension, Params, Row, params};

use super::TOLD;
use crate::{AgentId, ConversationId, MeetingId, MeetingPart, PointKind, TurnId};

/// Open tasks of a bot it is reminded of at most.
const TASKS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgreedState {
    Done,
    Late,
    Open,
}

/// A task agreed the time before, as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agreed {
    pub text: String,
    pub whose: Option<String>,
    pub state: AgreedState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted {
    pub kind: PointKind,
    pub text: String,
    pub whose: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeetingBrief {
    pub part: MeetingPart,
    pub title: String,
    /// The one the meeting is on.
    pub topic: Option<String>,
    /// Each topic and whether it is over.
    pub agenda: Vec<(String, bool)>,
    /// The topics of this bot.
    pub own: Vec<String>,
    /// Who sits in it, by name.
    pub team: Vec<String>,
    /// The open tasks of this bot.
    pub tasks: Vec<String>,
    /// What was decided; for the record, everything noted.
    pub noted: Vec<Noted>,
    /// What it prepared.
    pub notes: Option<String>,
    /// What the person said since it last spoke.
    pub said: Vec<String>,
    /// What the colleague who spoke before said.
    pub colleague: Option<(String, String)>,
    /// What was agreed the time before, on the topic that looks at it.
    pub before: Vec<Agreed>,
    /// Nobody is there to answer.
    pub alone: bool,
    pub by_voice: bool,
}

struct Seat {
    meeting: MeetingId,
    agent: AgentId,
    conversation: ConversationId,
    first: i64,
}

fn list<T>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> rusqlite::Result<Vec<T>> {
    connection
        .prepare_cached(sql)?
        .query_map(params, read)?
        .collect()
}

pub(crate) fn brief(
    connection: &Connection,
    turn: TurnId,
    at: i64,
) -> rusqlite::Result<Option<MeetingBrief>> {
    let sql = "SELECT m.id, t.meeting_part, t.agent_id, m.title, m.alone, m.by_voice,
            m.conversation_id, ifnull(m.first_message, 0),
            (SELECT notes FROM meeting_bots WHERE meeting_id = m.id AND agent_id = t.agent_id)
        FROM turns t JOIN meetings m ON m.id = t.meeting WHERE t.id = ?1";
    let found = connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| {
            let seat = Seat {
                meeting: row.get(0)?,
                agent: row.get(2)?,
                conversation: row.get(6)?,
                first: row.get(7)?,
            };
            let brief = MeetingBrief {
                part: row.get(1)?,
                title: row.get(3)?,
                topic: None,
                agenda: Vec::new(),
                own: Vec::new(),
                team: Vec::new(),
                tasks: Vec::new(),
                noted: Vec::new(),
                notes: row.get(8)?,
                said: Vec::new(),
                colleague: None,
                before: Vec::new(),
                alone: row.get(4)?,
                by_voice: row.get(5)?,
            };
            Ok((seat, brief))
        })
        .optional()?;
    let Some((seat, mut brief)) = found else {
        return Ok(None);
    };
    let speaks = brief.part == MeetingPart::Speak;
    let sql = "SELECT title, done, recap, agent_id IS ?2 FROM meeting_topics
        WHERE meeting_id = ?1 ORDER BY position, id";
    let topics = list(connection, sql, params![seat.meeting, seat.agent], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, bool>(1)?,
            row.get::<_, bool>(2)?,
            row.get::<_, bool>(3)?,
        ))
    })?;
    let mut recap = false;
    for (title, done, looks_back, own) in topics {
        if speaks && !done && brief.topic.is_none() {
            brief.topic = Some(title.clone());
            recap = looks_back;
        }
        if own {
            brief.own.push(title.clone());
        }
        brief.agenda.push((title, done));
    }
    let sql = "SELECT a.name FROM meeting_bots b JOIN agents a ON a.id = b.agent_id
        WHERE b.meeting_id = ?1 ORDER BY b.position";
    brief.team = list(connection, sql, [&seat.meeting], |row| row.get(0))?;
    let sql = format!(
        "SELECT i.title FROM items i JOIN conversations c ON c.id = ?3
            WHERE i.kind = 'task' AND i.agent_id = ?1 AND i.done_at IS NULL AND {TOLD}
            ORDER BY i.seq LIMIT ?2"
    );
    let own = params![seat.agent, TASKS, seat.conversation];
    brief.tasks = list(connection, &sql, own, |row| row.get(0))?;
    let sql = "SELECT p.kind, p.text,
            ifnull(a.name, (SELECT name FROM people WHERE people.id = p.person_id))
        FROM meeting_points p
        LEFT JOIN agents a ON a.id = p.agent_id
        WHERE p.meeting_id = ?1 AND (?2 OR p.kind = 'decided') ORDER BY p.seq";
    let all = brief.part == MeetingPart::Close;
    brief.noted = list(connection, sql, params![seat.meeting, all], |row| {
        Ok(Noted {
            kind: row.get(0)?,
            text: row.get(1)?,
            whose: row.get(2)?,
        })
    })?;
    let sql = "SELECT text FROM messages WHERE conversation_id = ?1 AND agent_id IS NULL
            AND app IS NULL AND routine IS NULL AND text <> '' AND seq > max(?2, ifnull(
                (SELECT max(answer) FROM turns WHERE meeting = ?3 AND agent_id = ?4
                    AND meeting_part = 'speak' AND id < ?5), 0))
        ORDER BY seq";
    let since = params![
        seat.conversation,
        seat.first,
        seat.meeting,
        seat.agent,
        turn.0
    ];
    if speaks {
        brief.said = list(connection, sql, since, |row| row.get(0))?;
        let sql = "SELECT a.name, m.text FROM turns t JOIN agents a ON a.id = t.agent_id
            JOIN messages m ON m.seq = t.answer
            WHERE t.meeting = ?1 AND t.meeting_part = 'speak' AND t.agent_id <> ?2
                AND t.state = 'done' AND m.text <> ''
            ORDER BY t.id DESC LIMIT 1";
        brief.colleague = connection
            .prepare_cached(sql)?
            .query_row(params![seat.meeting, seat.agent], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
    }
    if recap {
        brief.before = agreed_before(connection, &seat.conversation, at)?;
    }
    Ok(Some(brief))
}

/// The tasks confirmed in the latest meeting of a conversation that ended.
fn agreed_before(
    connection: &Connection,
    conversation: &ConversationId,
    at: i64,
) -> rusqlite::Result<Vec<Agreed>> {
    let sql = "SELECT i.title, a.name, i.done_at IS NOT NULL,
            ifnull(i.day < date(?2 / 1000, 'unixepoch'), 0)
        FROM meeting_points p JOIN items i ON i.id = p.id
        LEFT JOIN agents a ON a.id = i.agent_id
        WHERE p.confirmed AND p.meeting_id = (SELECT id FROM meetings
            WHERE conversation_id = ?1 AND state = 'ended' AND noted IS NULL
            ORDER BY ended_at DESC LIMIT 1)
        ORDER BY p.seq";
    list(connection, sql, params![conversation, at], |row| {
        let done: bool = row.get(2)?;
        let late: bool = row.get(3)?;
        Ok(Agreed {
            text: row.get(0)?,
            whose: row.get(1)?,
            state: match (done, late) {
                (true, _) => AgreedState::Done,
                (false, true) => AgreedState::Late,
                (false, false) => AgreedState::Open,
            },
        })
    })
}
