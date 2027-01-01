//! Automations: when something happens, bots act.
//!
//! An event is noted as a pending run by the very change that causes it, only when some automation
//! listens for it, and fired afterwards as the run of a flow. A run carries the automations that
//! led to it, so that none ever wakes itself, not even through another.

mod events;
mod gathering;
mod past;
mod run_entries;

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    AgentId, AskBefore, Attachment, AutomationId, AutomationState, ConversationId, FailureKind,
    FlowId, FlowRunId, FlowStep, Gather, Guard, Item, NewMessage, OffReason, Period, PersonId,
    ProjectId, RoutineId, Sealed, Store, StoreError, TurnId, TurnState, attachments,
    binned::{self, Gone},
    conversations::{author, insert, receive},
    flows::{OnFail, Opening, PathStep, open_run},
    items::{json, written},
    proposals::MOST_WAITING,
    routines::sealed_address,
    unkept,
};
pub(crate) use events::{note_meeting, note_spent, note_watch};
pub use gathering::{Expecting, Gathering};
pub use past::{PastEntry, PastVerdict, Tally};
pub use run_entries::{RunBack, RunEntry, RunSpan};

/// The events there are. Their names are kept in the database.
pub const ITEM_MADE: &str = "item_made";
pub const ITEM_DONE: &str = "item_done";
pub const ITEM_DUE: &str = "item_due";
pub const ITEM_LATE: &str = "item_late";
pub const FILE_ARRIVED: &str = "file_arrived";
pub const BOT_DONE: &str = "bot_done";
pub const BOT_FAILED: &str = "bot_failed";
pub const BOT_WAITS: &str = "bot_waits";
/// A conversation in which nothing was said for a while, after the person said something.
pub const QUIET: &str = "quiet";
pub const CALLED: &str = "call";
pub const TELEGRAM: &str = "telegram";
pub const EVENT_SOON: &str = "event_soon";
pub const MAIL_ARRIVED: &str = "mail_arrived";
/// Of an e-mail: what an automation asks for is a part of these, not the whole.
pub const MAIL_FROM: &str = "from";
pub const MAIL_SUBJECT: &str = "subject";
pub const EVENT_CHANGED: &str = "event_changed";
pub const PAGE_CHANGED: &str = "page_changed";
pub const PRICE_UNDER: &str = "price_under";
pub const SPENT_OVER: &str = "spent_over";
pub const MEETING_ENDED: &str = "meeting_ended";
/// The person arrived at or left a place they marked.
pub const PLACE_CROSSED: &str = "place";

/// A notice of an app of the phone that the person picked.
pub const NOTICE_ARRIVED: &str = "notice_arrived";
/// Of a notice: a part of the name of its app, and words that it has to say.
pub const NOTICE_APP: &str = "app";
pub const NOTICE_WORDS: &str = "words";
/// The fields that are compared as numbers, each with what the event carries it in.
pub const UNDER: &str = "under";
pub const OVER: &str = "over";

/// The field that says how long after, which no event carries.
pub const AFTER: &str = "after";
/// The field that says how long before, which no event carries.
pub const BEFORE: &str = "before";
/// Events kept nowhere but in the log, which a look at the past reads.
const ONLY_LOGGED: [&str; 6] = [
    CALLED,
    TELEGRAM,
    EVENT_CHANGED,
    PAGE_CHANGED,
    PRICE_UNDER,
    PLACE_CROSSED,
];
/// Runs of one automation in an hour, after which it turns itself off.
pub const HOURLY: u32 = 20;
const HOUR: i64 = 60 * 60 * 1000;
/// How long the runs are kept.
const KEPT: i64 = 90 * 24 * HOUR;
/// Runs shown of each automation.
const SHOWN: u32 = 20;
/// Characters of a text an event carries.
const LONGEST_VALUE: usize = 4_000;

/// What has to be so for anything to be done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Condition {
    /// Judged by the first bot, in the turn that would do the work.
    Sentence { text: String },
    /// Decided here, and costs nothing.
    Compare {
        field: String,
        op: Compared,
        value: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Compared {
    Is,
    Has,
    Over,
    Under,
}

/// The day by which something has to happen, for an automation that tells of what did not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Missing {
    /// A week or a month.
    pub every: Period,
    /// Of a week, 1 is Monday. A day past the end of a month is its last.
    pub day: u8,
    /// The end of the day when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hour: Option<u8>,
}

