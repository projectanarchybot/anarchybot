//! The meetings of the bots of a group. A meeting happens in the conversation of the group; here
//! are its agenda, what was agreed and who sits in it. Who speaks next is decided in the same
//! transaction as whatever ended the turn before, so that a server that goes down in the middle
//! goes on at the same topic.

mod brief;
mod flow;
mod noting;
mod order;

pub(crate) use brief::brief;
pub use brief::{Agreed, AgreedState, MeetingBrief, Noted};
pub(crate) use flow::{keep_notes, settle, take_up};
pub use noting::{NotedPoint, Noting};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, Body, ConversationId, Every, MeetingId, MeetingPart, MeetingState, MessageId,
    PersonId, PointKind, RoutineId, Store, StoreError, TurnId,
    items::{json, written},
};

/// The one rule of a thing `i` told in a meeting of conversation `c`: of everybody, or of whose
/// the conversation is, who alone sees it.
const TOLD: &str = "(i.owner IS NULL OR i.owner = c.owner)";

/// Ended ones of a conversation that are told with it, the latest ones.
const SHOWN_ENDED: u32 = 10;
/// What a meeting can hold.
const MOST_TOPICS: usize = 20;
const MOST_POINTS: u32 = 60;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: MeetingId,
    pub conversation_id: ConversationId,
    pub title: String,
    pub chair: AgentId,
    pub state: MeetingState,
    pub by_voice: bool,
    pub alone: bool,
    pub to_board: bool,
    pub every: Every,
    pub weekday: u8,
    /// `HH:MM`, empty when no hour was set.
    pub at: String,
    pub zone: String,
    #[serde(skip)]
    pub person_id: PersonId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_limit: Option<u32>,
    /// Turns given so far.
    pub turns: u32,
    /// A question to the person waits for their answer.
    pub asking: bool,
    pub bots: Vec<MeetingBot>,
    pub topics: Vec<MeetingTopic>,
    pub points: Vec<MeetingPoint>,
    /// Who asked to speak.
    pub hands: Vec<AgentId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker: Option<AgentId>,
    /// Put on the screen by the latest who showed something.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<Body>,
    /// Taken by a person of a meeting of people, not held by bots.
    pub noted: bool,
    /// What was said last to close it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The first and last messages of it, absent when nothing was said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_message: Option<MessageId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_message: Option<MessageId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<i64>,
    /// When the clock begins it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_at: Option<i64>,
    /// Another one ended in this conversation before.
    pub previous: bool,
    /// About how many requests it takes.
    pub requests: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingBot {
    pub agent_id: AgentId,
    /// It prepared what it is going to say.
    pub ready: bool,
    /// It did not answer in its turn, or was not ready in time.
    pub missed: bool,
    /// The first task of theirs that is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TopicState {
    Done,
    Now,
    Next,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingTopic {
    pub id: i64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub minutes: u32,
    pub state: TopicState,
    /// Of what was agreed the time before.
    pub recap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingPoint {
    pub id: String,
    pub kind: PointKind,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    /// The name of the person from outside it was given to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    pub topic: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// The switch of a task.
    pub kept: bool,
    pub confirmed: bool,
}

/// A topic as it is written.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TopicEdit {
    /// Absent for a new one.
    #[serde(default)]
    pub id: Option<i64>,
    pub title: String,
    #[serde(default)]
    pub agent_id: Option<AgentId>,
    pub minutes: u32,
}

/// What the person decides about a meeting, before it or while it goes on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeetingEdit {
    /// Who sits in it, the chair among them.
    pub bots: Vec<AgentId>,
    pub topics: Vec<TopicEdit>,
    pub to_board: bool,
    pub every: Every,
    pub weekday: u8,
    pub at: String,
    #[serde(default)]
    pub turn_limit: Option<u32>,
}

/// A topic of a meeting that is being made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTopic {
    pub title: String,
    pub agent_id: Option<AgentId>,
    pub minutes: u32,
    pub recap: bool,
}

