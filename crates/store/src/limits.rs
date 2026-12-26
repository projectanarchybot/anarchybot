//! What the person decided about the usage limits, and what that holds back.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{
    AccountId, AgentId, ConversationId, Engine, FailureKind, Store, StoreError, TurnId, Via,
    accounts, turns,
};

/// What answers when the provider of the first one fails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spare {
    pub engine: Engine,
    pub model: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LimitChoices {
    /// What the whole workspace may spend in a day.
    pub day_usd: Option<f64>,
    /// The part of every usage limit kept for the conversations of the person.
    pub kept_percent: u8,
    pub spare: Option<Spare>,
    /// The percent of a limit left from which the spare one answers. 0: only at the end.
    pub spare_at: u8,
}

/// What an account spent in a month.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spent {
    pub usd: f64,
    /// Part of it was worked out from tokens.
    pub estimated: bool,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn limit_choices(&self) -> Result<LimitChoices, StoreError> {
        self.read(|connection| {
            let sql = "SELECT limit_day_usd, kept_percent, spare_engine, spare_model, spare_at
                FROM settings";
            let choices = connection.prepare_cached(sql)?.query_row([], |row| {
                let engine: Option<Engine> = row.get(2)?;
                let model: Option<String> = row.get(3)?;
                Ok(LimitChoices {
                    day_usd: row.get(0)?,
                    kept_percent: row.get(1)?,
                    spare: engine
                        .zip(model)
                        .map(|(engine, model)| Spare { engine, model }),
                    spare_at: row.get(4)?,
                })
            })?;
            Ok(choices)
        })
        .await
    }

    /// Changes the part kept for the person. What it held back is looked at again, and with no
    /// part kept nothing is held.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_kept_percent(&self, percent: u8) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET kept_percent = ?1", [percent])?;
            if percent == 0 {
                connection.execute("UPDATE accounts SET held_until = NULL", [])?;
            }
            release(connection)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_spare(&self, spare: Option<Spare>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE settings SET spare_engine = ?1, spare_model = ?2";
            let (engine, model) = spare.map(|spare| (spare.engine, spare.model)).unzip();
            connection.execute(sql, params![engine, model])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_spare_at(&self, percent: u8) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET spare_at = ?1", [percent])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Until when an account has so little left that the spare one answers in its place.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn low_account(&self, id: AccountId, until: Option<i64>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE accounts SET low_until = ?2 WHERE id = ?1 AND low_until IS NOT ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![id, until])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Until when nothing that was not asked by the person starts with an account.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hold_account(&self, id: AccountId, until: Option<i64>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE accounts SET held_until = ?2 WHERE id = ?1 AND held_until IS NOT ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![id, until])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What each account and service spent in the month of a time, when its cost is known.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn spent_by_account(&self, at: i64) -> Result<HashMap<String, Spent>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT account, sum(cost_usd), max(cost_estimated AND cost_usd > 0)
                FROM turns WHERE account IS NOT NULL AND cost_usd IS NOT NULL
                    AND ended_at >= unixepoch(?1 / 1000, 'unixepoch', 'start of month') * 1000
                GROUP BY account";
            let mut query = connection.prepare_cached(sql)?;
            let spent = query.query_map([at], |row| {
                let spent = Spent {
                    usd: row.get(1)?,
                    estimated: row.get(2)?,
                };
                Ok((row.get(0)?, spent))
            })?;
            Ok(spent.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Puts the spare one in the place of who was answering a running turn, and says so on the
    /// message it writes now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn use_spare(&self, turn: TurnId, via: Via) -> Result<String, StoreError> {
        let change = move |connection: &Connection| {
            let name = label(&via);
            let sql = "UPDATE messages SET switched_to = ?2, switched_why = 'spare'
                WHERE seq = (SELECT answer FROM turns WHERE id = ?1)";
            connection.execute(sql, params![turn.0, name])?;
            let unpriced = matches!(via, Via::Provider(_) | Via::Tool(_));
            let sql = "UPDATE turns SET account = ?2, unpriced = ?3, spare = 1 WHERE id = ?1";
            connection.execute(sql, params![turn.0, via.id(), unpriced])?;
            Ok(name)
        };
        self.writer.write(change).await
    }
}