/// What the person decides about an automation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationPlan {
    pub id: AutomationId,
    pub name: String,
    pub event: String,
    /// What the event must carry, by name.
    #[serde(default)]
    pub with: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_if: Option<Condition>,
    /// With this, the run is for what did not happen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<Missing>,
    /// What comes is waited for and done once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gather: Option<Gather>,
    pub steps: Vec<FlowStep>,
    pub ask: AskBefore,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Automation {
    #[serde(flatten)]
    pub plan: AutomationPlan,
    pub project_id: ProjectId,
    #[serde(skip)]
    pub person_id: PersonId,
    /// A bot proposed it and it waits to be turned on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
    /// The name of the routine that turns off when this one is turned on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<OffReason>,
    /// Where it was proposed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    /// How many times it ran.
    pub times: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_at: Option<i64>,
    /// The latest first.
    pub runs: Vec<AutomationRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRun {
    pub seq: i64,
    pub at: i64,
    pub state: AutomationState,
    /// Absent for one that was not so, and once its conversation is removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    /// Why one that failed did.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "told")]
    pub reason: Option<FailureKind>,
    /// When the person took it back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undone_at: Option<i64>,
}

fn told<S: serde::Serializer>(reason: &Option<FailureKind>, to: S) -> Result<S::Ok, S::Error> {
    reason.map(FailureKind::told).serialize(to)
}

/// Something that happened.
#[derive(Debug, Clone, Copy)]
pub struct Happening<'a> {
    pub event: &'a str,
    /// The only person it reaches. `None`: everybody's. Empty: nobody's.
    pub owner: Option<&'a str>,
    /// Where it came from, which tells what led to it.
    pub conversation: Option<&'a ConversationId>,
    /// Tells it from the others, when it must fire only once.
    pub key: Option<&'a str>,
}

/// An event noted and not yet fired.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub seq: i64,
    pub automation: Automation,
    pub data: Map<String, Value>,
}

/// A run about to begin: of an event noted, or a test of a plan.
#[derive(Debug, Clone)]
pub struct Opened {
    pub project_id: ProjectId,
    pub person_id: PersonId,
    pub plan: AutomationPlan,
    pub conversation_id: ConversationId,
    pub message: NewMessage,
    /// The files the events are about, for the bot to have them.
    pub attachments: Vec<Attachment>,
    /// The other events this same run is of.
    pub joined: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken {
    /// It began, with these in the conversation.
    Started(Vec<AgentId>),
    /// It was fired or turned off meanwhile.
    Gone,
    /// It ran too many times in an hour, and is now off.
    TooOften,
}

/// An automation that listens for the events of a calendar that are about to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    pub id: AutomationId,
    pub person_id: PersonId,
    pub with: BTreeMap<String, String>,
    pub since: i64,
}

/// A thing that has a time, and an automation that listens for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Timed {
    pub id: AutomationId,
    pub event: String,
    pub with: BTreeMap<String, String>,
    pub since: i64,
    pub item: Item,
}

struct Listener {
    id: AutomationId,
    person_id: String,
    event: String,
    with: BTreeMap<String, String>,
    only_if: Option<Condition>,
    /// It is told of what did not happen, never of what did.
    awaits: bool,
}

/// What an event about a thing carries: its texts and numbers, never what is sealed.
#[must_use]
pub fn item_data(item: &Item) -> Map<String, Value> {
    let mut data: Map<_, _> = item
        .data
        .iter()
        .filter(|(_, value)| value.is_string() || value.is_number() || value.is_boolean())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let own = [
        ("item", item.id.to_string()),
        ("kind", item.kind.clone()),
        ("title", item.title.clone()),
        ("list", item.list.clone()),
        ("text", item.text.clone()),
        ("date", item.day.clone().unwrap_or_default()),
    ];
    for (name, value) in own {
        if !value.is_empty() {
            data.insert(name.to_owned(), Value::String(cut(&value)));
        }
    }
    data
}

fn cut(text: &str) -> String {
    text.chars().take(LONGEST_VALUE).collect()
}

