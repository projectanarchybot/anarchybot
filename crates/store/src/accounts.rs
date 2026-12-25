//! The accounts of the tools, the services of models and what to do at a usage limit. Keys arrive
//! here already encrypted.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    AccountId, AcpTool, Engine, ProviderId, Sealed, Store, StoreError, acp_tools, limits, off,
};

const SELECT_ACCOUNTS: &str = "SELECT id, engine, name, nonce, value, tail, chosen, limited_at,
    resets_at, return_to FROM accounts";
const SELECT_PROVIDERS: &str = "SELECT id, name, address, nonce, value, tail, models, chat_only
    FROM providers";

/// An account of one tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    pub engine: Engine,
    /// Empty while the person has given it none.
    pub name: String,
    /// A key used instead of a sign-in of the tool.
    pub key: Option<Sealed>,
    /// The one in use.
    pub chosen: bool,
    /// When a usage limit was last reached.
    pub limited_at: Option<i64>,
    /// When the tool said that limit comes back.
    pub resets_at: Option<i64>,
    /// On a key that went on by itself at a limit: who gets the place back.
    pub return_to: Option<AccountId>,
}

impl Account {
    /// The one there was before there could be several, which cannot be removed.
    #[must_use]
    pub fn is_first(&self) -> bool {
        self.id == AccountId::first(self.engine)
    }
}

/// A service that speaks an API of OpenAI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provider {
    pub id: ProviderId,
    pub name: String,
    pub address: String,
    pub key: Option<Sealed>,
    pub models: Vec<String>,
    /// It has only Chat Completions.
    pub chat_only: bool,
}

/// What a turn works with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Via {
    Account(Account),
    Provider(Provider),
    Tool(AcpTool),
    /// The model names a service or a tool that was removed.
    Gone,
    /// What it would work with is switched off. Holds what a conversation calls it.
    Off(String),
}

impl Via {
    /// What its sessions belong to. None for a service that is no more.
    #[must_use]
    pub fn id(&self) -> Option<String> {
        match self {
            Self::Account(account) => Some(account.id.to_string()),
            Self::Provider(provider) => Some(provider.id.to_string()),
            Self::Tool(tool) => Some(tool.id.to_string()),
            Self::Gone | Self::Off(_) => None,
        }
    }
}

/// The service or tool a model is of, when it is not one of Claude Code or Codex, and its name
/// there. Written as `@<service>:<model>`, which no model of theirs can be taken for. A tool that
/// chooses by itself has no name after it.
#[must_use]
pub fn model_of(model: &str) -> (Option<ProviderId>, &str) {
    let service = model
        .strip_prefix('@')
        .and_then(|rest| rest.split_once(':'))
        .and_then(|(id, name)| Some((id.parse().ok()?, name)));
    match service {
        Some((id, name)) => (Some(id), name),
        None => (None, model),
    }
}

/// What is done when a usage limit is reached. Both are off until the person turns them on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Choices {
    /// Goes to another account that has room.
    pub auto_switch: bool,
    /// Waits for the limit to come back and goes on.
    pub auto_wait: bool,
}

