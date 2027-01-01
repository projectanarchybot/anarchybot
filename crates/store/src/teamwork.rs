//! A task with more than one on it: who takes part, what each handed in and what was said of it.
//!
//! A task with nobody listed is a task as it always was. Being listed shows the task, and nothing
//! else: the conversation and the files of a task stay with who already saw them. Every change is
//! one write of its own, so that two made at once are both kept.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ConversationId, ItemId, May, NewMessage, PersonId, Sight, Stage, Store, StoreError,
    access::{holds, may_bot},
    board, care,
    conversations::receive,
    items,
};

/// Deliveries of one task that are shown, the latest first.
const SHOWN: u32 = 20;
/// Files one delivery may carry.
pub const MOST_DELIVERED: usize = 10;

/// One on a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPerson {
    /// A person or a bot, by `bot`.
    pub who: String,
    /// Empty for the owner while they wrote none.
    pub name: String,
    pub bot: bool,
    /// Answers for the task.
    pub leads: bool,
    pub done: bool,
    /// Times what they handed in came back.
    pub returned: u32,
}

/// A file handed in: one of the conversation of the task, or a document the person keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveredFile {
    pub id: String,
    pub name: String,
    pub bytes: i64,
    pub attachment: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub id: String,
    pub who: String,
    /// Of who handed it in, who may be on the task no more.
    pub name: String,
    pub bot: bool,
    pub text: String,
    pub files: Vec<DeliveredFile>,
    pub at: i64,
    /// Absent while it waits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approved: Option<bool>,
    /// What was asked to be changed.
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskTeam {
    pub people: Vec<TaskPerson>,
    /// The latest first.
    pub deliveries: Vec<Delivery>,
    /// Who else could be listed.
    pub others: Vec<TaskPerson>,
    /// The one looking may list and take out.
    pub manages: bool,
    /// The one looking asked for the task, and approves or sends back.
    pub checks: bool,
}

/// What a yes or a no to a delivery leaves to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    pub item: ItemId,
    /// Whose delivery it was.
    pub who: String,
    pub bot: bool,
    /// A bot was asked for changes, and was given the words to work on them in this conversation.
    pub asked_again: Option<(ConversationId, AgentId)>,
}

/// What a person hands in.
#[derive(Debug, Clone)]
pub struct Handed {
    pub id: String,
    pub text: String,
    /// Ids of documents the person keeps.
    pub documents: Vec<String>,
    pub at: i64,
}