/// A meeting about to be marked.
#[derive(Debug, Clone)]
pub struct NewMeeting {
    pub id: MeetingId,
    pub conversation_id: ConversationId,
    pub title: String,
    pub chair: AgentId,
    pub person_id: PersonId,
    pub bots: Vec<AgentId>,
    pub topics: Vec<NewTopic>,
    pub weekday: u8,
    pub zone: String,
}

/// How a meeting is begun.
#[derive(Debug, Clone)]
pub struct MeetingStart {
    pub id: MeetingId,
    /// Whose things its turns reach.
    pub person: PersonId,
    pub at: i64,
    /// Nobody is there to answer.
    pub alone: bool,
    pub by_voice: bool,
    /// The one after it, when it comes back: its id and what its first topic is called.
    pub next: (MeetingId, String),
}

/// What a bot noted in a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPoint {
    pub kind: PointKind,
    pub text: String,
    /// Whose it is, by name.
    pub whose: Option<String>,
    pub due: Option<String>,
    pub options: Vec<String>,
}

/// A task the person confirmed, to be put on the board with the id of its point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmed {
    pub id: String,
    pub text: String,
    /// The name of the bot that does it.
    pub agent: Option<String>,
    pub due: Option<String>,
}

impl Store {
    /// The meetings of a conversation: the one marked, the one going on and the latest ended.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn meetings(&self, id: ConversationId) -> Result<Vec<Meeting>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id FROM meetings WHERE conversation_id = ?1 AND state <> 'ended'
                UNION ALL SELECT id FROM (SELECT id FROM meetings
                    WHERE conversation_id = ?1 AND state = 'ended'
                    ORDER BY ended_at DESC LIMIT ?2)";
            let ids = connection
                .prepare_cached(sql)?
                .query_map(params![id, SHOWN_ENDED], |row| row.get::<_, MeetingId>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            ids.iter().map(|id| read(connection, id)).collect()
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such meeting.
    pub async fn meeting(&self, id: MeetingId) -> Result<Meeting, StoreError> {
        self.read(move |connection| read(connection, &id)).await
    }

    /// Marks a meeting. The conversation must have none marked yet.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation or bot, or one is already marked.
    pub async fn new_meeting(&self, new: NewMeeting) -> Result<(), StoreError> {
        let change = move |connection: &Connection| insert(connection, &new);
        self.writer.write(change).await
    }

    /// Changes a meeting that did not end.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting, or what is written cannot be.
    pub async fn edit_meeting(
        &self,
        id: MeetingId,
        edit: MeetingEdit,
        title: String,
        by: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            write_edit(connection, &id, &edit)?;
            // What is written now is asked by who wrote it.
            let sql = "UPDATE meetings SET title = ?2, person_id = ?3 WHERE id = ?1";
            connection.execute(sql, params![id, title, by])?;
            settle(connection, at)
        };
        self.writer.write(change).await
    }