impl Store {
    /// The automations of a person, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn automations(&self, person: PersonId) -> Result<Vec<Automation>, StoreError> {
        self.read(move |connection| {
            let filter = "person_id = ?1 ORDER BY created_at, id";
            Ok(select(connection, filter, [person])?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such automation.
    pub async fn automation(&self, id: AutomationId) -> Result<Automation, StoreError> {
        self.read(move |connection| one(connection, &id)).await
    }

    /// Creates an automation of a person, or changes one of theirs. With `proposed_in`, a bot
    /// proposes it there, and it stays off.
    ///
    /// # Errors
    ///
    /// Fails when it is of someone else, with [`StoreError::NoRoom`] when too many proposals
    /// already wait, or when the database cannot be written.
    pub async fn save_automation(
        &self,
        plan: AutomationPlan,
        project_id: ProjectId,
        person: PersonId,
        proposed_in: Option<ConversationId>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            write_automation(
                connection,
                &plan,
                &project_id,
                &person,
                proposed_in.as_ref(),
                at,
            )
        };
        self.writer.write(change).await
    }

    /// A bot proposes a new automation in a conversation, to take the place of the routine
    /// `replaces`. `false`, and nothing kept, when that very proposal already waits for them.
    ///
    /// # Errors
    ///
    /// As [`Store::save_automation`].
    pub async fn propose_automation(
        &self,
        plan: AutomationPlan,
        project_id: ProjectId,
        person: PersonId,
        conversation: ConversationId,
        replaces: Option<RoutineId>,
        at: i64,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM automations WHERE person_id = ?1 AND proposed
                AND project_id = ?2 AND name = ?3 AND event = ?4 AND fields = ?5 AND only_if IS ?6
                AND steps = ?7 AND ask = ?8 AND replaces IS ?9)";
            let same = params![
                person,
                project_id,
                plan.name,
                plan.event,
                written(&plan.with),
                plan.only_if.as_ref().map(written),
                written(&plan.steps),
                plan.ask,
                replaces
            ];
            if connection.query_row(sql, same, |row| row.get(0))? {
                return Ok(false);
            }
            write_automation(
                connection,
                &plan,
                &project_id,
                &person,
                Some(&conversation),
                at,
            )?;
            let sql = "UPDATE automations SET replaces = ?2 WHERE id = ?1";
            connection.execute(sql, params![plan.id, replaces])?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Turns an automation of a person on or off. Turning on is how a proposal is accepted.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such automation.
    pub async fn set_automation(
        &self,
        person: PersonId,
        id: AutomationId,
        on: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE automations SET since = iif(?3 AND NOT enabled, ?4, since),
                    enabled = ?3, proposed = 0, off_reason = NULL
                WHERE id = ?2 AND person_id = ?1";
            owned(connection.execute(sql, params![person, id, on, at])?)?;
            if !on {
                forget_pending(connection, &id)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Removes an automation of a person with its history. What is running goes on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_automation(
        &self,
        person: PersonId,
        id: AutomationId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            binned::keeping(connection, Gone::Automation(&id), &person, |connection| {
                let sql = "DELETE FROM automations WHERE id = ?2 AND person_id = ?1";
                connection.execute(sql, params![person, id])?;
                Ok(())
            })
        };
        self.writer.write(change).await
    }

    /// Turns an automation off for a reason, and lets go what it was about to do.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn turn_off_automation(
        &self,
        id: AutomationId,
        reason: OffReason,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| Ok(turn_off(connection, &id, reason)?);
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such automation.
    pub async fn set_automation_secret(
        &self,
        person: PersonId,
        id: AutomationId,
        secret: Sealed,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE automations SET secret_nonce = ?3, secret = ?4
                WHERE id = ?2 AND person_id = ?1";
            let changed =
                connection.execute(sql, params![person, id, secret.nonce, secret.value])?;
            owned(changed)
        };
        self.writer.write(change).await
    }

    /// Absent when there is no such automation, or it has no address yet.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn automation_secret(&self, id: AutomationId) -> Result<Option<Sealed>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT secret_nonce, secret FROM automations
                WHERE id = ?1 AND secret IS NOT NULL";
            Ok(sealed_address(connection, sql, id)?)
        })
        .await
    }

    /// Notes an event for every automation that listens for it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_event(
        &self,
        event: &'static str,
        owner: PersonId,
        key: String,
        data: Map<String, Value>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let happening = Happening {
                event,
                owner: Some(owner.as_str()),
                conversation: None,
                key: Some(&key),
            };
            note(connection, &happening, at, |_| Ok(Some(data)))
        };
        self.writer.write(change).await
    }

    /// Notes an event for one automation, when it is on and listens for this.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_for(
        &self,
        id: AutomationId,
        conversation: Option<ConversationId>,
        key: Option<String>,
        data: Map<String, Value>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let filter = "id = ?1 AND enabled";
            for listener in listeners(connection, filter, [&id])? {
                let happening = Happening {
                    event: "",
                    owner: None,
                    conversation: conversation.as_ref(),
                    key: key.as_deref(),
                };
                if listener.event == CALLED {
                    let called = Happening {
                        event: CALLED,
                        owner: Some(&listener.person_id),
                        ..happening
                    };
                    events::log(connection, &called, Some(&listener.id), &data, at)?;
                }
                offer(connection, &listener, &happening, &data, at)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes each request that has waited for as long as some automation says.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_waits(&self, at: i64) -> Result<(), StoreError> {
        // Without one that listens, the writer is never bothered.
        if self.next_wait(i64::MIN).await?.is_none_or(|next| next > at) {
            return Ok(());
        }
        let change = move |connection: &Connection| {
            let sql = format!(
                "SELECT a.id, p.id, p.conversation_id, g.id, g.name, p.target {WAITING}
                    AND p.asked_at + {PATIENCE} <= ?1"
            );
            let waiting = connection
                .prepare_cached(&sql)?
                .query_map([at], |row| {
                    Ok((
                        row.get::<_, AutomationId>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, ConversationId>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for (id, approval, conversation, bot, name, target) in waiting {
                let data = bot_data(bot, name, &target);
                for listener in listeners(connection, "id = ?1", [&id])? {
                    let happening = Happening {
                        event: BOT_WAITS,
                        owner: None,
                        conversation: Some(&conversation),
                        key: Some(&approval),
                    };
                    offer(connection, &listener, &happening, &data, at)?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The first time after `after` at which a request has waited long enough for an automation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_wait(&self, after: i64) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT min(p.asked_at + {PATIENCE}) {WAITING} AND p.asked_at + {PATIENCE} > ?1"
            );
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([after], |row| row.get(0))?)
        })
        .await
    }

    /// The things with a date that some automation listens for, the earliest first, but for those
    /// it was already told of.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn timed_items(&self) -> Result<Vec<Timed>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT a.id, a.event, a.fields, a.since, i.id
                FROM automations a JOIN items i ON (i.owner IS NULL OR i.owner = a.person_id)
                WHERE a.enabled AND a.event IN ('item_due', 'item_late') AND i.done_at IS NULL
                    AND i.day >= date(a.since / 1000, 'unixepoch', '-2 days')
                    AND i.kind = ifnull(json_extract(a.fields, '$.kind'), i.kind)
                    AND lower(i.list) = lower(ifnull(json_extract(a.fields, '$.list'), i.list))
                    AND NOT EXISTS (SELECT 1 FROM automation_runs r WHERE r.automation = a.id
                        AND r.key = i.id || ':' || ifnull(i.due_at, i.day))
                ORDER BY i.day, i.due_at LIMIT 500";
            let found = connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        json(row, 2)?,
                        row.get(3)?,
                        row.get::<_, crate::ItemId>(4)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            found
                .into_iter()
                .map(|(id, event, with, since, item)| {
                    Ok(Timed {
                        id,
                        event,
                        with: with.unwrap_or_default(),
                        since,
                        item: crate::items::any(connection, &item)?,
                    })
                })
                .collect()
        })
        .await
    }

    /// The automations that are on and wait for an event to be about to start.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn awaiting_events(&self) -> Result<Vec<Listening>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, person_id, fields, since FROM automations
                WHERE enabled AND event = 'event_soon'";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(Listening {
                        id: row.get(0)?,
                        person_id: row.get(1)?,
                        with: json(row, 2)?.unwrap_or_default(),
                        since: row.get(3)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Whether anything noted waits to be dealt with, and whether some automation is set off by
    /// time. In one look, which is all the clock pays when there is no automation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn automation_clock(&self) -> Result<(bool, bool), StoreError> {
        self.read(|connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM automation_runs r JOIN automations a
                        ON a.id = r.automation WHERE r.state = 'pending' AND a.gather IS NULL)
                    OR EXISTS (SELECT 1 FROM automation_runs
                        WHERE state = 'skipped' AND conversation_id IS NOT NULL),
                EXISTS (SELECT 1 FROM automations
                    WHERE enabled
                        AND (event IN ('item_due', 'item_late', 'bot_waits', 'event_soon', 'quiet')
                            OR missing IS NOT NULL OR gather IS NOT NULL))
                    OR EXISTS (SELECT 1 FROM places WHERE crossing_since IS NOT NULL)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))?)
        })
        .await
    }

    /// The events noted and not yet fired, the oldest first, but those that wait to be gathered.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn pending_events(&self) -> Result<Vec<Pending>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT r.seq, r.automation, r.data FROM automation_runs r
                JOIN automations a ON a.id = r.automation
                WHERE r.state = 'pending' AND a.gather IS NULL ORDER BY r.seq LIMIT 100";
            pending(connection, sql, [])
        })
        .await
    }

    /// The conversations opened for what turned out not to be so, to be removed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skipped_conversations(&self) -> Result<Vec<ConversationId>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT conversation_id FROM automation_runs
                WHERE state = 'skipped' AND conversation_id IS NOT NULL";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([], |row| row.get(0))?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Fires an event noted: the conversation, its message and the run, all or nothing, so that it
    /// happens once. One that ran too often turns itself off instead.
    ///
    /// # Errors
    ///
    /// Fails when a bot of a step was removed, or the database cannot be written.
    pub async fn fire_automation(&self, seq: i64, opened: Opened) -> Result<Taken, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM automation_runs r JOIN automations a
                ON a.id = r.automation WHERE r.seq = ?1 AND r.state = 'pending' AND a.enabled)";
            if !connection.query_row(sql, [seq], |row| row.get::<_, bool>(0))? {
                // Left pending, one that was turned off would keep the clock from ever resting.
                let sql = "DELETE FROM automation_runs WHERE seq = ?1 AND state = 'pending'";
                connection.execute(sql, [seq])?;
                return Ok(Taken::Gone);
            }
            let id = &opened.plan.id;
            let at = opened.message.at;
            let sql = "SELECT count(*) FROM automation_runs
                WHERE automation = ?1 AND state NOT IN ('pending', 'joined') AND at > ?2";
            let ran: u32 = connection.query_row(sql, params![id, at - HOUR], |row| row.get(0))?;
            if ran >= HOURLY {
                turn_off(connection, id, OffReason::Often)?;
                return Ok(Taken::TooOften);
            }
            let guard = match opened.plan.ask {
                AskBefore::Always => Guard::All,
                AskBefore::Outside | AskBefore::Never => Guard::Leaving,
            };
            let (run_id, team) = open(connection, &opened, guard)?;
            let sql = "UPDATE automation_runs SET state = 'running', at = ?2,
                    conversation_id = ?3, message = ?4, run = ?5
                WHERE seq = ?1";
            connection.execute(
                sql,
                params![seq, at, opened.conversation_id, opened.message.id, run_id],
            )?;
            gathering::join(connection, seq, &opened.joined)?;
            let sql = "UPDATE automations SET times = times + 1, last_at = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, at])?;
            let sql = "DELETE FROM automation_runs WHERE at < ?1 AND state <> 'pending'";
            connection.prepare_cached(sql)?.execute([at - KEPT])?;
            Ok(Taken::Started(team))
        };
        self.writer.write(change).await
    }

    /// Gives up an event that could not be fired, so that it is not tried for ever.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn fail_event(&self, seq: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE automation_runs SET state = ?2 WHERE seq = ?1 AND state = 'pending'";
            connection.execute(sql, params![seq, AutomationState::Failed])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Starts a run that can only read and says what it would do. It is kept in no history.
    ///
    /// # Errors
    ///
    /// Fails when a bot of a step was removed, or the database cannot be written.
    pub async fn test_automation(&self, opened: Opened) -> Result<Vec<AgentId>, StoreError> {
        let change = move |connection: &Connection| Ok(open(connection, &opened, Guard::Test)?.1);
        self.writer.write(change).await
    }

    /// What the last event of this kind that reached a person carried.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn last_event(
        &self,
        person: PersonId,
        event: String,
    ) -> Result<Option<Map<String, Value>>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT r.data FROM automation_runs r JOIN automations a
                ON a.id = r.automation WHERE a.person_id = ?1 AND a.event = ?2
                ORDER BY r.seq DESC LIMIT 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![person, event], |row| json(row, 0))
                .optional()?
                .flatten())
        })
        .await
    }
}