impl Store {
    /// Who is on a task, and what was handed in.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no task with this id.
    pub async fn task_team(&self, person: PersonId, id: ItemId) -> Result<TaskTeam, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let manages = items::seen(connection, Some(&person), &id)?.is_some();
            if !manages && !listed(connection, &id, person.as_str())? {
                return Err(StoreError::NotFound("item"));
            }
            let mut people = members(connection, &id)?;
            let others = match manages {
                true => others(connection, &person, &id)?,
                false => Vec::new(),
            };
            let checks = checks(connection, &id, &person)?;
            let mut deliveries = delivered(connection, &person, &id)?;
            for one in &mut people {
                mask.hide(&mut one.name);
            }
            for one in &mut deliveries {
                mask.hide(&mut one.name);
                mask.hide(&mut one.text);
                mask.hide(&mut one.why);
            }
            Ok(TaskTeam {
                people,
                deliveries,
                others,
                manages,
                checks,
            })
        })
        .await
    }

    /// Lists one more on a task. The first one listed brings who lists them, who then answers for
    /// the task, and the bot that had it.
    ///
    /// # Errors
    ///
    /// Fails when the person may not change the task, or whom they name cannot be on it.
    pub async fn join_task(
        &self,
        person: PersonId,
        id: ItemId,
        who: String,
        bot: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let item = managed(connection, &person, &id)?;
            if item.stage.is_none() || item.parent.is_some() || item.repeat.is_some() {
                let why = "only a task that does not repeat takes more than one";
                return Err(StoreError::Refused(why.to_owned()));
            }
            if !others(connection, &person, &id)?
                .iter()
                .any(|one| one.who == who && one.bot == bot)
            {
                return Err(StoreError::NotFound("person"));
            }
            if members(connection, &id)?.is_empty() {
                add(connection, &id, person.as_str(), false, true, at)?;
                if let Some(agent) = &item.agent_id {
                    add(connection, &id, agent.as_str(), true, false, at)?;
                }
            }
            add(connection, &id, &who, bot, false, at)?;
            touched(connection, &id, at)
        };
        self.writer.write(change).await
    }

    /// Takes one off a task, which may be oneself. With only one left it is a task as any other.
    ///
    /// # Errors
    ///
    /// Fails when the person may not do it, or nobody of that id is on it.
    pub async fn leave_task(
        &self,
        person: PersonId,
        id: ItemId,
        who: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if who != person.as_str() {
                managed(connection, &person, &id)?;
            }
            let sql = "DELETE FROM item_people WHERE item = ?1 AND who = ?2";
            if connection.execute(sql, params![id, who])? == 0 {
                return Err(StoreError::NotFound("person"));
            }
            let sql = "DELETE FROM deliveries WHERE item = ?1 AND who = ?2 AND approved IS NULL";
            connection.execute(sql, params![id, who])?;
            let sql = "UPDATE items SET agent_id = NULL WHERE id = ?1 AND agent_id = ?2
                AND NOT working";
            connection.execute(sql, params![id, who])?;
            settle_teams(connection)?;
            touched(connection, &id, at)?;
            close_when_done(connection, &id, at)
        };
        self.writer.write(change).await
    }

    /// Says who answers for a task.
    ///
    /// # Errors
    ///
    /// Fails when the person may not change the task, or nobody of that id is on it.
    pub async fn lead_task(
        &self,
        person: PersonId,
        id: ItemId,
        who: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            managed(connection, &person, &id)?;
            if !listed(connection, &id, &who)? {
                return Err(StoreError::NotFound("person"));
            }
            let sql = "UPDATE item_people SET leads = (who = ?2) WHERE item = ?1";
            connection.execute(sql, params![id, who])?;
            // A bot that answers for it is also the one it starts with.
            let sql = "UPDATE items SET agent_id = ?2 WHERE id = ?1 AND NOT working
                AND EXISTS (SELECT 1 FROM item_people WHERE item = ?1 AND who = ?2 AND bot)";
            connection.execute(sql, params![id, who])?;
            touched(connection, &id, at)
        };
        self.writer.write(change).await
    }

    /// Who asked for the task says that a part is done, or is not after all.
    ///
    /// # Errors
    ///
    /// Fails when the person did not ask for the task.
    pub async fn finish_part(
        &self,
        person: PersonId,
        id: ItemId,
        who: String,
        done: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            must_check(connection, &person, &id)?;
            let sql = "UPDATE item_people SET done_at = iif(?3, ?4, NULL)
                WHERE item = ?1 AND who = ?2";
            if connection.execute(sql, params![id, who, done, at])? == 0 {
                return Err(StoreError::NotFound("person"));
            }
            touched(connection, &id, at)?;
            close_when_done(connection, &id, at)
        };
        self.writer.write(change).await
    }

    /// A person on a task hands in their part, which waits for who asked.
    ///
    /// # Errors
    ///
    /// Fails when the person is not on the task, has one waiting, or names a file that is not
    /// theirs to give.
    pub async fn deliver(
        &self,
        person: PersonId,
        id: ItemId,
        handed: Handed,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let refused = |why: &str| StoreError::Refused(why.to_owned());
            if !listed(connection, &id, person.as_str())? {
                return Err(StoreError::NotFound("item"));
            }
            if handed.documents.len() > MOST_DELIVERED {
                return Err(refused("that is too many files"));
            }
            if waiting(connection, &id, person.as_str())? {
                return Err(refused("what you handed in still waits"));
            }
            let mut files = Vec::with_capacity(handed.documents.len());
            for document in &handed.documents {
                let sql = format!(
                    "SELECT name, bytes FROM documents WHERE item_id = ?1 AND {}",
                    holds("?1", "?2")
                );
                let file = connection
                    .query_row(&sql, params![document, person], |row| {
                        Ok(DeliveredFile {
                            id: document.clone(),
                            name: row.get(0)?,
                            bytes: row.get(1)?,
                            attachment: false,
                        })
                    })
                    .optional()?;
                files.push(file.ok_or(StoreError::NotFound("document"))?);
            }
            let by = (person.as_str(), false);
            keep(
                connection,
                &handed.id,
                &id,
                by,
                &handed.text,
                &files,
                handed.at,
            )?;
            let sql = "UPDATE item_people SET done_at = NULL WHERE item = ?1 AND who = ?2";
            connection.execute(sql, params![id, person])?;
            let item = items::any(connection, &id)?;
            if item.stage != Some(Stage::Done) && !item_working(connection, &id)? {
                board::shift(connection, &id, Stage::Waiting, None, handed.at)?;
                unfollow(connection, &id)?;
            } else {
                touched(connection, &id, handed.at)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Who asked for the task approves what was handed in, or sends it back saying what to
    /// change. A bot sent back is given those words and works again. Only the first answer to one
    /// delivery counts.
    ///
    /// # Errors
    ///
    /// Fails when the person did not ask for the task, or the delivery was answered.
    pub async fn judge(
        &self,
        person: PersonId,
        delivery: String,
        approved: bool,
        why: String,
        again: NewMessage,
    ) -> Result<Judged, StoreError> {
        let change = move |connection: &Connection| {
            let at = again.at;
            let sql = "SELECT item, who, bot FROM deliveries WHERE id = ?1";
            let found = connection
                .query_row(sql, [&delivery], |row| {
                    Ok((
                        row.get::<_, ItemId>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, bool>(2)?,
                    ))
                })
                .optional()?;
            let (item, who, bot) = found.ok_or(StoreError::NotFound("delivery"))?;
            must_check(connection, &person, &item)?;
            let sql = "UPDATE deliveries SET approved = ?2, why = ?3
                WHERE id = ?1 AND approved IS NULL";
            if connection.execute(sql, params![delivery, approved, why])? == 0 {
                return Err(StoreError::Refused("it was already answered".to_owned()));
            }
            let sql = "UPDATE item_people SET done_at = iif(?3, ?4, NULL),
                    returned = returned + iif(?3, 0, 1)
                WHERE item = ?1 AND who = ?2";
            connection.execute(sql, params![item, who, approved, at])?;
            let mut asked_again = None;
            if approved {
                close_when_done(connection, &item, at)?;
                let open = items::any(connection, &item)?.stage == Some(Stage::Waiting);
                if open && !any_waiting(connection, &item)? {
                    board::shift(connection, &item, Stage::Todo, None, at)?;
                    unfollow(connection, &item)?;
                }
            } else {
                // How often a bot's work comes back is part of how it does.
                if bot {
                    let sql = "INSERT INTO redone (item, agent_id, owner, at)
                        SELECT id, ?2, owner, ?3 FROM items WHERE id = ?1";
                    connection.execute(sql, params![item, who, at])?;
                    asked_again = again_to_bot(connection, &item, &who, &person, &again)?;
                }
                if asked_again.is_none() && !item_working(connection, &item)? {
                    board::shift(connection, &item, Stage::Todo, None, at)?;
                    unfollow(connection, &item)?;
                }
            }
            touched(connection, &item, at)?;
            Ok(Judged {
                item,
                who,
                bot,
                asked_again,
            })
        };
        self.writer.write(change).await
    }
}

impl Store {
    /// Who asked for a task, and its title.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn task_asker(&self, id: ItemId) -> Result<Option<(PersonId, String)>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT coalesce(author, owner, 'owner'), title FROM items WHERE id = ?1";
            let mut found: Option<(PersonId, String)> = connection
                .query_row(sql, [&id], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            if let Some((_, title)) = &mut found {
                mask.hide(title);
            }
            Ok(found)
        })
        .await
    }
}

