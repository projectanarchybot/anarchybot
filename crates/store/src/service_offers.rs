//! The services a bot offered to link, each to one person in one conversation: what is shown,
//! what they said, and which not to offer them again.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{AgentId, ConversationId, MessageId, PersonId, Store, StoreError};

/// Said on this many different days, a service is no longer offered until the person looks for it.
const DAYS_OF_NO: u32 = 2;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// A card waiting under an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceOffer {
    pub message_id: MessageId,
    pub agent_id: AgentId,
    pub service: String,
}

#[derive(Debug, Clone)]
pub struct NewServiceOffer {
    pub message_id: MessageId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    pub person_id: PersonId,
    pub service: String,
    /// The person named the service in what they wrote, which is looking for it.
    pub named: bool,
    pub at: i64,
}

/// Whether an offer was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKept {
    Kept,
    /// They said no to it here, or too often.
    Refused,
    /// The answer has one already.
    One,
}

/// An offer that was waiting for a service now linked, whose conversation goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resumed {
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    pub person_id: PersonId,
}

/// What linking a service closed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceLinked {
    /// Where a card went away, and whose.
    pub closed: Vec<(ConversationId, PersonId)>,
    pub resumed: Vec<Resumed>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn offer_service(&self, new: NewServiceOffer) -> Result<ServiceKept, StoreError> {
        self.writer
            .write(move |connection| Ok(keep(connection, &new)?))
            .await
    }

    /// The cards waiting for this person in a conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn service_offers(
        &self,
        conversation_id: ConversationId,
        person_id: PersonId,
    ) -> Result<Vec<ServiceOffer>, StoreError> {
        self.read(move |connection| Ok(waiting(connection, &conversation_id, &person_id)?))
            .await
    }

    /// What the person said of a card that is theirs: they are linking it, or not now. Gives the
    /// service; none when no such card waits.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_service_offer(
        &self,
        message_id: MessageId,
        person_id: PersonId,
        link: bool,
        at: i64,
    ) -> Result<Option<String>, StoreError> {
        let state = if link { "linking" } else { "later" };
        let change = move |connection: &Connection| {
            let sql = "UPDATE service_offers SET state = ?3, at = ?4
                WHERE message_id = ?1 AND person_id = ?2 AND state IN ('open', 'linking')
                RETURNING service";
            let mut statement = connection.prepare_cached(sql)?;
            let mut rows = statement.query(params![message_id, person_id, state, at])?;
            Ok(rows.next()?.map(|row| row.get(0)).transpose()?)
        };
        self.writer.write(change).await
    }

    /// The service was linked for `owner`, everybody's when none: its cards go away, and those
    /// whose button was pressed since `since` go on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn service_linked(
        &self,
        service: String,
        owner: Option<PersonId>,
        since: i64,
        at: i64,
    ) -> Result<ServiceLinked, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT conversation_id, agent_id, person_id, state = 'linking' AND at >= ?3
                FROM service_offers WHERE service = ?1 AND state IN ('open', 'linking')
                    AND (?2 IS NULL OR person_id = ?2)";
            let found = connection
                .prepare_cached(sql)?
                .query_map(params![service, owner, since], |row| {
                    let resumed = Resumed {
                        conversation_id: row.get(0)?,
                        agent_id: row.get(1)?,
                        person_id: row.get(2)?,
                    };
                    Ok((resumed, row.get::<_, bool>(3)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            // Linking it is looking for it: what was refused before counts no more.
            let sql = "UPDATE service_offers SET state = 'done', at = ?3
                WHERE service = ?1 AND state <> 'done' AND (?2 IS NULL OR person_id = ?2)";
            connection
                .prepare_cached(sql)?
                .execute(params![service, owner, at])?;
            let mut linked = ServiceLinked::default();
            for (one, goes_on) in found {
                let place = (one.conversation_id.clone(), one.person_id.clone());
                if !linked.closed.contains(&place) {
                    linked.closed.push(place);
                }
                if goes_on {
                    linked.resumed.push(one);
                }
            }
            Ok(linked)
        };
        self.writer.write(change).await
    }
}

fn keep(connection: &Connection, new: &NewServiceOffer) -> rusqlite::Result<ServiceKept> {
    let sql = "SELECT EXISTS (SELECT 1 FROM service_offers WHERE person_id = ?1 AND service = ?2
            AND conversation_id = ?3 AND state = 'later')
        OR (NOT ?4 AND (SELECT count(DISTINCT at / ?5) FROM service_offers
            WHERE person_id = ?1 AND service = ?2 AND state = 'later') >= ?6)";
    let refused: bool = connection.prepare_cached(sql)?.query_row(
        params![
            new.person_id,
            new.service,
            new.conversation_id,
            new.named,
            DAY_MS,
            DAYS_OF_NO
        ],
        |row| row.get(0),
    )?;
    if refused {
        return Ok(ServiceKept::Refused);
    }
    let sql = "SELECT EXISTS (SELECT 1 FROM service_offers WHERE message_id = ?1)";
    let taken: bool = connection
        .prepare_cached(sql)?
        .query_row([&new.message_id], |row| row.get(0))?;
    if taken {
        return Ok(ServiceKept::One);
    }
    // One card of a service at a time in a conversation: the later one stands.
    let sql = "UPDATE service_offers SET state = 'done', at = ?4
        WHERE person_id = ?1 AND service = ?2 AND conversation_id = ?3
            AND state IN ('open', 'linking')";
    connection.prepare_cached(sql)?.execute(params![
        new.person_id,
        new.service,
        new.conversation_id,
        new.at
    ])?;
    let sql = "INSERT INTO service_offers
            (message_id, conversation_id, agent_id, person_id, service, at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
    connection.prepare_cached(sql)?.execute(params![
        new.message_id,
        new.conversation_id,
        new.agent_id,
        new.person_id,
        new.service,
        new.at
    ])?;
    Ok(ServiceKept::Kept)
}

pub(crate) fn waiting(
    connection: &Connection,
    conversation_id: &ConversationId,
    person_id: &PersonId,
) -> rusqlite::Result<Vec<ServiceOffer>> {
    let sql = "SELECT message_id, agent_id, service FROM service_offers
        WHERE conversation_id = ?1 AND person_id = ?2 AND state IN ('open', 'linking')";
    connection
        .prepare_cached(sql)?
        .query_map(params![conversation_id, person_id], |row| {
            Ok(ServiceOffer {
                message_id: row.get(0)?,
                agent_id: row.get(1)?,
                service: row.get(2)?,
            })
        })?
        .collect()
}