/// The requests that wait, each with an automation that listens and was not yet told of it.
const WAITING: &str = "FROM automations a
    JOIN approvals p ON p.answer IS NULL AND p.asked_at >= a.since
    JOIN turns t ON t.id = p.turn AND t.asker = a.person_id
    JOIN agents g ON g.id = p.agent_id
    WHERE a.enabled AND a.event = 'bot_waits' AND NOT EXISTS (SELECT 1 FROM automation_runs r
        WHERE r.automation = a.id AND r.key = p.id)
        AND g.id = ifnull(json_extract(a.fields, '$.bot'), g.id)";
/// Milliseconds an automation gives a request, 30 minutes when it does not say.
const PATIENCE: &str = "CAST(ifnull(json_extract(a.fields, '$.after'), 30) AS INTEGER) * 60000";

/// Notes an event, in the change that causes it, for every automation that listens for it. `data`
/// is read only when one does, and says `None` when this is not worth telling.
pub(crate) fn note(
    connection: &Connection,
    happening: &Happening<'_>,
    at: i64,
    data: impl FnOnce(&Connection) -> Result<Option<Map<String, Value>>, StoreError>,
) -> Result<(), StoreError> {
    let filter = "event = ?1 AND enabled";
    let listening = listeners(connection, filter, [happening.event])?;
    if listening.is_empty() {
        return Ok(());
    }
    let Some(data) = data(connection)? else {
        return Ok(());
    };
    if ONLY_LOGGED.contains(&happening.event) {
        events::log(connection, happening, None, &data, at)?;
    }
    for listener in listening {
        offer(connection, &listener, happening, &data, at)?;
    }
    Ok(())
}