/// Puts the words of who sent it back in the conversation of the task, for the bot to work on.
fn again_to_bot(
    connection: &Connection,
    item: &ItemId,
    who: &str,
    person: &PersonId,
    message: &NewMessage,
) -> Result<Option<(ConversationId, AgentId)>, StoreError> {
    let Ok(agent) = who.parse::<AgentId>() else {
        return Ok(None);
    };
    let conversation: Option<ConversationId> = items::any(connection, item)?.conversation_id;
    let Some(conversation) = conversation else {
        return Ok(None);
    };
    let sql = "SELECT EXISTS (SELECT 1 FROM agents
        WHERE id = ?1 AND removed_at IS NULL AND retired_at IS NULL)";
    let at_work: bool = connection.query_row(sql, [&agent], |row| row.get(0))?;
    if !at_work || may_bot(connection, person, &agent)? == May::Nothing {
        return Ok(None);
    }
    board::shift(connection, item, Stage::Doing, None, message.at)?;
    receive(
        connection,
        &conversation,
        message,
        std::slice::from_ref(&agent),
        person.as_str(),
    )?;
    let sql = "UPDATE items SET agent_id = ?2 WHERE id = ?1";
    connection.execute(sql, params![item, agent])?;
    Ok(Some((conversation, agent)))
}

