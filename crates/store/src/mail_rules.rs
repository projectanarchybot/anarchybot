//! The rules that separate what arrives, and what they already moved. A rule is a person's own,
//! and never more than a folder of theirs to put a message in: nothing here removes one.

use rusqlite::{Connection, params};

use crate::{MailAccountId, MailRuleId, PersonId, Store, StoreError, people::found};

/// What was moved longer ago than this may be moved by a rule again.
const RULED_KEPT: i64 = 90 * 24 * 60 * 60 * 1000;

/// What separates what arrives: who it is from, a word of it, or both, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailRule {
    pub id: MailRuleId,
    pub person_id: PersonId,
    pub sender: String,
    pub word: String,
    pub folder: String,
    pub created_at: i64,
}

impl Store {
    /// The rules of a person, in the order they were made.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_rules(&self, person: PersonId) -> Result<Vec<MailRule>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, person_id, sender, word, folder, created_at FROM mail_rules
                WHERE person_id = ?1 ORDER BY created_at, id";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([person], |row| {
                    Ok(MailRule {
                        id: row.get(0)?,
                        person_id: row.get(1)?,
                        sender: row.get(2)?,
                        word: row.get(3)?,
                        folder: row.get(4)?,
                        created_at: row.get(5)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the person already has as many rules as fit.
    pub async fn add_mail_rule(&self, rule: MailRule, most: u32) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO mail_rules (id, person_id, sender, word, folder, created_at)
                SELECT ?1, ?2, ?3, ?4, ?5, ?6
                WHERE (SELECT count(*) FROM mail_rules WHERE person_id = ?2) < ?7";
            let params = params![
                rule.id,
                rule.person_id,
                rule.sender,
                rule.word,
                rule.folder,
                rule.created_at,
                most
            ];
            match connection.execute(sql, params)? {
                0 => Err(StoreError::Refused("there are too many rules".to_owned())),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such rule.
    pub async fn remove_mail_rule(
        &self,
        person: PersonId,
        id: MailRuleId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM mail_rules WHERE id = ?2 AND person_id = ?1";
            found(connection.execute(sql, params![person, id])?, "rule")
        };
        self.writer.write(change).await
    }

    /// Notes that a rule is about to move these messages, and returns those no rule moved before.
    /// Noted first: a server that stops in between never moves one twice.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn claim_ruled(
        &self,
        account: MailAccountId,
        messages: Vec<String>,
        at: i64,
    ) -> Result<Vec<String>, StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM mail_ruled WHERE at < ?1", [at - RULED_KEPT])?;
            let sql = "INSERT OR IGNORE INTO mail_ruled (account_id, message_id, at)
                SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM mail_accounts WHERE id = ?1)";
            let mut insert = connection.prepare_cached(sql)?;
            let mut claimed = Vec::new();
            for message in messages {
                if insert.execute(params![account, message, at])? > 0 {
                    claimed.push(message);
                }
            }
            Ok(claimed)
        };
        self.writer.write(change).await
    }
}