/// Notes the end of a turn: of a teammate asked for, of a step between others, of a test and of
/// what was not so, nobody is told.
pub(crate) fn note_end(
    connection: &Connection,
    turn: TurnId,
    state: TurnState,
    asker: &str,
    text: &str,
    at: i64,
) -> Result<(), StoreError> {
    let event = match state {
        TurnState::Done => BOT_DONE,
        TurnState::Failed => BOT_FAILED,
        _ => return Ok(()),
    };
    let sql = "SELECT t.conversation_id, g.id, g.name FROM turns t
        JOIN agents g ON g.id = t.agent_id WHERE t.id = ?1 AND t.asked = 0
            AND NOT EXISTS (SELECT 1 FROM flow_runs f WHERE f.id = t.run AND (f.guard = 'test'
                OR ?2 = 'done' AND EXISTS (SELECT 1 FROM flow_run_steps s
                    WHERE s.run_id = f.id AND s.position = t.run_step AND s.ways <> '[]')))
            AND NOT EXISTS (SELECT 1 FROM automation_runs r
                WHERE r.run = t.run AND r.state = 'skipped')";
    // Only read when some automation listens.
    let found = || {
        connection
            .query_row(sql, params![turn.0, state], |row| {
                Ok((
                    row.get::<_, ConversationId>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .optional()
    };
    let filter = "event = ?1 AND enabled";
    let listening = listeners(connection, filter, [event])?;
    if listening.is_empty() {
        return Ok(());
    }
    let Some((conversation, bot, name)) = found()? else {
        return Ok(());
    };
    let data = bot_data(bot, name, text);
    let happening = Happening {
        event,
        owner: Some(asker),
        conversation: Some(&conversation),
        key: None,
    };
    for listener in listening {
        offer(connection, &listener, &happening, &data, at)?;
    }
    Ok(())
}

fn bot_data(bot: String, name: String, text: &str) -> Map<String, Value> {
    [("bot", bot), ("name", name), ("text", cut(text))]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), Value::String(value)))
        .collect()
}

fn listeners(
    connection: &Connection,
    filter: &str,
    values: impl rusqlite::Params,
) -> rusqlite::Result<Vec<Listener>> {
    let sql = format!(
        "SELECT id, person_id, fields, only_if, event, missing IS NOT NULL
        FROM automations WHERE {filter}"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(values, |row| {
            Ok(Listener {
                id: row.get(0)?,
                person_id: row.get(1)?,
                with: json(row, 2)?.unwrap_or_default(),
                only_if: json(row, 3)?,
                event: row.get(4)?,
                awaits: row.get(5)?,
            })
        })?
        .collect()
}