/// After somebody left: one alone is no team, and a team without who answers for it gets one.
pub(crate) fn settle_teams(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "DELETE FROM item_people
            WHERE item IN (SELECT item FROM item_people GROUP BY item HAVING count(*) < 2);
        UPDATE item_people SET leads = 1 WHERE rowid IN (
            SELECT (SELECT p.rowid FROM item_people p WHERE p.item = t.item
                    ORDER BY p.bot, p.at, p.rowid LIMIT 1)
            FROM item_people t GROUP BY t.item HAVING max(t.leads) = 0);",
    )
}

/// A bot that stops working leaves every task it was on, and what it handed in stays. Where it
/// answered for one, who asked for the task does from now on.
pub(crate) fn bot_left(
    connection: &Connection,
    agent: &AgentId,
    at: i64,
) -> Result<(), StoreError> {
    let sql = "SELECT item FROM item_people WHERE who = ?1 AND bot";
    let tasks = connection
        .prepare_cached(sql)?
        .query_map([agent], |row| row.get::<_, ItemId>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let sql = "INSERT INTO item_people (item, who, bot, leads, at)
        SELECT i.id, p.id, 0, 1, ?2 FROM item_people t
        JOIN items i ON i.id = t.item
        JOIN people p ON p.id = coalesce(i.author, i.owner) AND p.removed_at IS NULL
        WHERE t.who = ?1 AND t.leads
        ON CONFLICT (item, who) DO UPDATE SET leads = 1";
    connection.execute(sql, params![agent, at])?;
    let sql = "DELETE FROM item_people WHERE who = ?1 AND bot";
    connection.execute(sql, [agent])?;
    settle_teams(connection)?;
    for id in tasks {
        touched(connection, &id, at)?;
        close_when_done(connection, &id, at)?;
    }
    Ok(())
}

/// The task as who may change it sees it.
fn managed(
    connection: &Connection,
    person: &PersonId,
    id: &ItemId,
) -> Result<crate::Item, StoreError> {
    items::seen(connection, Some(person), id)?.ok_or(StoreError::NotFound("item"))
}

/// Whether `person` asked for the task: who made it, whose it is, and anyone of the house for one
/// that is of nobody.
fn checks(connection: &Connection, id: &ItemId, person: &PersonId) -> rusqlite::Result<bool> {
    let sql = "SELECT ifnull(coalesce(author, owner) = ?2, 1) FROM items WHERE id = ?1";
    let checks = connection
        .prepare_cached(sql)?
        .query_row(params![id, person], |row| row.get(0))
        .optional()?;
    Ok(checks.unwrap_or(false))
}

fn must_check(connection: &Connection, person: &PersonId, id: &ItemId) -> Result<(), StoreError> {
    let reaches = items::seen(connection, Some(person), id)?.is_some()
        || listed(connection, id, person.as_str())?;
    if !reaches {
        return Err(StoreError::NotFound("item"));
    }
    if !checks(connection, id, person)? {
        return Err(StoreError::Refused(
            "only who asked for the task answers this".to_owned(),
        ));
    }
    Ok(())
}

/// Refuses that a task with others on it be closed by anyone but who asked for it, a bot
/// included: theirs is to hand it in.
pub(crate) fn may_close(connection: &Connection, id: &ItemId, by: &str) -> Result<(), StoreError> {
    if members(connection, id)?.is_empty() {
        return Ok(());
    }
    let person = by.parse::<PersonId>().ok();
    let asked = match person {
        Some(person) => checks(connection, id, &person)? && is_person(connection, by)?,
        None => false,
    };
    match asked {
        true => Ok(()),
        false => Err(StoreError::Refused(
            "this task has others on it: each hands in their part and who asked approves it"
                .to_owned(),
        )),
    }
}

fn is_person(connection: &Connection, id: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM people WHERE id = ?1 AND removed_at IS NULL)";
    connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))
}

