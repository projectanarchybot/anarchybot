//! What a long conversation keeps beside its messages: where the person stopped, where one can
//! jump to, and the message that seemed to be of another subject.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ApartAnswer, Attachment, Chosen, Conversation, ConversationId, GroupPage, MessageId,
    ModelChange, NewMessage, PersonId, Scheduled, ServiceOffer, Store, StoreError, Trip, Unseen,
    apart_answers, attachments, conversations, conversing, favourites::favourites, group_pages,
    model_changes, pins, read_marks, scheduled::scheduled, service_offers, turns::enqueue,
};

/// Where a person stopped in a conversation that rested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recap {
    pub text: String,
    /// When that was.
    pub at: i64,
    /// The last message it covers: what follows is new.
    pub after: MessageId,
}

/// What a person is shown of a conversation beside its messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LongView {
    pub recap: Option<Recap>,
    /// The message of this person that waits for them to say whether it is of another subject.
    pub offer: Option<MessageId>,
    /// The conversation this one was separated from, with its title.
    pub from: Option<(ConversationId, String)>,
    /// What left this one to a side subject and came back.
    pub trips: Vec<Trip>,
    /// The messages pinned in it, the latest said first.
    pub pins: Vec<MessageId>,
    pub model_changes: Vec<ModelChange>,
    /// The conversation is this person's, who may then take away anything said in it.
    pub owned: bool,
    /// Those of this person among their favourites.
    pub favourites: Vec<MessageId>,
    /// What this person keeps for later here.
    pub scheduled: Vec<Scheduled>,
    /// The services offered to this person to link.
    pub service_offers: Vec<ServiceOffer>,
    /// What bots told only this person here.
    pub apart: Vec<ApartAnswer>,
    /// Present where there is more than one bot.
    pub group: Option<GroupPage>,
    /// What this person missed, offered for a while after they are back.
    pub missed: Option<Unseen>,
}

/// A place of a conversation one can jump to: what the person wrote after a pause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub message_id: MessageId,
    pub at: i64,
    pub text: String,
}

/// What a new message is compared with, to tell whether it is of another subject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoFar {
    pub last_at: i64,
    /// Whether the last thing a bot said ends in a question, which the message may answer.
    pub asked: bool,
    /// The title, where the person stopped and the latest messages.
    pub said: Vec<String>,
}