/// Notes the event for one that listens, unless it is not for it or it led to it.
fn offer(
    connection: &Connection,
    listener: &Listener,
    happening: &Happening<'_>,
    data: &Map<String, Value>,
    at: i64,
) -> rusqlite::Result<()> {
    let others = happening
        .owner
        .is_some_and(|owner| owner != listener.person_id);
    if listener.awaits
        || others
        || !carries(data, &listener.with)
        || !holds(data, listener.only_if.as_ref())
    {
        return Ok(());
    }
    // Nothing of a conversation that keeps nothing leaves it.
    if let Some(conversation) = happening.conversation
        && unkept::is_unkept(connection, conversation)?
    {
        return Ok(());
    }
    let mut chain = match happening.conversation {
        Some(conversation) => chain_of(connection, conversation)?,
        None => Vec::new(),
    };
    let id = listener.id.to_string();
    if chain.contains(&id) {
        return Ok(());
    }
    chain.push(id);
    let sql = "INSERT OR IGNORE INTO automation_runs (automation, at, state, data, chain, key)
        VALUES (?1, ?2, 'pending', ?3, ?4, ?5)";
    connection.prepare_cached(sql)?.execute(params![
        listener.id,
        at,
        written(data),
        written(&chain),
        happening.key
    ])?;
    Ok(())
}

/// The automations that led to what happens in a conversation, while the person has said nothing
/// there since the one that opened it.
fn chain_of(
    connection: &Connection,
    conversation: &ConversationId,
) -> rusqlite::Result<Vec<String>> {
    let sql = "SELECT r.chain FROM automation_runs r JOIN messages m ON m.id = r.message
        WHERE r.conversation_id = ?1 AND NOT EXISTS (SELECT 1 FROM messages p
            WHERE p.conversation_id = ?1 AND p.agent_id IS NULL AND p.automation IS NULL
                AND p.seq > m.seq)";
    Ok(connection
        .prepare_cached(sql)?
        .query_row([conversation], |row| json(row, 0))
        .optional()?
        .flatten()
        .unwrap_or_default())
}

/// Whether the event has each field asked for, without regard to case.
fn carries(data: &Map<String, Value>, with: &BTreeMap<String, String>) -> bool {
    with.iter()
        .filter(|(name, _)| *name != AFTER && *name != BEFORE)
        .all(|(name, wanted)| match name.as_str() {
            UNDER => compare(data, "price", Compared::Under, wanted),
            OVER => compare(data, "amount", Compared::Over, wanted),
            MAIL_FROM | MAIL_SUBJECT | NOTICE_APP => compare(data, name, Compared::Has, wanted),
            NOTICE_WORDS => has_words(data, wanted),
            _ => compare(data, name, Compared::Is, wanted),
        })
}

/// Whether each word wanted is somewhere in the title or the text.
fn has_words(data: &Map<String, Value>, wanted: &str) -> bool {
    let said: Vec<_> = ["title", "text"]
        .iter()
        .filter_map(|field| data.get(*field).and_then(Value::as_str))
        .map(str::to_lowercase)
        .collect();
    wanted
        .to_lowercase()
        .split_whitespace()
        .all(|word| said.iter().any(|said| said.contains(word)))
}

fn holds(data: &Map<String, Value>, condition: Option<&Condition>) -> bool {
    match condition {
        Some(Condition::Compare { field, op, value }) => compare(data, field, *op, value),
        _ => true,
    }
}

fn compare(data: &Map<String, Value>, field: &str, op: Compared, wanted: &str) -> bool {
    let found = match data.get(field) {
        Some(Value::String(text)) => text.to_lowercase(),
        Some(other) => other.to_string(),
        None => return false,
    };
    let wanted = wanted.trim().to_lowercase();
    let numbers = || Some((found.parse::<f64>().ok()?, wanted.parse::<f64>().ok()?));
    match op {
        Compared::Is => found == wanted,
        Compared::Has => found.contains(&wanted),
        Compared::Over => numbers().is_some_and(|(found, wanted)| found > wanted),
        Compared::Under => numbers().is_some_and(|(found, wanted)| found < wanted),
    }
}

