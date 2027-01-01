//! A link that waits for a yes: who opened it is nobody, and sees nothing, until somebody of the
//! house who takes care of the people lets them in.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    Browser, BrowserId, ConversationId, InvitationId, PersonId, Role, Store, StoreError, browsers,
    people::found,
};

/// How long a request waits for its answer, when the link does not end before.
const WAITS: i64 = 24 * 60 * 60 * 1000;
/// Whoever decides is told of one link no more often than this.
const TOLD_AGAIN: i64 = 10 * 60 * 1000;

/// Somebody waiting to be let in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequest {
    pub id: String,
    pub name: String,
    pub at: i64,
}

/// What opening a link brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The link lets in without asking.
    NotAsking,
    /// It waits for a yes. `tell` names who is to be told, unless they were just told.
    Waiting { tell: Option<PersonId> },
    /// As many as the link lets in are already waiting.
    Taken,
}

/// Who came in by a link, and who made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameIn {
    pub person: PersonId,
    pub name: String,
    pub browser: BrowserId,
    pub device: String,
    pub tell: PersonId,
}

impl Store {
    /// Says who made an invitation, and whether it waits for a yes.
    ///
    /// # Errors
    ///
    /// Fails when there is no such invitation.
    pub async fn mark_invitation(
        &self,
        id: InvitationId,
        made_by: PersonId,
        asks: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE invitations SET made_by = ?2, asks = ?3 WHERE id = ?1";
            found(
                connection.execute(sql, params![id, made_by, asks])?,
                "invitation",
            )
        };
        self.writer.write(change).await
    }

    /// Who made the invitation of this token, the owner when nobody is written there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn invitation_maker(&self, invited: [u8; 32]) -> Result<PersonId, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT made_by FROM invitations WHERE token_hash = ?1";
            let made: Option<Option<PersonId>> = connection
                .query_row(sql, [invited], |row| row.get(0))
                .optional()?;
            Ok(made.flatten().unwrap_or_else(PersonId::owner))
        })
        .await
    }

    /// Notes a request to come in by a link that waits for a yes. The one asking keeps the token
    /// with the hash `token_hash`, which opens nothing until then.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn ask_to_join(
        &self,
        invited: [u8; 32],
        id: String,
        name: String,
        token_hash: [u8; 32],
        browser: String,
        at: i64,
    ) -> Result<Asked, StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM join_requests WHERE ends_at <= ?1", [at])?;
            let sql = "SELECT id, asks, ends_at, places - used, made_by, told_at
                FROM invitations WHERE token_hash = ?1 AND ends_at > ?2 AND used < places";
            let link = connection
                .query_row(sql, params![invited, at], |row| {
                    Ok((
                        row.get::<_, InvitationId>(0)?,
                        row.get::<_, bool>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, u32>(3)?,
                        row.get::<_, Option<PersonId>>(4)?,
                        row.get::<_, i64>(5)?,
                    ))
                })
                .optional()?;
            let Some((link, true, ends_at, places, made_by, told_at)) = link else {
                return Ok(Asked::NotAsking);
            };
            let sql = "SELECT count(*) FROM join_requests WHERE invitation = ?1";
            let waiting: u32 = connection.query_row(sql, [&link], |row| row.get(0))?;
            if waiting >= places {
                return Ok(Asked::Taken);
            }
            let sql = "INSERT INTO join_requests
                    (id, invitation, name, token_hash, browser, at, ends_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
            let ends = ends_at.min(at + WAITS);
            let kept = params![id, link, name, token_hash, browser, at, ends];
            connection.execute(sql, kept)?;
            let tell =
                (told_at <= at - TOLD_AGAIN).then(|| made_by.unwrap_or_else(PersonId::owner));
            if tell.is_some() {
                let sql = "UPDATE invitations SET told_at = ?2 WHERE id = ?1";
                connection.execute(sql, params![link, at])?;
            }
            Ok(Asked::Waiting { tell })
        };
        self.writer.write(change).await
    }

    /// Whether the token with this hash still waits for its answer.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_waiting_to_join(
        &self,
        token_hash: [u8; 32],
        at: i64,
    ) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM join_requests
                WHERE token_hash = ?1 AND ends_at > ?2)";
            Ok(connection.query_row(sql, params![token_hash, at], |row| row.get(0))?)
        })
        .await
    }

    /// Who waits, the first to ask first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn join_requests(&self, at: i64) -> Result<Vec<JoinRequest>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT id, name, at FROM join_requests WHERE ends_at > ?1 ORDER BY at, id";
            let mut requests = connection
                .prepare_cached(sql)?
                .query_map([at], |row| {
                    Ok(JoinRequest {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        at: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for one in &mut requests {
                mask.hide(&mut one.name);
            }
            Ok(requests)
        })
        .await
    }

    /// Lets in who waits, spending a place of their link, or turns them away. A link for one
    /// person that was refused is over. Returns who came in.
    ///
    /// # Errors
    ///
    /// Fails when the request was answered or ended, or the link was taken back.
    pub async fn answer_join(
        &self,
        id: String,
        yes: bool,
        at: i64,
        expired: i64,
    ) -> Result<Option<CameIn>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT r.invitation, r.name, r.token_hash, r.browser, i.role,
                    i.conversation_id, i.places, i.made_by
                FROM join_requests r JOIN invitations i ON i.id = r.invitation
                WHERE r.id = ?1 AND r.ends_at > ?2 AND i.ends_at > ?2 AND i.used < i.places";
            let request = connection
                .query_row(sql, params![id, at], |row| {
                    Ok((
                        row.get::<_, InvitationId>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, [u8; 32]>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Role>(4)?,
                        row.get::<_, Option<ConversationId>>(5)?,
                        row.get::<_, u32>(6)?,
                        row.get::<_, Option<PersonId>>(7)?,
                    ))
                })
                .optional()?;
            let (link, name, token_hash, browser, role, guest_of, places, made_by) =
                request.ok_or(StoreError::NotFound("request"))?;
            connection.execute("DELETE FROM join_requests WHERE id = ?1", [&id])?;
            if !yes {
                if places == 1 {
                    connection.execute("DELETE FROM invitations WHERE id = ?1", [&link])?;
                }
                return Ok(None);
            }
            let sql = "UPDATE invitations SET used = used + 1 WHERE id = ?1";
            connection.execute(sql, [&link])?;
            connection.execute("DELETE FROM invitations WHERE used >= places", [])?;
            let person = PersonId::random();
            let sql = "INSERT INTO people (id, name, role, joined_at, seen_at, guest_of)
                VALUES (?1, ?2, ?3, ?4, ?4, ?5)";
            connection.execute(sql, params![person, name, role, at, guest_of])?;
            let browser = Browser {
                id: BrowserId::random(),
                name: browser,
                seen_at: at,
                person_id: person.clone(),
                extension: false,
                anywhere: false,
            };
            browsers::add(connection, token_hash, &browser, expired)?;
            Ok(Some(CameIn {
                person,
                name,
                browser: browser.id,
                device: browser.name,
                tell: made_by.unwrap_or_else(PersonId::owner),
            }))
        };
        self.writer.write(change).await
    }
}
