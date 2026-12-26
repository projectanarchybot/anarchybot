//! The form of a flow, which a link opens, and what arrives by it. Whether an arrival is taken is
//! decided in the transaction that takes it: two sent at once can neither pass the ceiling of a
//! day together nor count the same answers twice.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, Attachment, ConversationId, FlowId, FlowRunId, Guard, NewMessage, PersonId, ProjectId,
    Sealed, Store, StoreError,
    access::owner_of_new,
    attachments,
    conversations::{author, insert, receive},
    flows::{begin_run, usable_step},
    items::{json, written},
};

const A_DAY: i64 = 24 * 60 * 60 * 1000;
/// Within this the same answers sent again count once: a finger that pressed twice.
const SAME_WITHIN: i64 = 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuestionKind {
    Short,
    Long,
    Number,
    Day,
    Choice,
    Picture,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub label: String,
    pub kind: QuestionKind,
    #[serde(default)]
    pub required: bool,
    /// What one of several is chosen from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

/// What the person decides of a form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormPlan {
    pub title: String,
    /// A line under the title of the public page.
    #[serde(default)]
    pub line: String,
    pub questions: Vec<Question>,
    /// Arrivals a day, at most.
    pub per_day: u32,
}

/// A form as it is kept.
#[derive(Debug, Clone)]
pub struct Form {
    pub plan: FormPlan,
    /// Whom what arrives is of.
    pub person_id: PersonId,
    pub receiving: bool,
    /// The token of the link, once there was one.
    pub link: Option<Sealed>,
}

/// The token of a link, as it is kept.
#[derive(Debug, Clone)]
pub struct FormToken {
    pub hash: String,
    pub sealed: Sealed,
}

/// One answer, as a card shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormAnswer {
    pub label: String,
    pub kind: QuestionKind,
    /// Empty for a picture, which goes along as a file.
    pub value: String,
}

/// What a form brought, as the message that opens its run carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arrived {
    pub title: String,
    /// Who it says it is from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The bot of the first step.
    pub agent_id: AgentId,
    pub answers: Vec<FormAnswer>,
}

/// A form as its link finds it.
#[derive(Debug, Clone)]
pub struct LinkedForm {
    pub flow_id: FlowId,
    pub project_id: ProjectId,
    pub person_id: PersonId,
    pub plan: FormPlan,
    /// The bots of the steps of the flow, the first one first.
    pub bots: Vec<AgentId>,
    /// Whether the flow can still run for its person.
    pub able: bool,
}

/// An arrival that was checked and waits to be taken.
#[derive(Debug, Clone)]
pub struct FormArrival {
    pub flow_id: FlowId,
    /// Of the token it came by, so that one whose link was turned off meanwhile is not taken.
    pub token: String,
    /// Of the answers, to count the same ones once.
    pub digest: String,
    pub run_id: FlowRunId,
    pub conversation_id: ConversationId,
    pub message: NewMessage,
    pub card: Arrived,
    pub attachments: Vec<Attachment>,
}

/// What became of an arrival.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormReceived {
    Began,
    /// The same answers came a moment ago.
    Repeated,
    /// As many as may arrive in a day did.
    Full,
    /// The link does not open a form that is receiving.
    Gone,
}