/// The conversation of a run, its message and the run itself.
fn open(
    connection: &Connection,
    opened: &Opened,
    guard: Guard,
) -> Result<(FlowRunId, Vec<AgentId>), StoreError> {
    let Opened {
        project_id,
        person_id,
        plan,
        conversation_id,
        message,
        attachments: files,
        joined: _,
    } = opened;
    insert(
        connection,
        conversation_id,
        project_id,
        &plan.name,
        message.at,
        Some(person_id),
    )?;
    // The first step brings its own agent in; whoever else is asked joins at theirs.
    receive(connection, conversation_id, message, &[], author(message))?;
    let sql = "UPDATE messages SET automation = ?2, person_id = ?3 WHERE id = ?1";
    let person = (!person_id.is_owner()).then_some(person_id);
    connection.execute(sql, params![message.id, plan.name, person])?;
    for file in files {
        attachments::insert(connection, conversation_id, file, message.at)?;
    }
    let run_id = FlowRunId::random();
    let flow_id: FlowId = plan
        .id
        .to_string()
        .parse()
        .map_err(|_| StoreError::NotFound("automation"))?;
    let condition = match &plan.only_if {
        Some(Condition::Sentence { text }) => Some(text.as_str()),
        _ => None,
    };
    open_run(
        connection,
        &Opening {
            run_id: &run_id,
            flow_id: &flow_id,
            name: &plan.name,
            conversation_id,
            request: message,
            routine_id: None,
            steps: &plan
                .steps
                .iter()
                .cloned()
                .map(PathStep::from)
                .collect::<Vec<_>>(),
            on_fail: OnFail::default(),
            batch: None,
            guard: Some(guard),
            condition,
        },
    )?;
    let first = plan.steps.first().map(|step| step.agent_id.clone());
    Ok((run_id, first.into_iter().collect()))
}

/// The events of `sql`, which asks for their number, automation and data.
fn pending(
    connection: &Connection,
    sql: &str,
    values: impl rusqlite::Params,
) -> Result<Vec<Pending>, StoreError> {
    let found = connection
        .prepare_cached(sql)?
        .query_map(values, |row| Ok((row.get(0)?, row.get(1)?, json(row, 2)?)))?
        .collect::<rusqlite::Result<Vec<(i64, AutomationId, Option<_>)>>>()?;
    found
        .into_iter()
        .map(|(seq, id, data)| {
            Ok(Pending {
                seq,
                automation: one(connection, &id)?,
                data: data.unwrap_or_default(),
            })
        })
        .collect()
}

fn owned(changed: usize) -> Result<(), StoreError> {
    match changed {
        0 => Err(StoreError::NotFound("automation")),
        _ => Ok(()),
    }
}

fn forget_pending(connection: &Connection, id: &AutomationId) -> rusqlite::Result<()> {
    let sql = "DELETE FROM automation_runs WHERE automation = ?1 AND state = 'pending'";
    connection.execute(sql, [id])?;
    Ok(())
}

fn turn_off(connection: &Connection, id: &AutomationId, reason: OffReason) -> rusqlite::Result<()> {
    let sql = "UPDATE automations SET enabled = 0, off_reason = ?2 WHERE id = ?1";
    connection.execute(sql, params![id, reason])?;
    forget_pending(connection, id)
}

fn one(connection: &Connection, id: &AutomationId) -> Result<Automation, StoreError> {
    select(connection, "id = ?1", [id])?
        .pop()
        .ok_or(StoreError::NotFound("automation"))
}

fn select(
    connection: &Connection,
    filter: &str,
    values: impl rusqlite::Params,
) -> rusqlite::Result<Vec<Automation>> {
    let sql = format!(
        "SELECT id, name, event, fields, only_if, steps, ask, enabled, project_id, person_id,
            proposed, off_reason, conversation_id, times, last_at,
            (SELECT name FROM routines WHERE id = replaces AND enabled), missing, gather
        FROM automations WHERE {filter}"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(values, |row| {
            let id = row.get(0)?;
            Ok(Automation {
                runs: runs(connection, &id)?,
                plan: AutomationPlan {
                    id,
                    name: row.get(1)?,
                    event: row.get(2)?,
                    with: json(row, 3)?.unwrap_or_default(),
                    only_if: json(row, 4)?,
                    missing: json(row, 16)?,
                    gather: row.get(17)?,
                    steps: json(row, 5)?.unwrap_or_default(),
                    ask: row.get(6)?,
                    on: row.get(7)?,
                },
                project_id: row.get(8)?,
                person_id: row.get(9)?,
                proposed: row.get(10)?,
                off: row.get(11)?,
                conversation_id: row.get(12)?,
                times: row.get(13)?,
                last_at: row.get(14)?,
                replaces: row.get(15)?,
            })
        })?
        .collect()
}

fn runs(connection: &Connection, id: &AutomationId) -> rusqlite::Result<Vec<AutomationRun>> {
    let sql = "SELECT r.at,
            iif(r.state = 'running' AND EXISTS (SELECT 1 FROM turns t JOIN approvals p
                ON p.turn = t.id WHERE t.run = r.run AND p.answer IS NULL), 'waiting', r.state),
            r.conversation_id,
            iif(r.state = 'failed', (SELECT t.failure FROM turns t WHERE t.run = r.run
                AND t.failure IS NOT NULL ORDER BY t.id DESC LIMIT 1), NULL),
            r.seq, r.undone_at
        FROM automation_runs r WHERE r.automation = ?1
            AND r.state NOT IN ('pending', 'joined')
        ORDER BY r.seq DESC LIMIT ?2";
    connection
        .prepare_cached(sql)?
        .query_map(params![id, SHOWN], read_run)?
        .collect()
}

fn read_run(row: &Row<'_>) -> rusqlite::Result<AutomationRun> {
    Ok(AutomationRun {
        at: row.get(0)?,
        state: row.get(1)?,
        conversation_id: row.get(2)?,
        reason: row.get(3)?,
        seq: row.get(4)?,
        undone_at: row.get(5)?,
    })
}

