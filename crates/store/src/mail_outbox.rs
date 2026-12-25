//! What a person's e-mail holds for a moment: the files of a draft, a send that waits to be
//! undone, what a bot sent by itself lately, and the mail not seen yet.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    MailAccountId, MailDraft, MailDraftId, MailHeld, PersonId, Store, StoreError, items::json,
    mail::draft_at,
};

/// How long what a bot sent by itself is remembered.
const BOT_SENDS_KEPT: i64 = 60 * 60 * 1000;

const HELD: &str = "SELECT id, person_id, recipients ->> '$.to', send_at, chase_days, leaving,
    failed FROM mail_drafts";

fn held_of(row: &Row<'_>) -> rusqlite::Result<MailHeld> {
    Ok(MailHeld {
        id: row.get(0)?,
        person_id: row.get(1)?,
        to: json(row, 2)?.unwrap_or_default(),
        send_at: row.get(3)?,
        chase_days: row.get(4)?,
        leaving: row.get(5)?,
        failed: row.get(6)?,
    })
}

/// Fails unless the person has this draft and it is not on its way.
fn at_rest(connection: &Connection, person: &PersonId, id: &MailDraftId) -> Result<(), StoreError> {
    let sql = "SELECT 1 FROM mail_drafts WHERE id = ?2 AND person_id = ?1 AND send_at IS NULL";
    connection
        .query_row(sql, params![person, id], |_| Ok(()))
        .optional()?
        .ok_or(StoreError::NotFound("draft"))
}

impl Store {
    /// Keeps a file with a draft of a person.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such draft, or it is on its way.
    pub async fn add_mail_file(
        &self,
        person: PersonId,
        draft: MailDraftId,
        name: String,
        content: Vec<u8>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            at_rest(connection, &person, &draft)?;
            let sql = "INSERT INTO mail_draft_files (draft_id, seq, name, content)
                SELECT ?1, ifnull(max(seq), 0) + 1, ?2, ?3 FROM mail_draft_files
                WHERE draft_id = ?1";
            connection.execute(sql, params![draft, name, content])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such draft or file.
    pub async fn remove_mail_file(
        &self,
        person: PersonId,
        draft: MailDraftId,
        seq: u32,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            at_rest(connection, &person, &draft)?;
            let sql = "DELETE FROM mail_draft_files WHERE draft_id = ?1 AND seq = ?2";
            match connection.execute(sql, params![draft, seq])? {
                0 => Err(StoreError::NotFound("file")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// The names and bytes of the files of a draft, to send them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_file_contents(
        &self,
        draft: MailDraftId,
    ) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT name, content FROM mail_draft_files WHERE draft_id = ?1 ORDER BY seq";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([draft], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Puts a draft aside to go at `send_at`, as long as it is as the person saw it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such draft, or it changed or is already on its way.
    pub async fn hold_mail_draft(
        &self,
        person: PersonId,
        id: MailDraftId,
        changed_at: i64,
        send_at: i64,
        chase_days: Option<u32>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_drafts SET send_at = ?4, chase_days = ?5, failed = NULL
                WHERE id = ?2 AND person_id = ?1 AND changed_at = ?3 AND send_at IS NULL";
            let values = params![person, id, changed_at, send_at, chase_days];
            match connection.execute(sql, values)? {
                0 => Err(StoreError::Changed),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Stops a send that still waits.
    ///
    /// # Errors
    ///
    /// Fails when it already left, or there is no such draft.
    pub async fn unhold_mail_draft(
        &self,
        person: PersonId,
        id: MailDraftId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_drafts SET send_at = NULL
                WHERE id = ?2 AND person_id = ?1 AND send_at IS NOT NULL AND leaving = 0";
            match connection.execute(sql, params![person, id])? {
                0 => Err(StoreError::NotFound("draft")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Takes a held draft to hand it to the server, once: `None` when it was stopped, taken or
    /// held again for another time.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn claim_mail_draft(
        &self,
        person: PersonId,
        id: MailDraftId,
        send_at: i64,
    ) -> Result<Option<MailDraft>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_drafts SET leaving = 1
                WHERE id = ?2 AND person_id = ?1 AND send_at = ?3 AND leaving = 0";
            if connection.execute(sql, params![person, id, send_at])? == 0 {
                return Ok(None);
            }
            draft_at(connection, &person, &id, "leaving = 1").map(Some)
        };
        self.writer.write(change).await
    }

    /// Forgets a draft that went.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn drop_sent_mail(&self, id: MailDraftId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM mail_drafts WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Gives back to the person a draft that did not go, saying why.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn fail_mail_draft(
        &self,
        id: MailDraftId,
        why: &'static str,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_drafts SET send_at = NULL, leaving = 0, failed = ?2
                WHERE id = ?1";
            connection.execute(sql, params![id, why])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The drafts of everybody that wait to go or did not.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn held_mail(&self) -> Result<Vec<MailHeld>, StoreError> {
        self.read(|connection| {
            let sql = format!(
                "{HELD} WHERE send_at IS NOT NULL OR failed IS NOT NULL ORDER BY send_at, id"
            );
            Ok(connection
                .prepare_cached(&sql)?
                .query_map([], held_of)?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Keeps the signature and the other address of an account of a person.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such account.
    pub async fn set_mail_identity(
        &self,
        person: PersonId,
        id: MailAccountId,
        signature: String,
        other_address: String,
        use_other: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_accounts
                SET signature = ?3, other_address = ?4, use_other = ?5
                WHERE id = ?2 AND person_id = ?1";
            let values = params![person, id, signature, other_address, use_other];
            match connection.execute(sql, values)? {
                0 => Err(StoreError::NotFound("account")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Who has mail that arrived and was not seen here.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_new_people(&self) -> Result<Vec<PersonId>, StoreError> {
        self.people_of("SELECT DISTINCT person_id FROM mail_accounts WHERE unseen ORDER BY 1")
            .await
    }

    /// The person looked at their mail. Says whether there was anything new.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn mail_seen(&self, person: PersonId) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE mail_accounts SET unseen = 0 WHERE person_id = ?1 AND unseen";
            Ok(connection.execute(sql, [person])? > 0)
        };
        self.writer.write(change).await
    }

    /// How many times a bot sent by itself to this address since `since`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_sends(
        &self,
        account: MailAccountId,
        recipient: String,
        since: i64,
    ) -> Result<u32, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT count(*) FROM mail_bot_sends
                WHERE account_id = ?1 AND recipient = lower(?2) AND at >= ?3";
            Ok(connection.query_row(sql, params![account, recipient, since], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_bot_sends(
        &self,
        account: MailAccountId,
        recipients: Vec<String>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute(
                "DELETE FROM mail_bot_sends WHERE at < ?1",
                [at - BOT_SENDS_KEPT],
            )?;
            let sql = "INSERT INTO mail_bot_sends (account_id, recipient, at)
                VALUES (?1, lower(?2), ?3)";
            for recipient in &recipients {
                connection
                    .prepare_cached(sql)?
                    .execute(params![account, recipient, at])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}