fn listed(connection: &Connection, id: &ItemId, who: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM item_people WHERE item = ?1 AND who = ?2)";
    connection
        .prepare_cached(sql)?
        .query_row(params![id, who], |row| row.get(0))
}

fn add(
    connection: &Connection,
    id: &ItemId,
    who: &str,
    bot: bool,
    leads: bool,
    at: i64,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO item_people (item, who, bot, leads, at) VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT DO NOTHING";
    connection
        .prepare_cached(sql)?
        .execute(params![id, who, bot, leads, at])?;
    Ok(())
}

/// Who is on a task, who answers for it first.
fn members(connection: &Connection, id: &ItemId) -> rusqlite::Result<Vec<TaskPerson>> {
    let sql = "SELECT i.who, coalesce(p.name, a.name, ''), i.bot, i.leads,
            i.done_at IS NOT NULL, i.returned
        FROM item_people i
        LEFT JOIN people p ON p.id = i.who AND NOT i.bot
        LEFT JOIN agents a ON a.id = i.who AND i.bot
        WHERE i.item = ?1 ORDER BY i.leads DESC, i.at, i.rowid";
    connection
        .prepare_cached(sql)?
        .query_map([id], read_person)?
        .collect()
}

fn read_person(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskPerson> {
    Ok(TaskPerson {
        who: row.get(0)?,
        name: row.get(1)?,
        bot: row.get(2)?,
        leads: row.get(3)?,
        done: row.get(4)?,
        returned: row.get(5)?,
    })
}

/// Who of the house, and which bots `person` uses, are not on the task yet. A guest reaches one
/// group and nothing else, and is never on a task.
fn others(
    connection: &Connection,
    person: &PersonId,
    id: &ItemId,
) -> Result<Vec<TaskPerson>, StoreError> {
    let sql = "SELECT id, name, 0, 0, 0, 0 FROM people
            WHERE removed_at IS NULL AND guest_of IS NULL AND id <> ?2
                AND id NOT IN (SELECT who FROM item_people WHERE item = ?1)
        UNION ALL
        SELECT id, name, 1, 0, 0, 0 FROM agents
            WHERE removed_at IS NULL AND retired_at IS NULL
                AND id NOT IN (SELECT who FROM item_people WHERE item = ?1)";
    let found = connection
        .prepare_cached(sql)?
        .query_map(params![id, person], read_person)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut others = Vec::with_capacity(found.len());
    for one in found {
        let used = match one.who.parse::<AgentId>() {
            Ok(agent) if one.bot => may_bot(connection, person, &agent)? != May::Nothing,
            _ => true,
        };
        if used {
            others.push(one);
        }
    }
    Ok(others)
}

/// What was handed in, with the files of a conversation only for who reads it.
fn delivered(
    connection: &Connection,
    person: &PersonId,
    id: &ItemId,
) -> Result<Vec<Delivery>, StoreError> {
    let sql =
        "SELECT EXISTS (SELECT 1 FROM items i JOIN conversations c ON c.id = i.conversation_id
        WHERE i.id = ?1 AND (c.owner IS NULL OR c.owner = ?2))";
    let reads: bool = connection.query_row(sql, params![id, person], |row| row.get(0))?;
    let sql = "SELECT d.id, d.who, d.bot, d.text, d.files, d.at, d.approved, d.why,
            coalesce(p.name, a.name, '')
        FROM deliveries d
        LEFT JOIN people p ON p.id = d.who AND NOT d.bot
        LEFT JOIN agents a ON a.id = d.who AND d.bot
        WHERE d.item = ?1 ORDER BY d.at DESC, d.rowid DESC LIMIT ?2";
    let mut found = connection
        .prepare_cached(sql)?
        .query_map(params![id, SHOWN], |row| {
            let files: String = row.get(4)?;
            Ok(Delivery {
                id: row.get(0)?,
                who: row.get(1)?,
                name: row.get(8)?,
                bot: row.get(2)?,
                text: row.get(3)?,
                files: serde_json::from_str(&files).unwrap_or_default(),
                at: row.get(5)?,
                approved: row.get(6)?,
                why: row.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !reads {
        for one in &mut found {
            one.files.retain(|file| !file.attachment);
        }
    }
    Ok(found)
}

fn keep(
    connection: &Connection,
    delivery: &str,
    item: &ItemId,
    (who, bot): (&str, bool),
    text: &str,
    files: &[DeliveredFile],
    at: i64,
) -> Result<(), StoreError> {
    let files = serde_json::to_string(files).unwrap_or_else(|_| "[]".to_owned());
    let sql = "INSERT INTO deliveries (id, item, who, bot, text, files, at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
    connection
        .prepare_cached(sql)?
        .execute(params![delivery, item, who, bot, text, files, at])?;
    Ok(())
}

fn waiting(connection: &Connection, item: &ItemId, who: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM deliveries
        WHERE item = ?1 AND who = ?2 AND approved IS NULL)";
    connection
        .prepare_cached(sql)?
        .query_row(params![item, who], |row| row.get(0))
}

fn any_waiting(connection: &Connection, item: &ItemId) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM deliveries WHERE item = ?1 AND approved IS NULL)";
    connection
        .prepare_cached(sql)?
        .query_row([item], |row| row.get(0))
}

fn item_working(connection: &Connection, id: &ItemId) -> rusqlite::Result<bool> {
    let sql = "SELECT working FROM items WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))
}

/// Stops the card following a bot: it waits for people now.
fn unfollow(connection: &Connection, id: &ItemId) -> rusqlite::Result<()> {
    let sql = "UPDATE items SET working = 0 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    Ok(())
}

/// Tells the board that a card changed, though no column of it did.
fn touched(connection: &Connection, id: &ItemId, at: i64) -> Result<(), StoreError> {
    let sql = "UPDATE items SET version = version + 1, changed_at = ?2 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute(params![id, at])?;
    Ok(())
}

/// A task with others on it is ready when every part is.
fn close_when_done(connection: &Connection, id: &ItemId, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT count(*) > 0 AND count(done_at) = count(*) FROM item_people WHERE item = ?1";
    let all: bool = connection.query_row(sql, [id], |row| row.get(0))?;
    if all && items::any(connection, id)?.stage != Some(Stage::Done) {
        board::shift(connection, id, Stage::Done, None, at)?;
        care::line_moved(connection, id, true)?;
    }
    Ok(())
}

/// What becomes of a card whose bot ended its turn well, when others are on the task: each bot
/// that worked hands in what it made, and nothing is done until who asked says so. `false` for a
/// task with nobody listed, which is done as it always was.
pub(crate) fn bots_hand_in(
    connection: &Connection,
    id: &ItemId,
    at: i64,
) -> Result<bool, StoreError> {
    let team = members(connection, id)?;
    if team.is_empty() {
        return Ok(false);
    }
    for one in team.iter().filter(|one| one.bot && !one.done) {
        if waiting(connection, id, &one.who)? {
            continue;
        }
        let sql = "SELECT EXISTS (SELECT 1 FROM turns t JOIN items i
                ON i.conversation_id = t.conversation_id
            WHERE i.id = ?1 AND t.agent_id = ?2 AND t.state = 'done')";
        let worked: bool = connection.query_row(sql, params![id, one.who], |row| row.get(0))?;
        if !worked {
            continue;
        }
        let files = made_since(connection, id, &one.who)?;
        let sql = "SELECT ifnull((SELECT m.text FROM messages m JOIN items i
                ON i.conversation_id = m.conversation_id
            WHERE i.id = ?1 AND m.agent_id = ?2 ORDER BY m.seq DESC LIMIT 1), '')";
        let said: String = connection.query_row(sql, params![id, one.who], |row| row.get(0))?;
        let said: String = said.chars().take(500).collect();
        let delivery = format!("{id}-{}-{at}", one.who);
        keep(
            connection,
            &delivery,
            id,
            (&one.who, true),
            &said,
            &files,
            at,
        )?;
    }
    if any_waiting(connection, id)? {
        board::shift(connection, id, Stage::Waiting, None, at)?;
        unfollow(connection, id)?;
    } else {
        close_when_done(connection, id, at)?;
        unfollow(connection, id)?;
    }
    Ok(true)
}