/// Saves an automation as [`Store::save_automation`] does.
pub(crate) fn write_automation(
    connection: &Connection,
    plan: &AutomationPlan,
    project_id: &ProjectId,
    person: &PersonId,
    proposed_in: Option<&ConversationId>,
    at: i64,
) -> Result<(), StoreError> {
    let proposed = proposed_in.is_some();
    let sql = "SELECT count(*) >= ?2 FROM automations WHERE person_id = ?1 AND proposed";
    if proposed && connection.query_row(sql, params![person, MOST_WAITING], |row| row.get(0))? {
        return Err(StoreError::NoRoom("proposals"));
    }
    let sql = "INSERT INTO automations (id, person_id, project_id, name, event, fields,
            only_if, steps, ask, enabled, proposed, conversation_id, created_at, since,
            missing, gather)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13, ?14, ?15)
        ON CONFLICT (id) DO UPDATE SET name = ?4, event = ?5, fields = ?6, only_if = ?7,
            steps = ?8, ask = ?9, since = iif(?10 AND NOT enabled, ?13, since),
            enabled = ?10, proposed = ?11, off_reason = NULL, missing = ?14, gather = ?15
        WHERE person_id = ?2 AND NOT ?11";
    let changed = connection.execute(
        sql,
        params![
            plan.id,
            person,
            project_id,
            plan.name,
            plan.event,
            written(&plan.with),
            plan.only_if.as_ref().map(written),
            written(&plan.steps),
            plan.ask,
            plan.on && !proposed,
            proposed,
            proposed_in,
            at,
            plan.missing.as_ref().map(written),
            plan.gather
        ],
    )?;
    owned(changed)?;
    // One that now tells of what did not happen lets go of what had happened.
    if plan.missing.is_some() {
        forget_pending(connection, &plan.id)?;
    }
    Ok(())
}

/// The conversations that fall quiet for an automation that listens: one the person spoke in, with
/// nothing under way. Nothing from before the automation counts.
const QUIETING: &str = "FROM automations a
    JOIN conversations c ON c.updated_at >= a.since AND c.removed_at IS NULL
        AND c.app_key IS NULL AND (c.owner IS NULL OR c.owner = a.person_id)
    WHERE a.enabled AND a.event = 'quiet' AND c.id NOT IN unkept
        AND EXISTS (SELECT 1 FROM messages p WHERE p.conversation_id = c.id
            AND p.agent_id IS NULL AND p.routine IS NULL AND p.automation IS NULL)
        AND NOT EXISTS (SELECT 1 FROM turns t WHERE t.conversation_id = c.id
            AND t.state IN ('queued', 'running', 'waiting', 'limit', 'paused'))";
/// The moment one of them has been quiet for as long as asked: an hour when nothing says it.
const QUIET_AT: &str =
    "c.updated_at + CAST(ifnull(json_extract(a.fields, '$.after'), 60) AS INTEGER) * 60000";

impl Store {
    /// Notes each conversation that has, after `after` and by `at`, been quiet for as long as
    /// some automation says: once for what the person said last in it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_quiet(&self, after: i64, at: i64) -> Result<(), StoreError> {
        // Without one that listens, the writer is never bothered.
        if self.next_quiet(after).await?.is_none_or(|next| next > at) {
            return Ok(());
        }
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let sql = format!(
                "SELECT a.id, c.id,
                    (SELECT max(p.seq) FROM messages p WHERE p.conversation_id = c.id
                        AND p.agent_id IS NULL AND p.routine IS NULL AND p.automation IS NULL),
                    (SELECT m.seq FROM messages m WHERE m.conversation_id = c.id
                        AND m.agent_id IS NOT NULL ORDER BY m.seq DESC LIMIT 1),
                    c.title
                {QUIETING} AND {QUIET_AT} > ?1 AND {QUIET_AT} <= ?2"
            );
            let quiet = connection
                .prepare_cached(&sql)?
                .query_map([after, at], |row| {
                    Ok((
                        row.get::<_, AutomationId>(0)?,
                        row.get::<_, ConversationId>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, Option<i64>>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for (id, conversation, said, answer, title) in quiet {
                let sql = "SELECT g.id, g.name, m.text FROM messages m
                    JOIN agents g ON g.id = m.agent_id WHERE m.seq = ?1";
                let answer = connection
                    .query_row(sql, [answer], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?))
                    })
                    .optional()?;
                let (bot, name, mut text) = answer.unwrap_or_default();
                mask.hide(&mut text);
                let mut data = bot_data(bot, name, &text);
                data.insert("title".to_owned(), Value::String(cut(&title)));
                let key = format!("quiet:{conversation}:{said}");
                for listener in listeners(connection, "id = ?1", [&id])? {
                    let happening = Happening {
                        event: QUIET,
                        owner: None,
                        conversation: Some(&conversation),
                        key: Some(&key),
                    };
                    offer(connection, &listener, &happening, &data, at)?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The first time after `after` at which a conversation has been quiet long enough for an
    /// automation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_quiet(&self, after: i64) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let sql = format!("SELECT min({QUIET_AT}) {QUIETING} AND {QUIET_AT} > ?1");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([after], |row| row.get(0))?)
        })
        .await
    }
}