    /// Ties a meeting that comes back to the routine that begins it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn bind_meeting(
        &self,
        id: MeetingId,
        routine: Option<RoutineId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE meetings SET routine_id = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, routine])?;
            let sql = "UPDATE routines SET conversation_id =
                (SELECT conversation_id FROM meetings WHERE id = ?1) WHERE id = ?2";
            connection.execute(sql, params![id, routine])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The routine that begins a meeting.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routine_of_meeting(&self, id: MeetingId) -> Result<Option<RoutineId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT routine_id FROM meetings WHERE id = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&id], |row| row.get(0))
                .optional()?
                .flatten())
        })
        .await
    }

    /// What a routine of a meeting begins: the one marked, if there is one now. `None` for a
    /// routine of no meeting.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn meeting_of_routine(
        &self,
        id: RoutineId,
    ) -> Result<Option<Option<MeetingId>>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT max(iif(state = 'planned', id, NULL)), count(*) FROM meetings
                WHERE routine_id = ?1";
            let (planned, bound): (Option<MeetingId>, u32) = connection
                .prepare_cached(sql)?
                .query_row([&id], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok((bound > 0).then_some(planned))
        })
        .await
    }

    /// Begins a meeting. Returns the turns of preparing still running, which have to be stopped:
    /// who is not ready is not waited for.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting, or one is already going on in the conversation.
    pub async fn start_meeting(&self, starting: MeetingStart) -> Result<Vec<TurnId>, StoreError> {
        let change = move |connection: &Connection| flow::start(connection, &starting);
        self.writer.write(change).await
    }

    /// Asks the chair to close it. With the record already asked for, it ends at once. Returns
    /// the answer that has to be stopped.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting going on.
    pub async fn wrap_up_meeting(&self, id: MeetingId, at: i64) -> Result<Vec<TurnId>, StoreError> {
        let change = move |connection: &Connection| flow::wrap_up(connection, &id, at);
        self.writer.write(change).await
    }

    /// Passes the turn on. Returns the answer that has to be stopped.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting going on.
    pub async fn pass_meeting(&self, id: MeetingId, at: i64) -> Result<Vec<TurnId>, StoreError> {
        let change = move |connection: &Connection| flow::pass(connection, &id, at);
        self.writer.write(change).await
    }

    /// The person said something, naming the bots listed, in the order they named them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn meeting_heard(
        &self,
        id: MeetingId,
        named: Vec<AgentId>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| flow::heard(connection, &id, &named, at);
        self.writer.write(change).await
    }

    /// The meeting going on in a conversation, and who sits in it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn going_meeting(
        &self,
        id: ConversationId,
    ) -> Result<Option<(MeetingId, Vec<AgentId>)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id FROM meetings WHERE conversation_id = ?1 AND state = 'going'";
            let found: Option<MeetingId> = connection
                .prepare_cached(sql)?
                .query_row([&id], |row| row.get(0))
                .optional()?;
            found
                .map(|meeting| Ok((meeting.clone(), seats(connection, &meeting)?)))
                .transpose()
        })
        .await
    }

    /// Whether somebody hears the meeting of a conversation as it goes. With nobody, what was
    /// said is not waited for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hear_meeting(
        &self,
        id: ConversationId,
        heard: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| flow::listen(connection, &id, heard, at);
        self.writer.write(change).await
    }

    /// Holds the next turn while what was said is still being heard, or lets it go.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hold_meeting(
        &self,
        id: ConversationId,
        held: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE meetings SET held = ?2
                WHERE conversation_id = ?1 AND state = 'going' AND by_voice";
            connection.execute(sql, params![id, held])?;
            settle(connection, at)
        };
        self.writer.write(change).await
    }

    /// The meeting and the part of a turn, when it is one of a meeting.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn meeting_turn(
        &self,
        turn: TurnId,
    ) -> Result<Option<(MeetingId, ConversationId, MeetingPart)>, StoreError> {
        self.read(move |connection| Ok(flow::of_turn(connection, turn)?))
            .await
    }

    /// Keeps what a bot noted: something decided, a task or a question for the person.
    ///
    /// # Errors
    ///
    /// Fails when the turn is of no meeting going on, there is no bot of that name in it, or
    /// with [`StoreError::NoRoom`].
    pub async fn note_point(&self, turn: TurnId, point: NewPoint) -> Result<(), StoreError> {
        let change = move |connection: &Connection| flow::note(connection, turn, &point);
        self.writer.write(change).await
    }

    /// A bot asks to speak of a topic of the agenda, numbered from 1, or of the current one.
    ///
    /// # Errors
    ///
    /// Fails when the turn is of no meeting, or there is no such topic.
    pub async fn raise_hand(&self, turn: TurnId, topic: Option<u32>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| flow::raise(connection, turn, topic);
        self.writer.write(change).await
    }

    /// Puts blocks on the screen of the meeting.
    ///
    /// # Errors
    ///
    /// Fails when the turn is of no meeting, or a block cannot be shown.
    pub async fn show_in_meeting(&self, turn: TurnId, blocks: Vec<Body>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| flow::show(connection, turn, &blocks);
        self.writer.write(change).await
    }

    /// Turns the switch of a task of a meeting.
    ///
    /// # Errors
    ///
    /// Fails when there is no such task.
    pub async fn keep_point(
        &self,
        id: MeetingId,
        point: String,
        kept: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE meeting_points SET kept = ?3
                WHERE meeting_id = ?1 AND id = ?2 AND kind = 'task' AND NOT confirmed";
            match connection.execute(sql, params![id, point, kept])? {
                0 => Err(StoreError::NotFound("task")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Claims the tasks switched on that were not confirmed yet. Each is given once.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn confirm_tasks(&self, id: MeetingId) -> Result<Vec<Confirmed>, StoreError> {
        let change = move |connection: &Connection| {
            // A task of a person from outside goes to the board under their name.
            let sql = "SELECT p.id, ifnull(who.name || ': ', '') || p.text, a.name, p.due
                FROM meeting_points p
                LEFT JOIN agents a ON a.id = p.agent_id
                LEFT JOIN people who ON who.id = p.person_id
                WHERE p.meeting_id = ?1 AND p.kind = 'task' AND p.kept AND NOT p.confirmed
                ORDER BY p.seq";
            let tasks = connection
                .prepare_cached(sql)?
                .query_map([&id], |row| {
                    Ok(Confirmed {
                        id: row.get(0)?,
                        text: row.get(1)?,
                        agent: row.get(2)?,
                        due: row.get(3)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let sql = "UPDATE meeting_points SET confirmed = 1
                WHERE meeting_id = ?1 AND kind = 'task' AND kept";
            connection.execute(sql, [&id])?;
            Ok(tasks)
        };
        self.writer.write(change).await
    }

    /// Gives back what could not be put on the board, to be confirmed again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn unconfirm_tasks(&self, points: Vec<String>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE meeting_points SET confirmed = 0 WHERE id = ?1";
            let mut update = connection.prepare_cached(sql)?;
            for point in &points {
                update.execute([point])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether a meeting left something only the person can settle, and says it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn meeting_needs(&self, id: MeetingId) -> Result<Vec<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT text FROM meeting_points WHERE meeting_id = ?1 AND kind = 'open'
                UNION ALL SELECT ap.target FROM approvals ap JOIN turns t ON t.id = ap.turn
                    WHERE t.meeting = ?1 AND ap.answer IS NULL";
            let needs = connection
                .prepare_cached(sql)?
                .query_map([&id], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            Ok(needs)
        })
        .await
    }

    /// Puts in line the preparing of the meetings whose hour comes within `ahead`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn prepare_meetings(&self, at: i64, ahead: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| flow::prepare(connection, at, ahead);
        self.writer.write(change).await
    }

    /// When the next preparing is due.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_preparing(&self, at: i64, ahead: i64) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT min(r.next_at) - ?2 FROM meetings m
                JOIN routines r ON r.id = m.routine_id
                WHERE m.state = 'planned' AND r.enabled AND r.next_at > ?1
                    AND m.prepared_for IS NOT r.next_at";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![at, ahead], |row| row.get(0))?)
        })
        .await
    }

    /// Ends what a server that stopped left heard by nobody.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn silence_meetings(&self, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE meetings SET by_voice = 0, held = 0", [])?;
            settle(connection, at)
        };
        self.writer.write(change).await
    }
}