impl Store {
    /// `quiet_since`: a recap is only of what was left alone before it. `at` is now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn long_view(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        quiet_since: i64,
        at: i64,
    ) -> Result<LongView, StoreError> {
        let mask = self.mask();
        let read = move |connection: &Connection| -> Result<LongView, StoreError> {
            let sql = "SELECT m.id FROM conversations c JOIN messages m ON m.id = c.offered
                WHERE c.id = ?1 AND c.offer_open AND ifnull(m.person_id, 'owner') = ?2";
            let offer = connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, person], |row| row.get(0))
                .optional()?;
            let sql = "SELECT o.id, o.title FROM conversations c
                JOIN conversations o ON o.id = c.came_from AND o.removed_at IS NULL
                WHERE c.id = ?1";
            let from = connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            let sql = "SELECT EXISTS (SELECT 1 FROM conversations
                WHERE id = ?1 AND ifnull(owner, 'owner') = ?2)";
            let owned = connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, person], |row| row.get(0))?;
            Ok(LongView {
                apart: apart_answers::of(connection, &conversation_id, &person)?,
                group: group_pages::of_group(connection, &conversation_id)?,
                missed: read_marks::missed(connection, &conversation_id, &person, at)?,
                owned,
                recap: recap(connection, &conversation_id, &person, quiet_since)?,
                offer,
                from,
                trips: conversing::trips(connection, &conversation_id)?,
                pins: pins::pinned(connection, &conversation_id)?,
                model_changes: model_changes::of(connection, &conversation_id)?,
                favourites: favourites(connection, &conversation_id, &person)?,
                scheduled: scheduled(connection, &conversation_id, &person)?,
                service_offers: service_offers::waiting(connection, &conversation_id, &person)?,
            })
        };
        let mut view = self.read(read).await?;
        apart_answers::hide_all(&mask, &mut view.apart);
        if let Some(group) = &mut view.group {
            mask.hide(&mut group.told);
        }
        Ok(view)
    }

    /// The first message of the person after each pause of `pause_ms`, the latest first. The
    /// words that open a stretch are the simplest name it has: titles, summaries and reminders
    /// name the whole conversation, only some of it, or nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn topics(
        &self,
        conversation_id: ConversationId,
        pause_ms: i64,
        most: u32,
    ) -> Result<Vec<Topic>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, at, substr(text, 1, 80) FROM (SELECT seq, id, at, text,
                    agent_id IS NULL AND routine IS NULL AND automation IS NULL AND form IS NULL
                        AS written,
                    lag(at) OVER (ORDER BY seq) AS before
                FROM messages WHERE conversation_id = ?1)
                WHERE written AND text <> '' AND (before IS NULL OR at - before >= ?2)
                ORDER BY seq DESC LIMIT ?3";
            let topics = connection
                .prepare_cached(sql)?
                .query_map(params![conversation_id, pause_ms, most], |row| {
                    Ok(Topic {
                        message_id: row.get(0)?,
                        at: row.get(1)?,
                        text: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(topics)
        })
        .await
    }

    /// What a new message could be offered apart from. `None` where it is never offered: it was
    /// already, the conversation keeps nothing, runs a flow, has someone at work or waiting, or
    /// has fewer than `least` messages. Reads the latest `looked_at`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn so_far(
        &self,
        conversation_id: ConversationId,
        least: usize,
        looked_at: u32,
    ) -> Result<Option<SoFar>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT title FROM conversations c
                WHERE id = ?1 AND offered IS NULL AND unkept_of IS NULL AND removed_at IS NULL
                    AND NOT EXISTS (SELECT 1 FROM flow_runs WHERE conversation_id = c.id)
                    AND NOT EXISTS (SELECT 1 FROM turns WHERE conversation_id = c.id
                        AND state IN ('queued', 'running', 'waiting', 'limit', 'paused'))";
            let title: Option<String> = connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))
                .optional()?;
            let Some(title) = title else {
                return Ok(None);
            };
            let sql = "SELECT at, agent_id IS NOT NULL, text FROM messages
                WHERE conversation_id = ?1 AND text <> '' ORDER BY seq DESC LIMIT ?2";
            let latest = connection
                .prepare_cached(sql)?
                .query_map(params![conversation_id, looked_at], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, bool>(1)?, row.get(2)?))
                })?
                .collect::<rusqlite::Result<Vec<(i64, bool, String)>>>()?;
            let Some(&(last_at, ..)) = latest.first().filter(|_| latest.len() >= least) else {
                return Ok(None);
            };
            let asked = latest
                .iter()
                .find(|(_, by_bot, _)| *by_bot)
                .is_some_and(|(.., text)| text.trim_end().ends_with('?'));
            let sql = "SELECT recap FROM sessions WHERE conversation_id = ?1 AND recap IS NOT NULL";
            let mut said = connection
                .prepare_cached(sql)?
                .query_map([&conversation_id], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            said.push(title);
            said.extend(latest.into_iter().map(|(.., text)| text));
            Ok(Some(SoFar {
                last_at,
                asked,
                said,
            }))
        })
        .await
    }

    /// Keeps a message nobody is put in line to answer, and offers to take it apart.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hold(
        &self,
        conversation_id: ConversationId,
        message: NewMessage,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let asker = conversations::author(&message).to_owned();
            let sent = conversations::receive(connection, &conversation_id, &message, &[], &asker)?;
            let new = matches!(sent, conversations::Sent::New { .. });
            if new {
                let sql = "UPDATE conversations SET offered = ?2, offer_open = 1 WHERE id = ?1";
                connection.execute(sql, params![conversation_id, message.id])?;
            }
            Ok(new)
        };
        self.writer.write(change).await
    }

    /// The message held for this person, with the files that came with it. `None` once answered.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn held(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
    ) -> Result<Option<(NewMessage, Vec<Attachment>)>, StoreError> {
        self.read(move |connection| {
            let held = held(connection, &conversation_id, &message_id, &person)?;
            let files = match &held {
                Some(_) => attachments::given_with(connection, &conversation_id, &message_id)?,
                None => Vec::new(),
            };
            Ok(held.map(|message| (message, files)))
        })
        .await
    }

    /// Puts who answers the held message in line: where it was written, or in `apart`, a
    /// conversation of its own, which it moves to with its files and the two lines of where the
    /// person stopped. `false` when it no longer waits.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_held(
        &self,
        from: ConversationId,
        message_id: MessageId,
        person: PersonId,
        apart: Option<Conversation>,
        (answering, answered): (Vec<AgentId>, Option<Chosen>),
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let Some(message) = held(connection, &from, &message_id, &person)? else {
                return Ok(false);
            };
            let message = NewMessage {
                answered,
                ..message
            };
            close_offer(connection, &from)?;
            match apart {
                None => answer_here(connection, &from, &message, &answering)?,
                Some(to) => move_apart(connection, &from, to, &message, &answering)?,
            }
            Ok(true)
        };
        self.writer.write(change).await
    }
}

