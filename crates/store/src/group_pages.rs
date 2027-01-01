//! How one group is: what its bots are told, who writes there, its picture and which of its bots
//! are stopped in it. Only a conversation of two bots or more has any of it.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{AgentId, ConversationId, PersonId, Store, StoreError, TurnId, group_facts};

/// What makes a conversation a group, `?1` being its id.
const IS_GROUP: &str = "(SELECT count(*) FROM participants WHERE conversation_id = ?1) > 1";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupPage {
    pub told: String,
    /// Absent while everybody writes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub writers: Option<Vec<PersonId>>,
    /// The bots stopped in this group.
    pub stopped: Vec<AgentId>,
    /// When its picture was kept. Absent without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<i64>,
}

#[derive(Debug, Default)]
pub struct GroupTurn {
    /// What its people tell every bot of it.
    pub told: String,
    pub stopped: Vec<AgentId>,
    /// More than one person could be reading it.
    pub shared: bool,
    /// A bot besides the one about to run is in it: the same before and after that one joins,
    /// so a process started ahead of its turn is offered what the turn is.
    pub with_others: bool,
    /// This turn already told something apart.
    pub told_apart: bool,
}

impl Store {
    /// What a turn about to run is told of its group. Empty where there is only one bot.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn group_turn(
        &self,
        conversation_id: ConversationId,
        turn: Option<TurnId>,
        agent_id: AgentId,
    ) -> Result<GroupTurn, StoreError> {
        let mask = self.mask();
        let mut group = self
            .read(move |connection| {
                let sql = format!(
                    "SELECT {IS_GROUP},
                        (SELECT told FROM group_pages WHERE conversation_id = ?1),
                        EXISTS (SELECT 1 FROM apart_answers WHERE turn = ?2),
                        (SELECT count(*) FROM people WHERE removed_at IS NULL) > 1,
                        EXISTS (SELECT 1 FROM participants
                            WHERE conversation_id = ?1 AND agent_id <> ?3)"
                );
                let turn = turn.map(|turn| turn.0);
                let row = connection.prepare_cached(&sql)?.query_row(
                    params![conversation_id, turn, agent_id],
                    |row| {
                        Ok((
                            row.get::<_, bool>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                        ))
                    },
                )?;
                let (group, told, told_apart, people, with_others) = row;
                if !group {
                    return Ok(GroupTurn {
                        with_others,
                        ..GroupTurn::default()
                    });
                }
                let mut told = told.unwrap_or_default();
                for fact in group_facts::read(connection, &conversation_id)? {
                    if !told.is_empty() {
                        told.push('\n');
                    }
                    told.push_str(&fact.text);
                }
                Ok(GroupTurn {
                    with_others,
                    told,
                    stopped: stopped(connection, &conversation_id)?,
                    shared: people,
                    told_apart,
                })
            })
            .await?;
        mask.hide(&mut group.told);
        Ok(group)
    }

    /// # Errors
    ///
    /// Fails when there is no such group, or the database cannot be written.
    pub async fn tell_group(
        &self,
        conversation_id: ConversationId,
        told: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            group(connection, &conversation_id)?;
            let sql = "INSERT INTO group_pages (conversation_id, told) VALUES (?1, ?2)
                ON CONFLICT (conversation_id) DO UPDATE SET told = ?2";
            connection.execute(sql, params![conversation_id, told])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps the group to these people, or with `None` lets everybody write again.
    ///
    /// # Errors
    ///
    /// Fails when there is no such group, when nobody would be left to write, or when one of
    /// them is not in.
    pub async fn set_writers(
        &self,
        conversation_id: ConversationId,
        writers: Option<Vec<PersonId>>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            group(connection, &conversation_id)?;
            if writers.as_ref().is_some_and(Vec::is_empty) {
                return Err(StoreError::Refused("choose who writes here".to_owned()));
            }
            let sql = "SELECT EXISTS (SELECT 1 FROM people WHERE id = ?1 AND removed_at IS NULL)";
            for person in writers.iter().flatten() {
                if !connection.query_row(sql, [person], |row| row.get::<_, bool>(0))? {
                    return Err(StoreError::NotFound("person"));
                }
            }
            let written = writers.as_ref().map(|writers| {
                serde_json::Value::from_iter(writers.iter().map(ToString::to_string)).to_string()
            });
            let sql = "INSERT INTO group_pages (conversation_id, writers) VALUES (?1, ?2)
                ON CONFLICT (conversation_id) DO UPDATE SET writers = ?2";
            connection.execute(sql, params![conversation_id, written])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps the picture of a group, or with `None` takes it away.
    ///
    /// # Errors
    ///
    /// Fails when there is no such group, or the database cannot be written.
    pub async fn set_group_photo(
        &self,
        conversation_id: ConversationId,
        photo: Option<Vec<u8>>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            group(connection, &conversation_id)?;
            // `taken` only grows, so that a screen never shows a picture it kept of before.
            let sql = "INSERT INTO group_pages (conversation_id, photo, taken)
                VALUES (?1, ?2, iif(?2 IS NULL, NULL, ?3))
                ON CONFLICT (conversation_id) DO UPDATE SET photo = ?2,
                    taken = iif(?2 IS NULL, NULL, max(?3, ifnull(taken, 0) + 1))";
            connection.execute(sql, params![conversation_id, photo, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn group_photo(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT photo FROM group_pages WHERE conversation_id = ?1";
            let photo = connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))
                .optional()?;
            Ok(photo.flatten())
        })
        .await
    }

    /// Who of the conversation answers nothing there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn stopped_here(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<AgentId>, StoreError> {
        self.read(move |connection| Ok(stopped(connection, &conversation_id)?))
            .await
    }

    /// Stops a bot in one group only, or lets it work there again.
    ///
    /// # Errors
    ///
    /// Fails when the bot is not in this group.
    pub async fn stop_here(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        stopped: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            group(connection, &conversation_id)?;
            let sql = "UPDATE participants SET stopped = ?3
                WHERE conversation_id = ?1 AND agent_id = ?2";
            match connection.execute(sql, params![conversation_id, agent_id, stopped])? {
                0 => Err(StoreError::NotFound("bot of this group")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }
}

/// The page of a conversation that is a group, as kept.
pub(crate) fn of_group(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Option<GroupPage>> {
    let sql = format!("SELECT {IS_GROUP}");
    let group: bool = connection
        .prepare_cached(&sql)?
        .query_row([conversation_id], |row| row.get(0))?;
    if !group {
        return Ok(None);
    }
    let sql = "SELECT told, writers, taken FROM group_pages WHERE conversation_id = ?1";
    let kept = connection
        .prepare_cached(sql)?
        .query_row([conversation_id], |row| {
            let writers: Option<String> = row.get(1)?;
            Ok((row.get(0)?, writers, row.get(2)?))
        })
        .optional()?;
    let (told, writers, photo) = kept.unwrap_or_default();
    Ok(Some(GroupPage {
        told,
        writers: writers.map(|writers| listed(&writers)),
        stopped: stopped(connection, conversation_id)?,
        photo,
    }))
}

fn listed(writers: &str) -> Vec<PersonId> {
    let writers: Vec<String> = serde_json::from_str(writers).unwrap_or_default();
    writers
        .iter()
        .filter_map(|writer| writer.parse().ok())
        .collect()
}

/// Refuses what is not a group.
pub(crate) fn group(connection: &Connection, id: &ConversationId) -> Result<(), StoreError> {
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM conversations WHERE id = ?1 AND removed_at IS NULL)
            AND {IS_GROUP}"
    );
    match connection.query_row(&sql, [id], |row| row.get(0))? {
        true => Ok(()),
        false => Err(StoreError::NotFound("group")),
    }
}

/// Refuses a message of a person who was not chosen to write in this group.
pub(crate) fn may_write(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &str,
) -> Result<(), StoreError> {
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM group_pages g WHERE g.conversation_id = ?1
            AND g.writers IS NOT NULL AND {IS_GROUP}
            AND ?2 NOT IN (SELECT value FROM json_each(g.writers)))"
    );
    let kept_out: bool = connection
        .prepare_cached(&sql)?
        .query_row(params![conversation_id, person], |row| row.get(0))?;
    match kept_out {
        false => Ok(()),
        true => Err(StoreError::Refused(
            "only some people write in this group".to_owned(),
        )),
    }
}

pub(crate) fn stopped(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Vec<AgentId>> {
    let sql = "SELECT agent_id FROM participants WHERE conversation_id = ?1 AND stopped
        ORDER BY position";
    let mut query = connection.prepare_cached(sql)?;
    let stopped = query.query_map([conversation_id], |row| row.get(0))?;
    stopped.collect()
}