/// Who sits in a meeting, in the order they sit.
fn seats(connection: &Connection, id: &MeetingId) -> rusqlite::Result<Vec<AgentId>> {
    let sql = "SELECT agent_id FROM meeting_bots WHERE meeting_id = ?1 ORDER BY position";
    connection
        .prepare_cached(sql)?
        .query_map([id], |row| row.get(0))?
        .collect()
}

fn insert(connection: &Connection, new: &NewMeeting) -> Result<(), StoreError> {
    let sql = "INSERT INTO meetings (id, conversation_id, title, chair, person_id, state,
            weekday, zone) VALUES (?1, ?2, ?3, ?4, ?5, 'planned', ?6, ?7)";
    connection.prepare_cached(sql)?.execute(params![
        new.id,
        new.conversation_id,
        new.title,
        new.chair,
        new.person_id,
        new.weekday,
        new.zone
    ])?;
    write_seats(connection, &new.id, &new.bots)?;
    let sql = "INSERT INTO meeting_topics (meeting_id, position, title, agent_id, minutes, recap)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
    let mut insert = connection.prepare_cached(sql)?;
    for (position, topic) in (0_i64..).zip(&new.topics) {
        insert.execute(params![
            new.id,
            position,
            topic.title,
            topic.agent_id,
            topic.minutes,
            topic.recap
        ])?;
    }
    Ok(())
}