impl Store {
    /// The form of a flow.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_form(&self, flow_id: FlowId) -> Result<Option<Form>, StoreError> {
        self.read(move |connection| Ok(form(connection, &flow_id)?))
            .await
    }

    /// Creates the form of a flow, off, or changes it. One that receives keeps at least a
    /// question.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow, or with [`StoreError::Refused`] when a receiving one
    /// would be left with no question.
    pub async fn put_flow_form(
        &self,
        flow_id: FlowId,
        plan: FormPlan,
        by: PersonId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if plan.questions.is_empty()
                && form(connection, &flow_id)?.is_some_and(|form| form.receiving)
            {
                return Err(StoreError::Refused(
                    "a form that receives asks something".to_owned(),
                ));
            }
            let sql = "INSERT INTO flow_forms (flow_id, person_id, title, line, questions, per_day)
                SELECT id, ?2, ?3, ?4, ?5, ?6 FROM flows WHERE id = ?1
                ON CONFLICT (flow_id) DO UPDATE SET title = excluded.title, line = excluded.line,
                    questions = excluded.questions, per_day = excluded.per_day";
            let params = params![
                flow_id,
                by,
                plan.title,
                plan.line,
                written(&plan.questions),
                plan.per_day
            ];
            if connection.execute(sql, params)? == 0 {
                return Err(StoreError::NotFound("flow"));
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Turns receiving on or off. Turning it on makes what arrives from now on of `by`, and keeps
    /// the link there was, or takes `link`.
    ///
    /// # Errors
    ///
    /// Fails when there is no such form, or with [`StoreError::Refused`] when it asks nothing or
    /// its flow cannot run for `by`.
    pub async fn switch_flow_form(
        &self,
        flow_id: FlowId,
        on: bool,
        by: PersonId,
        link: FormToken,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Some(kept) = form(connection, &flow_id)? else {
                return Err(StoreError::NotFound("form"));
            };
            if !on {
                let sql = "UPDATE flow_forms SET receiving = 0 WHERE flow_id = ?1";
                connection.execute(sql, [&flow_id])?;
                return Ok(());
            }
            if kept.plan.questions.is_empty() {
                return Err(StoreError::Refused("the form asks nothing yet".to_owned()));
            }
            if !able(connection, &flow_id, &by)? {
                return Err(StoreError::Refused(
                    "the flow cannot run for who turns it on".to_owned(),
                ));
            }
            let sql = "UPDATE flow_forms SET receiving = 1, person_id = ?2 WHERE flow_id = ?1";
            connection.execute(sql, params![flow_id, by])?;
            if kept.link.is_none() {
                set_token(connection, &flow_id, &link)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Ends the link of a form and gives it another.
    ///
    /// # Errors
    ///
    /// Fails when there is no such form.
    pub async fn new_form_token(&self, flow_id: FlowId, link: FormToken) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if set_token(connection, &flow_id, &link)? == 0 {
                return Err(StoreError::NotFound("form"));
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The form that receives by the link whose token has this hash.
    ///
    /// # Errors
    ///
    /// Fails as for one that does not exist when there is none, or it is off.
    pub async fn linked_form(&self, token: String) -> Result<LinkedForm, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT f.flow_id, l.project_id, f.person_id, f.title, f.line, f.questions,
                    f.per_day, l.paused
                FROM flow_forms f JOIN flows l ON l.id = f.flow_id
                WHERE f.token = ?1 AND f.receiving";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&token], |row| {
                    let paused: bool = row.get(7)?;
                    let linked = LinkedForm {
                        flow_id: row.get(0)?,
                        project_id: row.get(1)?,
                        person_id: row.get(2)?,
                        plan: FormPlan {
                            title: row.get(3)?,
                            line: row.get(4)?,
                            questions: json(row, 5)?.unwrap_or_default(),
                            per_day: row.get(6)?,
                        },
                        bots: Vec::new(),
                        able: false,
                    };
                    Ok((linked, paused))
                })
                .optional()?;
            let (mut linked, paused) = found.ok_or(StoreError::NotFound("form"))?;
            linked.bots = bots(connection, &linked.flow_id)?;
            // A flow that waits takes nothing that arrives by itself.
            linked.able = !paused && able(connection, &linked.flow_id, &linked.person_id)?;
            Ok(linked)
        })
        .await
    }

    /// Takes what arrived, all or nothing: its conversation, its files and the run of the flow.
    ///
    /// # Errors
    ///
    /// Fails when the flow cannot run, or the database cannot be written.
    pub async fn receive_form(&self, arrival: FormArrival) -> Result<FormReceived, StoreError> {
        let change = move |connection: &Connection| take(connection, &arrival);
        self.writer.write(change).await
    }
}

