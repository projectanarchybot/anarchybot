//! How long what a person is asked waits, the e-mail about a long wait, and the codes by which a
//! serious request is answered from a chat.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{ApprovalId, Asked, PersonId, Store, StoreError, TurnId, Weight, approvals, asker};

/// A wait this long is worth an e-mail, or half the time there is, when that is shorter.
const MAIL_AFTER_MS: i64 = 60 * 60 * 1000;
/// How long a code can be typed.
const CODE_LASTS_MS: i64 = 5 * 60 * 1000;
/// Wrong codes a person may type for one request, however many times they ask for a code.
const CODE_TRIES: u32 = 5;

/// When the e-mail about a request is due.
const DUE: &str = "a.asked_at + min(?1, (a.expires_at - a.asked_at) / 2)";
/// The requests an e-mail may still be sent about.
const MAILABLE: &str = "FROM approvals a JOIN turns t ON t.id = a.turn
    JOIN conversations c ON c.id = a.conversation_id
    JOIN request_waits w ON w.person_id = t.asker AND w.mail
    WHERE a.answer IS NULL AND NOT a.mailed AND c.unkept_of IS NULL";

/// What a person chose about what they are asked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestWaits {
    /// In milliseconds. Absent: as the server does by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lasts: Option<i64>,
    pub mail: bool,
}

/// What came of a code typed in a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeTried {
    /// The person was shown no code: what they typed is a message like any other.
    NoneShown,
    /// It can be used no more: a new one is shown in the program.
    Over,
    Wrong {
        left: u32,
    },
    Right(ApprovalId),
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn request_waits(&self, person: PersonId) -> Result<RequestWaits, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT lasts, mail FROM request_waits WHERE person_id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&person], |row| {
                    Ok(RequestWaits {
                        lasts: row.get(0)?,
                        mail: row.get(1)?,
                    })
                })
                .optional()?;
            Ok(found.unwrap_or_default())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_request_waits(
        &self,
        person: PersonId,
        waits: RequestWaits,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO request_waits (person_id, lasts, mail) VALUES (?1, ?2, ?3)
                ON CONFLICT (person_id) DO UPDATE SET lasts = ?2, mail = ?3";
            connection.execute(sql, params![person, waits.lasts, waits.mail])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// How long what is asked in `turn` waits, when whom it answers chose it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn request_lasts(&self, turn: TurnId) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let person = asker::now(connection, turn)?;
            let sql = "SELECT lasts FROM request_waits WHERE person_id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([person], |row| row.get(0))
                .optional()?;
            Ok(found.flatten())
        })
        .await
    }

    /// When the next e-mail about a long wait is due.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_request_mail(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = format!("SELECT min({DUE}) {MAILABLE}");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([MAIL_AFTER_MS], |row| row.get(0))?)
        })
        .await
    }

    /// The requests whose e-mail is due, each with whom it is for, now counted as sent: at most
    /// one e-mail is ever sent about one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_request_mails(&self, at: i64) -> Result<Vec<(PersonId, Asked)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!("SELECT t.asker, a.id {MAILABLE} AND {DUE} <= ?2");
            let due = connection
                .prepare_cached(&sql)?
                .query_map(params![MAIL_AFTER_MS, at], |row| {
                    Ok((row.get::<_, PersonId>(0)?, row.get::<_, ApprovalId>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let sql = "UPDATE approvals SET mailed = 1 WHERE id = ?1";
            let mut mailed = Vec::with_capacity(due.len());
            for (person, id) in due {
                connection.prepare_cached(sql)?.execute([&id])?;
                mailed.push((person, approvals::one(connection, &id)?));
            }
            Ok(mailed)
        };
        self.writer.write(change).await
    }

    /// The code the person types in a chat to say yes to a serious request that waits, and until
    /// when. The one still standing, or `fresh`. None when they have no chat or typed too many
    /// wrong ones.
    ///
    /// # Errors
    ///
    /// Fails when there is no such request waiting that takes a code, or the database cannot be
    /// written.
    pub async fn chat_code(
        &self,
        id: ApprovalId,
        person: PersonId,
        fresh: String,
        at: i64,
    ) -> Result<Option<(String, i64)>, StoreError> {
        let change = move |connection: &Connection| {
            let asked = approvals::one(connection, &id)?.approval;
            if asked.answer.is_some()
                || asked.expires_at <= at
                || asked.weight != Weight::Hold
                || asked.kind.by_hand()
            {
                return Err(StoreError::NotFound("request"));
            }
            let sql = "SELECT EXISTS (SELECT 1 FROM chats WHERE person_id = ?1)";
            if !connection.query_row(sql, [&person], |row| row.get(0))? {
                return Ok(None);
            }
            let sql = "INSERT INTO chat_codes (approval_id, person_id, code, expires_at, tries)
                VALUES (?1, ?2, ?3, ?4, ?5)
                ON CONFLICT (approval_id, person_id) DO UPDATE SET code = ?3, expires_at = ?4
                    WHERE code IS NULL OR expires_at <= ?6";
            connection.execute(
                sql,
                params![id, person, fresh, at + CODE_LASTS_MS, CODE_TRIES, at],
            )?;
            let sql = "SELECT code, expires_at FROM chat_codes
                WHERE approval_id = ?1 AND person_id = ?2 AND tries > 0";
            Ok(connection
                .query_row(sql, params![id, person], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?)
        };
        self.writer.write(change).await
    }

    /// Takes six digits a person typed in a chat. A right one is used up; a wrong one costs a try
    /// of every code they could have meant.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn try_chat_code(
        &self,
        person: PersonId,
        typed: String,
        at: i64,
    ) -> Result<CodeTried, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT approval_id, code, expires_at > ?2 AND tries > 0, tries
                FROM chat_codes WHERE person_id = ?1";
            let shown = connection
                .prepare_cached(sql)?
                .query_map(params![person, at], |row| {
                    Ok((
                        row.get::<_, ApprovalId>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, bool>(2)?,
                        row.get::<_, u32>(3)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if shown.is_empty() {
                return Ok(CodeTried::NoneShown);
            }
            let right = shown
                .iter()
                .find(|(_, code, stands, _)| *stands && code.as_deref() == Some(typed.as_str()));
            if let Some((id, ..)) = right {
                let sql = "UPDATE chat_codes SET code = NULL
                    WHERE approval_id = ?1 AND person_id = ?2";
                connection.execute(sql, params![id, person])?;
                return Ok(CodeTried::Right(id.clone()));
            }
            let left = shown
                .iter()
                .filter(|(_, _, stands, _)| *stands)
                .map(|(.., tries)| tries.saturating_sub(1))
                .min();
            let Some(left) = left else {
                return Ok(CodeTried::Over);
            };
            let sql = "UPDATE chat_codes SET tries = max(tries - 1, 0),
                    code = CASE WHEN tries <= 1 THEN NULL ELSE code END
                WHERE person_id = ?1 AND expires_at > ?2";
            connection.execute(sql, params![person, at])?;
            Ok(CodeTried::Wrong { left })
        };
        self.writer.write(change).await
    }
}