/// Bots as the list a query reads.
fn ids(bots: &[AgentId]) -> String {
    written(&bots.iter().map(AgentId::as_str).collect::<Vec<_>>())
}

fn write_seats(
    connection: &Connection,
    id: &MeetingId,
    bots: &[AgentId],
) -> Result<(), StoreError> {
    let sql = "DELETE FROM meeting_bots WHERE meeting_id = ?1 AND agent_id NOT IN
        (SELECT value FROM json_each(?2))";
    connection.execute(sql, params![id, ids(bots)])?;
    let sql = "INSERT INTO meeting_bots (meeting_id, agent_id, position) VALUES (?1, ?2, ?3)
        ON CONFLICT DO UPDATE SET position = excluded.position";
    let mut insert = connection.prepare_cached(sql)?;
    for (position, bot) in (0_i64..).zip(bots) {
        insert.execute(params![id, bot, position])?;
    }
    Ok(())
}

fn write_edit(
    connection: &Connection,
    id: &MeetingId,
    edit: &MeetingEdit,
) -> Result<(), StoreError> {
    let sql = "SELECT chair FROM meetings WHERE id = ?1 AND state <> 'ended'";
    let chair: AgentId = connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))
        .optional()?
        .ok_or(StoreError::NotFound("meeting"))?;
    if !edit.bots.contains(&chair) {
        return Err(refused("the one that conducts stays in the meeting"));
    }
    let sql = "SELECT count(*) FROM participants WHERE conversation_id =
        (SELECT conversation_id FROM meetings WHERE id = ?1)
        AND agent_id IN (SELECT value FROM json_each(?2))";
    let seated: i64 = connection
        .prepare_cached(sql)?
        .query_row(params![id, ids(&edit.bots)], |row| row.get(0))?;
    if usize::try_from(seated) != Ok(edit.bots.len()) {
        return Err(refused(
            "only bots of the group, each once, sit in its meeting",
        ));
    }
    if edit.topics.is_empty() || edit.topics.len() > MOST_TOPICS {
        return Err(refused("the agenda has 1 to 20 topics"));
    }
    let sql = "UPDATE meetings SET to_board = ?2, every = ?3, weekday = ?4, at_hour = ?5,
        turn_limit = ?6 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute(params![
        id,
        edit.to_board,
        edit.every,
        edit.weekday,
        edit.at,
        edit.turn_limit
    ])?;
    write_seats(connection, id, &edit.bots)?;
    let kept: Vec<i64> = edit.topics.iter().filter_map(|topic| topic.id).collect();
    let sql = "DELETE FROM meeting_topics WHERE meeting_id = ?1 AND id NOT IN
        (SELECT value FROM json_each(?2))";
    connection.execute(sql, params![id, written(&kept)])?;
    for (position, topic) in (0_i64..).zip(&edit.topics) {
        let title = topic.title.trim();
        if title.is_empty() || title.chars().count() > 120 || !(1..=120).contains(&topic.minutes) {
            return Err(refused("each topic has a short title and 1 to 120 minutes"));
        }
        let changed = match topic.id {
            Some(topic_id) => {
                let sql = "UPDATE meeting_topics SET position = ?3, title = ?4, agent_id = ?5,
                    minutes = ?6 WHERE meeting_id = ?1 AND id = ?2";
                connection.prepare_cached(sql)?.execute(params![
                    id,
                    topic_id,
                    position,
                    title,
                    topic.agent_id,
                    topic.minutes
                ])?
            }
            None => 0,
        };
        if changed == 0 {
            let sql = "INSERT INTO meeting_topics (meeting_id, position, title, agent_id, minutes)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.prepare_cached(sql)?.execute(params![
                id,
                position,
                title,
                topic.agent_id,
                topic.minutes
            ])?;
        }
    }
    Ok(())
}