/// The spare one, when it is to answer a message that begins now: little is left of the account
/// that would, and the spare one has room.
pub(crate) fn early_spare(
    connection: &Connection,
    via: &Via,
    at: i64,
) -> rusqlite::Result<Option<(Spare, Via)>> {
    let Via::Account(account) = via else {
        return Ok(None);
    };
    let sql = "SELECT spare_engine, spare_model FROM settings, accounts
        WHERE spare_at > 0 AND accounts.id = ?1 AND low_until > ?2 AND spare_engine IS NOT NULL";
    let spare = connection
        .prepare_cached(sql)?
        .query_row(params![account.id, at], |row| {
            Ok(Spare {
                engine: row.get(0)?,
                model: row.get(1)?,
            })
        })
        .optional()?;
    let Some(spare) = spare else {
        return Ok(None);
    };
    let other = accounts::via(connection, spare.engine, &spare.model)?;
    let usable = match &other {
        Via::Account(other) => {
            let sql = "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?1
                AND ifnull(low_until, 0) <= ?2 AND (limited_at IS NULL
                    OR iif(resets_at > limited_at, resets_at, limited_at + 3600000) <= ?2))";
            connection
                .prepare_cached(sql)?
                .query_row(params![other.id, at], |row| row.get(0))?
        }
        Via::Provider(_) | Via::Tool(_) => true,
        Via::Gone | Via::Off(_) => false,
    };
    // The same account has no more left for another model of it.
    Ok((usable && other.id() != via.id()).then_some((spare, other)))
}

/// What a conversation calls who answers: the name the person gave, or else that of the tool.
pub(crate) fn label(via: &Via) -> String {
    match via {
        Via::Account(account) if !account.name.is_empty() => account.name.clone(),
        Via::Account(account) => match account.engine {
            Engine::Claude => "Claude".to_owned(),
            Engine::Codex => "Codex".to_owned(),
            // No account is of the other tools: each is named by itself.
            Engine::Acp => String::new(),
        },
        Via::Provider(provider) => provider.name.clone(),
        Via::Tool(tool) => tool.name.clone(),
        Via::Gone => String::new(),
        Via::Off(name) => name.clone(),
    }
}

/// Whether what was said last by the person, up to a message, was said in their place by a
/// routine, an automation or a form.
pub(crate) fn unattended(
    connection: &Connection,
    conversation_id: &ConversationId,
    until: i64,
) -> rusqlite::Result<bool> {
    let sql =
        "SELECT routine IS NOT NULL OR automation IS NOT NULL OR form IS NOT NULL FROM messages
        WHERE conversation_id = ?1 AND agent_id IS NULL AND seq <= ?2 ORDER BY seq DESC LIMIT 1";
    let unattended = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, until], |row| row.get(0))
        .optional()?;
    Ok(unattended.unwrap_or_default())
}

/// Until when the part kept for the person keeps an agent from starting what they did not ask
/// for in a conversation.
pub(crate) fn held(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    at: i64,
    codex_models: Option<&[String]>,
) -> Result<Option<i64>, StoreError> {
    // Nothing is held by most: then nothing else is read.
    let sql = "SELECT EXISTS (SELECT 1 FROM accounts WHERE held_until > ?1)";
    let any: bool = connection
        .prepare_cached(sql)?
        .query_row([at], |row| row.get(0))?;
    if !any || !unattended(connection, conversation_id, i64::MAX)? {
        return Ok(None);
    }
    let profile = turns::agent_of_run(
        connection,
        conversation_id,
        i64::MAX,
        agent_id,
        codex_models,
    )?
    .profile;
    let Via::Account(account) = accounts::via(connection, profile.engine, &profile.model)? else {
        return Ok(None);
    };
    let sql = "SELECT held_until FROM accounts WHERE id = ?1 AND held_until > ?2";
    let until = connection
        .prepare_cached(sql)?
        .query_row(params![account.id, at], |row| row.get(0))
        .optional()?;
    Ok(until)
}

/// Has what was held back looked at again at once.
pub(crate) fn release(connection: &Connection) -> rusqlite::Result<()> {
    let sql = "UPDATE turns SET resets_at = 0 WHERE state = 'paused' AND failure = ?1";
    connection.execute(sql, [FailureKind::Kept])?;
    Ok(())
}
