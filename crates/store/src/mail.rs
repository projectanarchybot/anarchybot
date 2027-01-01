//! The e-mail accounts of each person, the drafts they see before anything is sent, what waits for
//! an answer and where messages were moved from. No message that arrived is kept.
//!
//! Every read takes whose it is, and nothing of another person is found or named: an account of
//! theirs is one that does not exist.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    AgentId, ConversationId, Happening, MAIL_ARRIVED, MailAccountId, MailDraftId, PersonId, Sealed,
    SourceError, Store, StoreError, automations,
    items::{json, written},
    people::found,
};

/// Moves older than this are not undone any more.
const MOVES_KEPT: i64 = 90 * 24 * 60 * 60 * 1000;

/// Where a server of e-mail is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailServer {
    pub host: String,
    pub port: u16,
}

/// An e-mail account a person linked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailAccount {
    pub id: MailAccountId,
    pub person_id: PersonId,
    pub name: String,
    pub address: String,
    pub user: String,
    pub imap: MailServer,
    pub smtp: MailServer,
    pub password: Sealed,
    /// It signs in with the person's Google login, and `password` holds nothing.
    pub google: bool,
    /// The same with a Microsoft login.
    pub microsoft: bool,
    /// The numbering of the inbox, and the last message of it that was looked at. Absent before
    /// the first look.
    pub uid_validity: Option<u32>,
    pub last_uid: Option<u32>,
    pub error: Option<SourceError>,
    pub signature: String,
    /// Another address of the person that the server accepted, empty when there is none.
    pub other_address: String,
    /// What is sent goes from the other address.
    pub use_other: bool,
}

impl MailAccount {
    /// The address what is sent comes from.
    #[must_use]
    pub fn sends_as(&self) -> &str {
        match self.use_other && !self.other_address.is_empty() {
            true => &self.other_address,
            false => &self.address,
        }
    }
}

/// A file that goes with a draft. Its bytes are read only to send it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MailDraftFile {
    pub seq: u32,
    pub name: String,
    pub bytes: i64,
}

/// A draft that waits to go, or did not go when it was its time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailHeld {
    pub id: MailDraftId,
    pub person_id: PersonId,
    pub to: Vec<String>,
    pub send_at: Option<i64>,
    pub chase_days: Option<u32>,
    /// It was being handed to the server: whether it went may not be known.
    pub leaving: bool,
    pub failed: Option<String>,
}

/// A message being written, that goes to no server before the person says so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailDraft {
    pub id: MailDraftId,
    #[serde(skip)]
    pub person_id: PersonId,
    pub account_id: MailAccountId,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_reply_to: Option<String>,
    #[serde(skip)]
    pub references: Vec<String>,
    /// The id of the message it answers, as the lists tell it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    /// The agent who wrote it last, and the conversation where it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    pub changed_at: i64,
    /// The signature of the account goes at the end.
    pub signed: bool,
    /// Who else had the message it answers, besides who the answer is for and the person.
    pub everyone: Vec<String>,
    pub files: Vec<MailDraftFile>,
}

#[derive(Default, Serialize, Deserialize)]
struct Recipients {
    to: Vec<String>,
    cc: Vec<String>,
    bcc: Vec<String>,
}

/// A message sent that nobody answered yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailAwaited {
    pub account_id: MailAccountId,
    pub message_id: String,
    pub recipient: String,
    /// The name written beside their address, empty when there was none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub subject: String,
    pub sent_at: i64,
    pub chase_at: i64,
}

/// Where a message was, and where it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailMove {
    pub message_id: String,
    pub from_folder: String,
    pub to_folder: String,
}

/// What an automation is told of a message that arrived.
#[derive(Debug, Clone)]
pub struct MailNews {
    /// Its `Message-ID`, which tells one the person moved back from one that is new.
    pub message_id: Option<String>,
    /// Tells it from the others, so that it fires once.
    pub key: String,
    pub data: Map<String, Value>,
}