impl Store {
    /// Every account: the ones of each tool together, in the order the person keeps.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn accounts(&self) -> Result<Vec<Account>, StoreError> {
        self.read(|connection| {
            let sql = format!("{SELECT_ACCOUNTS} ORDER BY engine, position, id");
            let mut query = connection.prepare_cached(&sql)?;
            let accounts = query.query_map([], read_account)?;
            Ok(accounts.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The account of an engine that is in use.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn chosen_account(&self, engine: Engine) -> Result<Account, StoreError> {
        self.read(move |connection| Ok(chosen(connection, engine)?))
            .await
    }

    /// What a turn of this engine and model would work with now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn via_of(&self, engine: Engine, model: String) -> Result<Via, StoreError> {
        self.read(move |connection| Ok(via(connection, engine, &model)?))
            .await
    }

    /// Creates or changes an account. `None` keeps the name, or the key, it has. The engine of one
    /// that exists never changes.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_account(
        &self,
        id: AccountId,
        engine: Engine,
        name: Option<String>,
        key: Option<Option<Sealed>>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            // A new one goes to the end of the line.
            let sql = "INSERT INTO accounts (id, engine, name, position)
                VALUES (?1, ?2, ifnull(?3, ''),
                    (SELECT ifnull(max(position), 0) + 1 FROM accounts WHERE engine = ?2))
                ON CONFLICT (id) DO UPDATE SET name = ifnull(?3, name)";
            connection.execute(sql, params![id, engine, name])?;
            if let Some(key) = key {
                off::switch_on(connection, id.as_str())?;
                let (nonce, value, tail) = sealed_columns(key);
                let sql = "UPDATE accounts SET nonce = ?2, value = ?3, tail = ?4 WHERE id = ?1";
                connection.execute(sql, params![id, nonce, value, tail])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Puts an account in use, in the place of the other one of its engine.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account.
    pub async fn choose_account(&self, id: AccountId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            choose(connection, &id)?;
            off::switch_on(connection, id.as_str())?;
            // Another account may have room for what the part kept for the person held.
            Ok(limits::release(connection)?)
        };
        self.writer.write(change).await
    }

    /// Puts an account that reached a limit aside for a key of the same tool, which gives the
    /// place back once that one has room. Does nothing when the key is already in use.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account.
    pub async fn go_on_by_key(&self, limited: AccountId, key: AccountId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if find(connection, &key)?.chosen {
                return Ok(());
            }
            let limited = find(connection, &limited)?;
            // From one key to another, who waits for the place is still the same.
            let back = match limited.key {
                None => Some(limited.id),
                Some(_) => limited.return_to,
            };
            choose(connection, &key)?;
            let sql = "UPDATE accounts SET return_to = ?2 WHERE id = ?1";
            connection.execute(sql, params![key, back])?;
            Ok(limits::release(connection)?)
        };
        self.writer.write(change).await
    }

    /// Puts an account ahead of another of its tool in the line, or at the end.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account, or the other is not of its tool.
    pub async fn move_account(
        &self,
        id: AccountId,
        before: Option<AccountId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let engine = find(connection, &id)?.engine;
            let sql = "SELECT id FROM accounts WHERE engine = ?1 AND id <> ?2
                ORDER BY position, id";
            let mut query = connection.prepare_cached(sql)?;
            let mut line = query
                .query_map(params![engine, id], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<AccountId>>>()?;
            let at = match before {
                Some(before) => line
                    .iter()
                    .position(|one| *one == before)
                    .ok_or(StoreError::NotFound("account"))?,
                None => line.len(),
            };
            line.insert(at, id);
            let sql = "UPDATE accounts SET position = ?2 WHERE id = ?1";
            let mut place = connection.prepare_cached(sql)?;
            for (position, id) in (1_i64..).zip(&line) {
                place.execute(params![id, position])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes away an account other than the first of its engine, with its sessions. When it was
    /// in use, the first one is again. Returns the engine it was of.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account, or it is the first of its engine.
    pub async fn remove_account(&self, id: AccountId) -> Result<Engine, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM accounts WHERE id = ?1 AND id <> engine
                RETURNING engine, chosen";
            let (engine, was_chosen) = connection
                .query_row(sql, [&id], |row| {
                    Ok((row.get::<_, Engine>(0)?, row.get::<_, bool>(1)?))
                })
                .optional()?
                .ok_or(StoreError::NotFound("account"))?;
            if was_chosen {
                choose(connection, &AccountId::first(engine))?;
            }
            connection.execute("DELETE FROM sessions WHERE account = ?1", [&id])?;
            Ok(engine)
        };
        self.writer.write(change).await
    }

    /// Notes that an account reached a usage limit.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn limit_reached(
        &self,
        id: AccountId,
        at: i64,
        resets_at: Option<i64>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE accounts SET limited_at = ?2, resets_at = ?3 WHERE id = ?1";
            connection.execute(sql, params![id, at, resets_at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Every service of models, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn providers(&self) -> Result<Vec<Provider>, StoreError> {
        self.read(|connection| {
            let sql = format!("{SELECT_PROVIDERS} ORDER BY name COLLATE NOCASE, id");
            let mut query = connection.prepare_cached(&sql)?;
            let providers = query.query_map([], read_provider)?;
            Ok(providers.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Creates or changes a service. Without a key given, keeps the one it has.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_provider(
        &self,
        provider: Provider,
        key: Option<Option<Sealed>>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Provider {
                id,
                name,
                address,
                models,
                chat_only,
                ..
            } = provider;
            let models = serde_json::to_string(&models)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
            let sql = "INSERT INTO providers (id, name, address, models, chat_only)
                VALUES (?1, ?2, ?3, ?4, ?5)
                ON CONFLICT (id) DO UPDATE SET name = ?2, address = ?3, models = ?4,
                    chat_only = ?5";
            connection.execute(sql, params![id, name, address, models, chat_only])?;
            if let Some(key) = key {
                let (nonce, value, tail) = sealed_columns(key);
                let sql = "UPDATE providers SET nonce = ?2, value = ?3, tail = ?4 WHERE id = ?1";
                connection.execute(sql, params![id, nonce, value, tail])?;
            }
            off::switch_on(connection, id.as_str())?;
            // A thread of the tool keeps the address it began with.
            connection.execute("DELETE FROM sessions WHERE account = ?1", [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_provider(&self, id: ProviderId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM providers WHERE id = ?1", [&id])?;
            connection.execute("DELETE FROM sessions WHERE account = ?1", [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn choices(&self) -> Result<Choices, StoreError> {
        self.read(|connection| {
            let sql = "SELECT auto_switch, auto_wait FROM settings";
            let choices = connection.query_row(sql, [], |row| {
                Ok(Choices {
                    auto_switch: row.get(0)?,
                    auto_wait: row.get(1)?,
                })
            })?;
            Ok(choices)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_choices(&self, choices: Choices) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE settings SET auto_switch = ?1, auto_wait = ?2";
            connection.execute(sql, params![choices.auto_switch, choices.auto_wait])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// What a turn of this engine and model works with.
pub(crate) fn via(connection: &Connection, engine: Engine, model: &str) -> rusqlite::Result<Via> {
    let found = found(connection, engine, model)?;
    Ok(match found.id() {
        Some(id) if off::is_off(connection, &id)? => Via::Off(limits::label(&found)),
        _ => found,
    })
}

fn found(connection: &Connection, engine: Engine, model: &str) -> rusqlite::Result<Via> {
    let (id, _) = model_of(model);
    if engine == Engine::Acp {
        let tool = match id {
            Some(id) => acp_tools::find(connection, &id)?,
            None => None,
        };
        return Ok(tool.map_or(Via::Gone, Via::Tool));
    }
    let Some(id) = id else {
        return chosen(connection, engine).map(Via::Account);
    };
    let sql = format!("{SELECT_PROVIDERS} WHERE id = ?1");
    let provider = connection
        .prepare_cached(&sql)?
        .query_row([&id], read_provider)
        .optional()?;
    Ok(provider.map_or(Via::Gone, Via::Provider))
}

fn find(connection: &Connection, id: &AccountId) -> Result<Account, StoreError> {
    let sql = format!("{SELECT_ACCOUNTS} WHERE id = ?1");
    connection
        .prepare_cached(&sql)?
        .query_row([id], read_account)
        .optional()?
        .ok_or(StoreError::NotFound("account"))
}

fn chosen(connection: &Connection, engine: Engine) -> rusqlite::Result<Account> {
    let sql = format!("{SELECT_ACCOUNTS} WHERE engine = ?1 AND chosen");
    connection
        .prepare_cached(&sql)?
        .query_row([engine], read_account)
}

fn choose(connection: &Connection, id: &AccountId) -> Result<(), StoreError> {
    let sql = "SELECT engine FROM accounts WHERE id = ?1";
    let engine: Engine = connection
        .query_row(sql, [id], |row| row.get(0))
        .optional()?
        .ok_or(StoreError::NotFound("account"))?;
    // Two rows of an engine can never both be chosen, not even for a moment. Whoever is chosen
    // now, nobody waits for the place any more.
    let sql = "UPDATE accounts SET chosen = 0, return_to = NULL WHERE engine = ?1";
    connection.execute(sql, [engine])?;
    let sql = "UPDATE accounts SET chosen = 1 WHERE id = ?1";
    connection.execute(sql, [id])?;
    Ok(())
}

fn sealed_columns(key: Option<Sealed>) -> (Option<Vec<u8>>, Option<Vec<u8>>, String) {
    match key {
        Some(Sealed { nonce, value, tail }) => (Some(nonce), Some(value), tail),
        None => (None, None, String::new()),
    }
}

/// A key as kept in three columns starting at `first`.
fn read_key(row: &Row<'_>, first: usize) -> rusqlite::Result<Option<Sealed>> {
    let nonce: Option<Vec<u8>> = row.get(first)?;
    let value: Option<Vec<u8>> = row.get(first + 1)?;
    let tail = row.get(first + 2)?;
    Ok(nonce
        .zip(value)
        .map(|(nonce, value)| Sealed { nonce, value, tail }))
}

fn read_account(row: &Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        engine: row.get(1)?,
        name: row.get(2)?,
        key: read_key(row, 3)?,
        chosen: row.get(6)?,
        limited_at: row.get(7)?,
        resets_at: row.get(8)?,
        return_to: row.get(9)?,
    })
}

fn read_provider(row: &Row<'_>) -> rusqlite::Result<Provider> {
    let models: String = row.get(6)?;
    Ok(Provider {
        id: row.get(0)?,
        name: row.get(1)?,
        address: row.get(2)?,
        key: read_key(row, 3)?,
        models: serde_json::from_str(&models).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                6,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        chat_only: row.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::upgraded;

    #[test]
    fn accounts_of_before_the_line_keep_the_order_they_were_shown_in() -> anyhow::Result<()> {
        let rows = "INSERT INTO accounts (id, engine, name)
            VALUES ('z', 'claude', 'Zeta'), ('a', 'claude', 'Alfa')";
        let connection = upgraded(91, rows)?;

        let sql = "SELECT id FROM accounts ORDER BY engine, position";
        let line = connection
            .prepare(sql)?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;

        assert_eq!(line, ["claude", "a", "z", "codex"]);
        Ok(())
    }

    #[test]
    fn a_model_says_of_which_service_it_is() {
        let id = ProviderId::random();
        let written = format!("@{id}:llama3:8b");

        assert_eq!(model_of(&written), (Some(id), "llama3:8b"));
        for own in ["haiku", "gpt-6.1-terra", "@nothing", "@:x"] {
            assert_eq!(model_of(own), (None, own), "{own}");
        }
    }
}
