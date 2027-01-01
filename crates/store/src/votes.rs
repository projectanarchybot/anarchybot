//! Votes put under a message: one choice or several, open or secret, until an end. Who voted for
//! what in a secret one never leaves this file.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    Card, ConversationId, MessageId, NewMessage, PersonId, Store, StoreError, TurnId, VoteId,
    conversations, group_pages, items,
};

/// What a new vote asks and how it is answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoteRules {
    pub question: String,
    pub options: Vec<String>,
    pub several: bool,
    pub secret: bool,
    pub ends_at: i64,
}

/// One answer of a vote, as one person is told it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub text: String,
    pub votes: u32,
    /// Whoever asks chose it.
    pub mine: bool,
    /// The others who chose it. Empty in a secret vote; absent names are of who has none.
    pub names: Vec<String>,
}

/// A vote as one person is told it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteTally {
    pub id: VoteId,
    pub question: String,
    pub choices: Vec<Choice>,
    pub several: bool,
    pub secret: bool,
    pub ends_at: i64,
    pub closed: bool,
}

/// How many of the latest votes of a conversation a bot reads.
const LATEST: u32 = 3;

impl Store {
    /// Keeps a vote a person opened, with the message that carries it, which asks no bot for an
    /// answer. `false` when that message had already arrived.
    ///
    /// # Errors
    ///
    /// Fails when the person may not write there, or the database cannot be written.
    pub async fn open_vote(
        &self,
        conversation_id: ConversationId,
        message: NewMessage,
        id: VoteId,
        rules: VoteRules,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let asker = conversations::author(&message).to_owned();
            let sent = conversations::receive(connection, &conversation_id, &message, &[], &asker)?;
            if sent == conversations::Sent::Repeated {
                return Ok(false);
            }
            let sql = "SELECT seq FROM messages WHERE id = ?1";
            let seq: i64 = connection.query_row(sql, [&message.id], |row| row.get(0))?;
            keep(connection, &conversation_id, seq, &id, &rules)?;
            let card = items::written(&Card {
                vote: Some(id.clone()),
                ..Card::default()
            });
            let sql = "UPDATE messages SET card = ?2 WHERE seq = ?1";
            connection.execute(sql, params![seq, card])?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Puts a vote under the answer a turn is writing, in the place of one put before. `None`
    /// when the turn no longer writes one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_vote(
        &self,
        turn: TurnId,
        id: VoteId,
        rules: VoteRules,
    ) -> Result<Option<(ConversationId, MessageId, Card)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT m.conversation_id, m.seq FROM turns t JOIN messages m
                    ON m.seq = t.answer WHERE t.id = ?1 AND t.state = 'running'";
            let found: Option<(ConversationId, i64)> = connection
                .query_row(sql, [turn.0], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            let Some((conversation_id, seq)) = found else {
                return Ok(None);
            };
            connection.execute("DELETE FROM votes WHERE message = ?1", [seq])?;
            keep(connection, &conversation_id, seq, &id, &rules)?;
            let sql = "UPDATE messages SET card = json_set(ifnull(card, '{}'), '$.vote', ?2)
                WHERE seq = ?1 RETURNING id, card";
            let (message_id, card) = connection.query_row(sql, params![seq, id], |row| {
                let card = items::json::<Card>(row, 1)?.unwrap_or_default();
                Ok((row.get(0)?, card))
            })?;
            Ok(Some((conversation_id, message_id, card)))
        };
        self.writer.write(change).await
    }

    /// A vote of a conversation as `person` sees it; with no person, as a bot does.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has no such vote.
    pub async fn vote(
        &self,
        conversation_id: ConversationId,
        id: VoteId,
        person: Option<PersonId>,
        at: i64,
    ) -> Result<VoteTally, StoreError> {
        let mask = self.mask();
        let mut tally = self
            .read(move |connection| tally(connection, &conversation_id, &id, person.as_ref(), at))
            .await?;
        mask.tally(&mut tally);
        Ok(tally)
    }

    /// The latest votes of a conversation, the newest first, as a bot is told them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn latest_votes(
        &self,
        conversation_id: ConversationId,
        at: i64,
    ) -> Result<Vec<VoteTally>, StoreError> {
        let mask = self.mask();
        let mut tallies = self
            .read(move |connection| {
                let sql = "SELECT id FROM votes WHERE conversation_id = ?1
                    ORDER BY message DESC LIMIT ?2";
                let ids = connection
                    .prepare_cached(sql)?
                    .query_map(params![conversation_id, LATEST], |row| row.get(0))?
                    .collect::<rusqlite::Result<Vec<VoteId>>>()?;
                ids.iter()
                    .map(|id| tally(connection, &conversation_id, id, None, at))
                    .collect::<Result<Vec<_>, StoreError>>()
            })
            .await?;
        tallies.iter_mut().for_each(|one| mask.tally(one));
        Ok(tallies)
    }

    /// What `person` votes for now, in the place of what they had; nothing takes it back.
    ///
    /// # Errors
    ///
    /// Fails when the vote ended, the person may not write there, or a choice is not one of it.
    pub async fn cast_vote(
        &self,
        conversation_id: ConversationId,
        id: VoteId,
        person: PersonId,
        choices: Vec<u32>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            group_pages::may_write(connection, &conversation_id, person.as_str())?;
            let sql = "SELECT json_array_length(options), several, ends_at <= ?3 FROM votes
                WHERE id = ?1 AND conversation_id = ?2";
            let found: Option<(u32, bool, bool)> = connection
                .query_row(sql, params![id, conversation_id, at], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .optional()?;
            let (count, several, closed) = found.ok_or(StoreError::NotFound("vote"))?;
            if closed {
                return Err(StoreError::Refused("this vote has ended".to_owned()));
            }
            if (!several && choices.len() > 1) || choices.iter().any(|one| *one >= count) {
                return Err(StoreError::Refused("this is no answer of it".to_owned()));
            }
            let sql = "DELETE FROM ballots WHERE vote = ?1 AND person = ?2";
            connection.execute(sql, params![id, person])?;
            let sql = "INSERT OR IGNORE INTO ballots (vote, person, choice) VALUES (?1, ?2, ?3)";
            for choice in &choices {
                connection.execute(sql, params![id, person, choice])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}

fn keep(
    connection: &Connection,
    conversation_id: &ConversationId,
    seq: i64,
    id: &VoteId,
    rules: &VoteRules,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO votes
            (id, conversation_id, message, question, options, several, secret, ends_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
    connection.execute(
        sql,
        params![
            id,
            conversation_id,
            seq,
            rules.question,
            items::written(&rules.options),
            rules.several,
            rules.secret,
            rules.ends_at
        ],
    )?;
    Ok(())
}

fn tally(
    connection: &Connection,
    conversation_id: &ConversationId,
    id: &VoteId,
    person: Option<&PersonId>,
    at: i64,
) -> Result<VoteTally, StoreError> {
    let sql = "SELECT question, options, several, secret, ends_at FROM votes
        WHERE id = ?1 AND conversation_id = ?2";
    let found: Option<(String, Vec<String>, bool, bool, i64)> = connection
        .prepare_cached(sql)?
        .query_row(params![id, conversation_id], |row| {
            Ok((
                row.get(0)?,
                conversations::listed(row, 1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .optional()?;
    let (question, options, several, secret, ends_at) =
        found.ok_or(StoreError::NotFound("vote"))?;
    let mut choices: Vec<Choice> = options
        .into_iter()
        .map(|text| Choice {
            text,
            votes: 0,
            mine: false,
            names: Vec::new(),
        })
        .collect();
    // A name of a person is read only where it may be told.
    let sql = "SELECT b.choice, b.person, iif(?2, NULL, p.name) FROM ballots b
        LEFT JOIN people p ON p.id = b.person WHERE b.vote = ?1 ORDER BY p.name";
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query(params![id, secret])?;
    while let Some(row) = rows.next()? {
        let choice: u32 = row.get(0)?;
        let Some(found) = choices.get_mut(choice as usize) else {
            continue;
        };
        found.votes += 1;
        let voter: PersonId = row.get(1)?;
        if person == Some(&voter) {
            found.mine = true;
        } else if let Some(name) = row.get::<_, Option<String>>(2)?
            && !name.is_empty()
        {
            found.names.push(name);
        }
    }
    Ok(VoteTally {
        id: id.clone(),
        question,
        choices,
        several,
        secret,
        ends_at,
        closed: ends_at <= at,
    })
}