fn refused(why: &str) -> StoreError {
    StoreError::Refused(why.to_owned())
}

/// The message a row of a meeting points to, the first after `after` or the last up to `up_to`.
fn edge(
    connection: &Connection,
    conversation_id: &ConversationId,
    after: i64,
    up_to: i64,
    newest: bool,
) -> rusqlite::Result<Option<MessageId>> {
    let order = if newest { "DESC" } else { "ASC" };
    let sql = format!(
        "SELECT id FROM messages WHERE conversation_id = ?1 AND seq > ?2 AND seq <= ?3
            ORDER BY seq {order} LIMIT 1"
    );
    connection
        .prepare_cached(&sql)?
        .query_row(params![conversation_id, after, up_to], |row| row.get(0))
        .optional()
}

fn read(connection: &Connection, id: &MeetingId) -> Result<Meeting, StoreError> {
    let sql = "SELECT m.id, m.conversation_id, m.title, m.chair, m.state, m.by_voice, m.alone,
            m.to_board, m.every, m.weekday, m.at_hour, m.turn_limit, m.turns, m.asking, m.shown,
            m.first_message, m.last_message, m.started_at, m.ended_at,
            (SELECT next_at FROM routines r WHERE r.id = m.routine_id AND r.enabled),
            EXISTS (SELECT 1 FROM meetings p WHERE p.conversation_id = m.conversation_id
                AND p.state = 'ended' AND p.id <> m.id AND p.noted IS NULL),
            (SELECT t.agent_id FROM turns t WHERE t.meeting = m.id AND t.meeting_part <> 'prepare'
                AND t.state IN ('queued', 'running')),
            ifnull(m.noted, (SELECT msg.text FROM turns t JOIN messages msg ON msg.seq = t.answer
                WHERE t.meeting = m.id AND t.meeting_part = 'close' AND t.state = 'done'
                ORDER BY t.id DESC LIMIT 1)),
            m.routine_id IS NOT NULL, m.zone, m.person_id, m.noted IS NOT NULL
        FROM meetings m WHERE m.id = ?1";
    let found = connection
        .prepare_cached(sql)?
        .query_row([id], |row| read_row(connection, row))
        .optional()?;
    found.ok_or(StoreError::NotFound("meeting"))
}

fn read_row(connection: &Connection, row: &Row<'_>) -> rusqlite::Result<Meeting> {
    let id: MeetingId = row.get(0)?;
    let conversation_id: ConversationId = row.get(1)?;
    let state: MeetingState = row.get(4)?;
    let every: Every = row.get(8)?;
    let first: Option<i64> = row.get(15)?;
    let last: Option<i64> = row.get(16)?;
    let bound: bool = row.get(23)?;
    let bots = read_bots(connection, &id)?;
    let topics = read_topics(connection, &id, state)?;
    let range = first.map(|after| (after, last.unwrap_or(i64::MAX)));
    let message = |newest| match range {
        Some((after, up_to)) => edge(connection, &conversation_id, after, up_to, newest),
        None => Ok(None),
    };
    let first_message = message(false)?;
    let last_message = message(true)?;
    let owners = topics
        .iter()
        .filter_map(|topic| topic.agent_id.as_ref())
        .collect::<std::collections::HashSet<_>>()
        .len();
    // A turn to open each topic, one to close, and one to prepare for each who has a topic when
    // it begins by the clock.
    let requests = topics.len() + 1 + if bound { owners } else { 0 };
    let shown: Option<Vec<Body>> = json(row, 14)?;
    Ok(Meeting {
        points: read_points(connection, &id)?,
        hands: read_hands(connection, &id)?,
        id,
        conversation_id,
        title: row.get(2)?,
        chair: row.get(3)?,
        state,
        by_voice: row.get(5)?,
        alone: row.get(6)?,
        to_board: row.get(7)?,
        // One whose routine was removed comes back no more.
        every: if bound { every } else { Every::Once },
        weekday: row.get(9)?,
        at: row.get(10)?,
        zone: row.get(24)?,
        person_id: row.get(25)?,
        turn_limit: row.get(11)?,
        turns: row.get(12)?,
        asking: row.get(13)?,
        bots,
        topics,
        speaker: row.get(21)?,
        shown: shown.unwrap_or_default(),
        noted: row.get(26)?,
        summary: row.get(22)?,
        first_message,
        last_message,
        started_at: row.get(17)?,
        ended_at: row.get(18)?,
        next_at: row.get(19)?,
        previous: row.get(20)?,
        requests: u32::try_from(requests).unwrap_or(u32::MAX),
    })
}