fn answer_here(
    connection: &Connection,
    conversation_id: &ConversationId,
    message: &NewMessage,
    answering: &[AgentId],
) -> rusqlite::Result<()> {
    let sql = "UPDATE messages SET answered_by = ?2, answered_why = ?3 WHERE id = ?1";
    let answered = message.answered.as_ref();
    connection.execute(
        sql,
        params![
            message.id,
            answered.map(|chosen| &chosen.agent_id),
            answered.map(|chosen| chosen.why)
        ],
    )?;
    let asker = conversations::author(message);
    for agent_id in answering {
        conversations::join(connection, conversation_id, agent_id)?;
        enqueue(connection, conversation_id, agent_id, asker)?;
    }
    Ok(())
}

fn move_apart(
    connection: &Connection,
    from: &ConversationId,
    conversation: Conversation,
    message: &NewMessage,
    answering: &[AgentId],
) -> Result<(), StoreError> {
    let files = attachments::given_with(connection, from, &message.id)?;
    // Its files reach the other one after it does, so what the search knows of them goes along.
    let carries: i64 = connection.query_row(
        "DELETE FROM messages WHERE id = ?1 RETURNING carries",
        [&message.id],
        |row| row.get(0),
    )?;
    let to = conversation.id.clone();
    if !conversations::create(connection, conversation, message, answering, None)? {
        return Err(StoreError::Taken);
    }
    // It is seen by who saw the one it came from. Where something was told only to who asks, what
    // the bots kept of the talk may hold it, and is not carried along.
    let sql = "UPDATE conversations SET came_from = ?2, carried = (SELECT recap
            FROM sessions WHERE conversation_id = ?2 AND asker = ?3 AND recap IS NOT NULL
                AND NOT EXISTS (SELECT 1 FROM apart_answers
                    WHERE conversation_id = ?2 AND person_id = ?3)
            ORDER BY recap_upto DESC LIMIT 1),
            owner = (SELECT owner FROM conversations WHERE id = ?2)
        WHERE id = ?1";
    let asker = conversations::author(message);
    connection.execute(sql, params![to, from, asker])?;
    for file in &files {
        let sql = "UPDATE attachments SET conversation_id = ?2 WHERE id = ?1";
        connection.execute(sql, params![file.id, to])?;
    }
    let sql = "UPDATE messages SET carries = ?2 WHERE id = ?1";
    connection.execute(sql, params![message.id, carries])?;
    Ok(())
}

/// Ends the wait of the message offered apart, when one waits.
pub(crate) fn close_offer(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<()> {
    let sql = "UPDATE conversations SET offer_open = 0 WHERE id = ?1 AND offer_open";
    connection.prepare_cached(sql)?.execute([conversation_id])?;
    Ok(())
}

/// The two lines a conversation was separated with.
pub(crate) fn carried(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT carried FROM conversations WHERE id = ?1";
    Ok(connection
        .prepare_cached(sql)?
        .query_row([conversation_id], |row| row.get(0))
        .optional()?
        .flatten())
}

fn held(
    connection: &Connection,
    conversation_id: &ConversationId,
    message_id: &MessageId,
    person: &PersonId,
) -> rusqlite::Result<Option<NewMessage>> {
    let sql = "SELECT m.at, m.text, m.person_id, ifnull(m.uses, '[]') FROM conversations c
        JOIN messages m ON m.id = c.offered AND m.conversation_id = c.id
        WHERE c.id = ?1 AND c.offer_open AND m.id = ?2 AND ifnull(m.person_id, 'owner') = ?3";
    connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, message_id, person], |row| {
            Ok(NewMessage {
                id: message_id.clone(),
                at: row.get(0)?,
                text: row.get(1)?,
                answered: None,
                by: row.get(2)?,
                quotes: Vec::new(),
                uses: conversations::listed(row, 3)?,
            })
        })
        .optional()
}

/// Only while nobody wrote after it, and only for whom it was made.
fn recap(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
    quiet_since: i64,
) -> rusqlite::Result<Option<Recap>> {
    let sql = "SELECT s.recap, m.at, m.id FROM sessions s JOIN messages m ON m.seq = s.recap_upto
        WHERE s.conversation_id = ?1 AND s.asker = ?2 AND s.recap IS NOT NULL AND m.at <= ?3
            AND NOT EXISTS (SELECT 1 FROM messages n WHERE n.conversation_id = ?1
                AND n.seq > s.recap_upto AND n.agent_id IS NULL AND n.routine IS NULL
                AND n.automation IS NULL AND n.form IS NULL)
        ORDER BY s.recap_upto DESC LIMIT 1";
    connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, person, quiet_since], |row| {
            Ok(Recap {
                text: row.get(0)?,
                at: row.get(1)?,
                after: row.get(2)?,
            })
        })
        .optional()
}