/// The files a bot made for the task since it last handed something in.
fn made_since(
    connection: &Connection,
    id: &ItemId,
    agent: &str,
) -> rusqlite::Result<Vec<DeliveredFile>> {
    let sql = "SELECT a.id, a.name, a.bytes FROM attachments a
        JOIN items i ON i.conversation_id = a.conversation_id
        WHERE i.id = ?1 AND a.made IS NOT NULL AND a.at >
            ifnull((SELECT max(at) FROM deliveries WHERE item = ?1 AND who = ?2), 0)
        ORDER BY a.at, a.rowid";
    connection
        .prepare_cached(sql)?
        .query_map(params![id, agent], |row| {
            Ok(DeliveredFile {
                id: row.get(0)?,
                name: row.get(1)?,
                bytes: row.get(2)?,
                attachment: true,
            })
        })?
        .take(MOST_DELIVERED)
        .collect()
}

/// The bots on a task besides `lead`, that `person` uses, so that each gets the request.
pub(crate) fn bots_with(
    connection: &Connection,
    person: &PersonId,
    id: &ItemId,
) -> Result<Vec<AgentId>, StoreError> {
    let mut bots = Vec::new();
    for one in members(connection, id)?.into_iter().filter(|one| one.bot) {
        if let Ok(agent) = one.who.parse::<AgentId>()
            && may_bot(connection, person, &agent)? != May::Nothing
        {
            bots.push(agent);
        }
    }
    Ok(bots)
}

/// What `person` sees of a sight that may be of nobody.
pub(crate) fn hide_what_is_not_theirs(sight: Sight, items: &mut [crate::Item]) {
    for item in items {
        if item.owner.is_some() && item.owner != sight {
            item.conversation_id = None;
        }
    }
}