fn read_bots(connection: &Connection, id: &MeetingId) -> rusqlite::Result<Vec<MeetingBot>> {
    let sql = format!(
        "SELECT b.agent_id, b.notes IS NOT NULL, b.missed,
            (SELECT i.title FROM items i WHERE i.kind = 'task' AND i.agent_id = b.agent_id
                AND i.done_at IS NULL AND {TOLD} ORDER BY i.seq LIMIT 1)
        FROM meeting_bots b JOIN meetings m ON m.id = b.meeting_id
        JOIN conversations c ON c.id = m.conversation_id
        WHERE b.meeting_id = ?1 ORDER BY b.position"
    );
    connection
        .prepare_cached(&sql)?
        .query_map([id], |row| {
            Ok(MeetingBot {
                agent_id: row.get(0)?,
                ready: row.get(1)?,
                missed: row.get(2)?,
                task: row.get(3)?,
            })
        })?
        .collect()
}

fn read_topics(
    connection: &Connection,
    id: &MeetingId,
    state: MeetingState,
) -> rusqlite::Result<Vec<MeetingTopic>> {
    let sql = "SELECT id, title, agent_id, minutes, done, recap FROM meeting_topics
        WHERE meeting_id = ?1 ORDER BY position, id";
    let mut current = state == MeetingState::Going;
    connection
        .prepare_cached(sql)?
        .query_map([id], |row| {
            let done: bool = row.get(4)?;
            let topic = if done {
                TopicState::Done
            } else if std::mem::take(&mut current) {
                TopicState::Now
            } else {
                TopicState::Next
            };
            Ok(MeetingTopic {
                id: row.get(0)?,
                title: row.get(1)?,
                agent_id: row.get(2)?,
                minutes: row.get(3)?,
                state: topic,
                recap: row.get(5)?,
            })
        })?
        .collect()
}

fn read_points(connection: &Connection, id: &MeetingId) -> rusqlite::Result<Vec<MeetingPoint>> {
    let sql = "SELECT id, kind, text, agent_id, due, topic, options, kept, confirmed,
            (SELECT name FROM people WHERE people.id = person_id)
        FROM meeting_points WHERE meeting_id = ?1 ORDER BY seq LIMIT ?2";
    connection
        .prepare_cached(sql)?
        .query_map(params![id, MOST_POINTS], |row| {
            Ok(MeetingPoint {
                id: row.get(0)?,
                kind: row.get(1)?,
                text: row.get(2)?,
                agent_id: row.get(3)?,
                due: row.get(4)?,
                topic: row.get(5)?,
                options: json(row, 6)?.unwrap_or_default(),
                kept: row.get(7)?,
                confirmed: row.get(8)?,
                person: row.get(9)?,
            })
        })?
        .collect()
}

fn read_hands(connection: &Connection, id: &MeetingId) -> rusqlite::Result<Vec<AgentId>> {
    let sql = "SELECT agent_id FROM meeting_hands WHERE meeting_id = ?1
        GROUP BY agent_id ORDER BY min(seq)";
    connection
        .prepare_cached(sql)?
        .query_map([id], |row| row.get(0))?
        .collect()
}