fn take(connection: &Connection, arrival: &FormArrival) -> Result<FormReceived, StoreError> {
    let FormArrival {
        flow_id,
        token,
        digest,
        run_id,
        conversation_id,
        message,
        card,
        attachments: files,
    } = arrival;
    let at = message.at;
    let sql = "SELECT per_day FROM flow_forms WHERE flow_id = ?1 AND token = ?2 AND receiving";
    let per_day: Option<u32> = connection
        .query_row(sql, params![flow_id, token], |row| row.get(0))
        .optional()?;
    let Some(per_day) = per_day else {
        return Ok(FormReceived::Gone);
    };
    let sql = "DELETE FROM flow_form_arrivals WHERE flow_id = ?1 AND at <= ?2";
    connection.execute(sql, params![flow_id, at - A_DAY])?;
    let sql = "SELECT EXISTS (SELECT 1 FROM flow_form_arrivals
        WHERE flow_id = ?1 AND digest = ?2 AND at > ?3)";
    let same = params![flow_id, digest, at - SAME_WITHIN];
    if connection.query_row(sql, same, |row| row.get(0))? {
        return Ok(FormReceived::Repeated);
    }
    let sql = "SELECT count(*) FROM flow_form_arrivals WHERE flow_id = ?1";
    if connection.query_row(sql, [flow_id], |row| row.get::<_, u32>(0))? >= per_day {
        return Ok(FormReceived::Full);
    }
    let sql = "INSERT INTO flow_form_arrivals (flow_id, at, digest) VALUES (?1, ?2, ?3)";
    connection.execute(sql, params![flow_id, at, digest])?;

    let sql = "SELECT project_id FROM flows WHERE id = ?1";
    let project_id = connection.query_row(sql, [flow_id], |row| row.get(0))?;
    let by = message.by.clone().unwrap_or_else(PersonId::owner);
    let owner = owner_of_new(connection, &by)?;
    insert(
        connection,
        conversation_id,
        &project_id,
        &card.title,
        at,
        owner.as_ref(),
    )?;
    // Before the message, which takes along the files that wait in its conversation.
    for attachment in files {
        attachments::insert(connection, conversation_id, attachment, at)?;
    }
    receive(connection, conversation_id, message, &[], author(message))?;
    let sql = "UPDATE messages SET form = ?2 WHERE id = ?1";
    connection.execute(sql, params![message.id, written(card)])?;
    // What a stranger wrote never does by itself what leaves the computer.
    begin_run(
        connection,
        run_id,
        flow_id,
        conversation_id,
        message,
        None,
        Some(Guard::Leaving),
    )?;
    Ok(FormReceived::Began)
}

fn set_token(
    connection: &Connection,
    flow_id: &FlowId,
    link: &FormToken,
) -> rusqlite::Result<usize> {
    let sql = "UPDATE flow_forms SET token = ?2, token_nonce = ?3, token_sealed = ?4
        WHERE flow_id = ?1";
    let params = params![flow_id, link.hash, link.sealed.nonce, link.sealed.value];
    connection.execute(sql, params)
}

fn form(connection: &Connection, flow_id: &FlowId) -> rusqlite::Result<Option<Form>> {
    let sql = "SELECT title, line, questions, per_day, person_id, receiving, token_nonce,
            token_sealed
        FROM flow_forms WHERE flow_id = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([flow_id], |row| {
            let nonce: Option<Vec<u8>> = row.get(6)?;
            let value: Option<Vec<u8>> = row.get(7)?;
            Ok(Form {
                plan: FormPlan {
                    title: row.get(0)?,
                    line: row.get(1)?,
                    questions: json(row, 2)?.unwrap_or_default(),
                    per_day: row.get(3)?,
                },
                person_id: row.get(4)?,
                receiving: row.get(5)?,
                link: nonce.zip(value).map(|(nonce, value)| Sealed {
                    nonce,
                    value,
                    tail: String::new(),
                }),
            })
        })
        .optional()
}

/// The bots of the steps of a flow, the first one first.
fn bots(connection: &Connection, flow_id: &FlowId) -> rusqlite::Result<Vec<AgentId>> {
    let sql = "SELECT agent_id FROM flow_steps
        WHERE flow_id = ?1 AND agent_id IS NOT NULL ORDER BY position";
    connection
        .prepare_cached(sql)?
        .query_map([flow_id], |row| row.get(0))?
        .collect()
}

/// Whether a flow can still run for `person`: accepted, with every bot of it there and theirs to
/// use, and they take part.
fn able(connection: &Connection, flow_id: &FlowId, person: &PersonId) -> Result<bool, StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM flows WHERE id = ?1 AND NOT proposed)
        AND EXISTS (SELECT 1 FROM people WHERE id = ?2 AND removed_at IS NULL
            AND role <> 'viewer' AND guest_of IS NULL)";
    if !connection.query_row(sql, params![flow_id, person], |row| row.get(0))? {
        return Ok(false);
    }
    let bots = bots(connection, flow_id)?;
    if bots.is_empty() {
        return Ok(false);
    }
    for agent_id in bots {
        match usable_step(connection, &agent_id, person) {
            Ok(()) => {}
            Err(StoreError::NotFound(_)) => return Ok(false),
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}