/// What a look at the inbox of an account found.
#[derive(Debug, Clone, Default)]
pub struct MailLook {
    pub uid_validity: u32,
    pub last_uid: u32,
    pub news: Vec<MailNews>,
    /// The message ids that what arrived answers.
    pub answered: Vec<String>,
    /// Something of what arrived was not read anywhere yet.
    pub unread: bool,
}

const ACCOUNT: &str = "SELECT id, person_id, name, address, user, imap_host, imap_port, smtp_host,
    smtp_port, password_nonce, password, uid_validity, last_uid, error, signature, other_address,
    use_other, google,
    microsoft FROM mail_accounts";

const DRAFT: &str = "SELECT id, person_id, account_id, recipients, subject, text, in_reply_to,
    refs, changed_at, answers, agent_id, conversation_id, unsigned, everyone
    FROM mail_drafts WHERE person_id = ?1";

/// What a person may still change: one that waits to go is out of reach.
const AT_REST: &str = "send_at IS NULL";

impl Store {
    /// # Errors
    ///
    /// Fails when the person already has an account of this name.
    pub async fn add_mail_account(&self, account: MailAccount) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT 1 FROM mail_accounts WHERE person_id = ?1 AND name = ?2";
            let taken = connection
                .query_row(sql, params![account.person_id, account.name], |_| Ok(()))
                .optional()?;
            if taken.is_some() {
                return Err(StoreError::Refused(
                    "there is already an account of this name".to_owned(),
                ));
            }
            let sql = "INSERT INTO mail_accounts (id, person_id, name, address, user, imap_host,
                    imap_port, smtp_host, smtp_port, password_nonce, password, google, microsoft)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)";
            connection.execute(
                sql,
                params![
                    account.id,
                    account.person_id,
                    account.name,
                    account.address,
                    account.user,
                    account.imap.host,
                    account.imap.port,
                    account.smtp.host,
                    account.smtp.port,
                    account.password.nonce,
                    account.password.value,
                    account.google,
                    account.microsoft,
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The accounts of a person, or of everybody when none is named, which is for the clock.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_accounts(
        &self,
        person: Option<PersonId>,
    ) -> Result<Vec<MailAccount>, StoreError> {
        self.read(move |connection| {
            let sql = format!("{ACCOUNT} WHERE ?1 IS NULL OR person_id = ?1 ORDER BY name, id");
            Ok(connection
                .prepare_cached(&sql)?
                .query_map([person], account_of)?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// An account linked by a password of the app signs in with the account of its provider from
    /// now on, at the servers of `to`, and `to.password`, which is nothing sealed, takes the place
    /// of the password.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn mail_signs_in_by_login(&self, to: MailAccount) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_accounts SET user = ?2, imap_host = ?3, imap_port = ?4,
                smtp_host = ?5, smtp_port = ?6, password_nonce = ?7, password = ?8, google = ?9,
                microsoft = ?10, error = NULL WHERE id = ?1";
            let row = params![
                to.id,
                to.user,
                to.imap.host,
                to.imap.port,
                to.smtp.host,
                to.smtp.port,
                to.password.nonce,
                to.password.value,
                to.google,
                to.microsoft,
            ];
            connection.execute(sql, row)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Removes an account of a person, with its drafts, what it waited for and what it moved.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such account.
    pub async fn remove_mail_account(
        &self,
        person: PersonId,
        id: MailAccountId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM mail_accounts WHERE id = ?2 AND person_id = ?1";
            match connection.execute(sql, params![person, id])? {
                0 => Err(StoreError::NotFound("account")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Notes why an account could not be read. Writes only when that is news.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn fail_mail_account(
        &self,
        account: &MailAccount,
        error: SourceError,
        at: i64,
    ) -> Result<bool, StoreError> {
        if account.error == Some(error) {
            return Ok(false);
        }
        let id = account.id.clone();
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_accounts SET error = ?2, error_at = ?3 WHERE id = ?1";
            connection.execute(sql, params![id, error, at])?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Moves the mark of an inbox forward with what is news for the automations, and forgets what
    /// was answered, in one change: a server that stops never tells the same twice. A look that
    /// found nothing different writes nothing. Says whether it did.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn save_mail_look(
        &self,
        account: &MailAccount,
        look: MailLook,
        at: i64,
    ) -> Result<bool, StoreError> {
        let same = look.news.is_empty()
            && look.answered.is_empty()
            && account.uid_validity == Some(look.uid_validity)
            && account.last_uid == Some(look.last_uid)
            && account.error.is_none()
            && !look.unread;
        if same {
            return Ok(false);
        }
        let (id, person) = (account.id.clone(), account.person_id.clone());
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_accounts SET uid_validity = ?2, last_uid = ?3, error = NULL,
                    unseen = unseen OR ?4
                WHERE id = ?1";
            // Removed meanwhile: nothing is kept of it.
            let params_of = params![id, look.uid_validity, look.last_uid, look.unread];
            if connection.execute(sql, params_of)? == 0 {
                return Ok(false);
            }
            for message_id in &look.answered {
                let sql = "DELETE FROM mail_awaited WHERE account_id = ?1 AND message_id = ?2";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, message_id])?;
            }
            for MailNews {
                message_id,
                key,
                data,
            } in look.news
            {
                if let Some(message_id) = message_id {
                    let sql = "DELETE FROM mail_returned WHERE account_id = ?1 AND message_id = ?2";
                    if connection
                        .prepare_cached(sql)?
                        .execute(params![id, message_id])?
                        > 0
                    {
                        continue;
                    }
                }
                let happening = Happening {
                    event: MAIL_ARRIVED,
                    owner: Some(person.as_str()),
                    conversation: None,
                    key: Some(&key),
                };
                automations::note(connection, &happening, at, |_| Ok(Some(data)))?;
            }
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Who has an e-mail account.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_people(&self) -> Result<Vec<PersonId>, StoreError> {
        self.people_of("SELECT DISTINCT person_id FROM mail_accounts ORDER BY 1")
            .await
    }

    /// The drafts of a person, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_drafts(&self, person: PersonId) -> Result<Vec<MailDraft>, StoreError> {
        self.read(move |connection| {
            let sql = format!("{DRAFT} AND {AT_REST} ORDER BY changed_at DESC, id");
            let mut drafts: Vec<MailDraft> = connection
                .prepare_cached(&sql)?
                .query_map([person], draft_of)?
                .collect::<Result<_, _>>()?;
            for draft in &mut drafts {
                draft.files = files_of(connection, &draft.id)?;
            }
            Ok(drafts)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the person has no such draft.
    pub async fn mail_draft(
        &self,
        person: PersonId,
        id: MailDraftId,
    ) -> Result<MailDraft, StoreError> {
        self.read(move |connection| draft_at(connection, &person, &id, AT_REST))
            .await
    }

    /// Keeps a draft, new or changed.
    ///
    /// # Errors
    ///
    /// Fails when the account is not of the person, or the draft is of another.
    pub async fn put_mail_draft(&self, draft: MailDraft) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let recipients = written(&Recipients {
                to: draft.to,
                cc: draft.cc,
                bcc: draft.bcc,
            });
            let refs = written(&draft.references);
            let everyone = written(&draft.everyone);
            let sql = "INSERT INTO mail_drafts
                    (id, person_id, account_id, recipients, subject, text, in_reply_to, refs,
                     changed_at, answers, agent_id, conversation_id, unsigned, everyone)
                SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14
                WHERE EXISTS (SELECT 1 FROM mail_accounts WHERE id = ?3 AND person_id = ?2)
                ON CONFLICT (id) DO UPDATE SET account_id = ?3, recipients = ?4, subject = ?5,
                    text = ?6, in_reply_to = ?7, refs = ?8, changed_at = ?9,
                    answers = ?10, agent_id = ?11, conversation_id = ?12, unsigned = ?13,
                    everyone = ?14, failed = NULL
                WHERE person_id = ?2 AND send_at IS NULL";
            let changed = connection.execute(
                sql,
                params![
                    draft.id,
                    draft.person_id,
                    draft.account_id,
                    recipients,
                    draft.subject,
                    draft.text,
                    draft.in_reply_to,
                    refs,
                    draft.changed_at,
                    draft.answers,
                    draft.agent_id,
                    draft.conversation_id,
                    !draft.signed,
                    everyone
                ],
            )?;
            match changed {
                0 => Err(StoreError::NotFound("draft")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such draft.
    pub async fn remove_mail_draft(
        &self,
        person: PersonId,
        id: MailDraftId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM mail_drafts
                WHERE id = ?2 AND person_id = ?1 AND send_at IS NULL";
            found(connection.execute(sql, params![person, id])?, "draft")
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn await_mail(&self, awaited: MailAwaited) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO mail_awaited
                    (account_id, message_id, recipient, subject, sent_at, chase_at, name)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
            connection.execute(
                sql,
                params![
                    awaited.account_id,
                    awaited.message_id,
                    awaited.recipient,
                    awaited.subject,
                    awaited.sent_at,
                    awaited.chase_at,
                    awaited.name
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What the messages of a person still wait for, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_awaited(&self, person: PersonId) -> Result<Vec<MailAwaited>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT w.account_id, w.message_id, w.recipient, w.subject, w.sent_at,
                    w.chase_at, w.name
                FROM mail_awaited w JOIN mail_accounts a ON a.id = w.account_id
                WHERE a.person_id = ?1 ORDER BY w.sent_at, w.message_id";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([person], awaited_of)?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Lets go of a message of a person that was waiting.
    ///
    /// # Errors
    ///
    /// Fails when the person waits for no such message.
    pub async fn stop_awaiting_mail(
        &self,
        person: PersonId,
        account: MailAccountId,
        message_id: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM mail_awaited WHERE account_id = ?2 AND message_id = ?3
                AND account_id IN (SELECT id FROM mail_accounts WHERE person_id = ?1)";
            match connection.execute(sql, params![person, account, message_id])? {
                0 => Err(StoreError::NotFound("message")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Takes out what is to be chased by `at` in an account, so that each is chased once.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn claim_mail_chases(
        &self,
        account: MailAccountId,
        at: i64,
    ) -> Result<Vec<MailAwaited>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM mail_awaited WHERE account_id = ?1 AND chase_at <= ?2
                RETURNING account_id, message_id, recipient, subject, sent_at, chase_at, name";
            Ok(connection
                .prepare_cached(sql)?
                .query_map(params![account, at], awaited_of)?
                .collect::<Result<_, _>>()?)
        };
        self.writer.write(change).await
    }

    /// Keeps where a message was moved from.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_mail_move(
        &self,
        account: MailAccountId,
        moved: MailMove,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM mail_moves WHERE at < ?1", [at - MOVES_KEPT])?;
            let sql = "INSERT OR REPLACE INTO mail_moves
                    (account_id, message_id, from_folder, to_folder, at)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.execute(
                sql,
                params![
                    account,
                    moved.message_id,
                    moved.from_folder,
                    moved.to_folder,
                    at
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Says that a message is about to be put back in the inbox, so that its arriving there is
    /// news to no automation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn expect_mail_back(
        &self,
        account: MailAccountId,
        message_id: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql =
                "INSERT OR IGNORE INTO mail_returned (account_id, message_id) VALUES (?1, ?2)";
            connection.execute(sql, params![account, message_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// One moved back is no longer there to move.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_mail_move(
        &self,
        account: MailAccountId,
        message_id: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM mail_moves WHERE account_id = ?1 AND message_id = ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![account, message_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What the last sorting of a person moved, each forgotten as it is taken.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_last_mail_moves(
        &self,
        person: PersonId,
    ) -> Result<Vec<(MailAccountId, MailMove)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "WITH theirs AS (SELECT m.* FROM mail_moves m
                    JOIN mail_accounts a ON a.id = m.account_id WHERE a.person_id = ?1)
                DELETE FROM mail_moves WHERE (account_id, message_id) IN (SELECT account_id,
                    message_id FROM theirs WHERE at = (SELECT max(at) FROM theirs))
                RETURNING account_id, message_id, from_folder, to_folder";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([person], |row| {
                    let moved = MailMove {
                        message_id: row.get(1)?,
                        from_folder: row.get(2)?,
                        to_folder: row.get(3)?,
                    };
                    Ok((row.get(0)?, moved))
                })?
                .collect::<Result<_, _>>()?)
        };
        self.writer.write(change).await
    }
}

fn account_of(row: &Row<'_>) -> rusqlite::Result<MailAccount> {
    Ok(MailAccount {
        id: row.get(0)?,
        person_id: row.get(1)?,
        name: row.get(2)?,
        address: row.get(3)?,
        user: row.get(4)?,
        imap: MailServer {
            host: row.get(5)?,
            port: row.get(6)?,
        },
        smtp: MailServer {
            host: row.get(7)?,
            port: row.get(8)?,
        },
        password: Sealed {
            nonce: row.get(9)?,
            value: row.get(10)?,
            tail: String::new(),
        },
        uid_validity: row.get(11)?,
        last_uid: row.get(12)?,
        error: row.get(13)?,
        signature: row.get(14)?,
        other_address: row.get(15)?,
        use_other: row.get(16)?,
        google: row.get(17)?,
        microsoft: row.get(18)?,
    })
}

fn draft_of(row: &Row<'_>) -> rusqlite::Result<MailDraft> {
    let recipients: Recipients = json(row, 3)?.unwrap_or_default();
    Ok(MailDraft {
        id: row.get(0)?,
        person_id: row.get(1)?,
        account_id: row.get(2)?,
        to: recipients.to,
        cc: recipients.cc,
        bcc: recipients.bcc,
        subject: row.get(4)?,
        text: row.get(5)?,
        in_reply_to: row.get(6)?,
        references: json(row, 7)?.unwrap_or_default(),
        changed_at: row.get(8)?,
        answers: row.get(9)?,
        agent_id: row.get(10)?,
        conversation_id: row.get(11)?,
        signed: !row.get::<_, bool>(12)?,
        everyone: json(row, 13)?.unwrap_or_default(),
        files: Vec::new(),
    })
}

/// A draft of a person in one state, with its files.
pub(crate) fn draft_at(
    connection: &Connection,
    person: &PersonId,
    id: &MailDraftId,
    state: &str,
) -> Result<MailDraft, StoreError> {
    let sql = format!("{DRAFT} AND id = ?2 AND {state}");
    let mut draft = connection
        .prepare_cached(&sql)?
        .query_row(params![person, id], draft_of)
        .optional()?
        .ok_or(StoreError::NotFound("draft"))?;
    draft.files = files_of(connection, &draft.id)?;
    Ok(draft)
}

fn files_of(connection: &Connection, id: &MailDraftId) -> Result<Vec<MailDraftFile>, StoreError> {
    let sql = "SELECT seq, name, length(content) FROM mail_draft_files WHERE draft_id = ?1
        ORDER BY seq";
    Ok(connection
        .prepare_cached(sql)?
        .query_map([id], |row| {
            Ok(MailDraftFile {
                seq: row.get(0)?,
                name: row.get(1)?,
                bytes: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

fn awaited_of(row: &Row<'_>) -> rusqlite::Result<MailAwaited> {
    Ok(MailAwaited {
        account_id: row.get(0)?,
        message_id: row.get(1)?,
        recipient: row.get(2)?,
        subject: row.get(3)?,
        sent_at: row.get(4)?,
        chase_at: row.get(5)?,
        name: row.get(6)?,
    })
}
