//! What is kept of the browser of the bots: its profiles, whose password of the other address
//! arrives here already encrypted, what was taught by showing, and where advertising is fetched
//! too.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, Color, PersonId, ProfileId, Sealed, Store, StoreError, TaughtId,
    routines::sealed_address, secrets::granted_to,
};

/// A profile of the browser, without the password of its other address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProfile {
    pub id: ProfileId,
    /// Empty in the first until a person names it.
    pub name: String,
    pub color: Color,
    pub owner: PersonId,
    pub private: bool,
    /// The address it goes out by, and the name it gives there.
    pub proxy: Option<String>,
    pub proxy_user: Option<String>,
    /// Whether that address may be on the computer of the server or its network.
    #[serde(skip)]
    pub proxy_local: bool,
    pub has_password: bool,
    /// The computer of the account whose internet it goes out by, in the place of an address.
    pub home: Option<HomeChosen>,
    /// The bots that use it. The first has all that use no other.
    pub agent_ids: Vec<AgentId>,
}

/// A computer of the account chosen to go out by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeChosen {
    /// The key the account knows it by.
    pub key: String,
    /// What the person called it when it was chosen.
    pub name: String,
    /// While it does not answer, goes out by the connection of this server.
    pub or_here: bool,
}

/// What a person taught a bot to do, with the steps as they were written down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taught {
    pub id: TaughtId,
    pub agent_id: AgentId,
    pub name: String,
    pub steps: String,
}

const PROFILE: &str = "SELECT id, name, color, owner, private, proxy, proxy_user, proxy_local,
    value IS NOT NULL, home, home_name, home_or_here FROM browser_profiles";

fn profile_of(row: &Row<'_>) -> rusqlite::Result<BrowserProfile> {
    Ok(BrowserProfile {
        id: row.get(0)?,
        name: row.get(1)?,
        color: row.get(2)?,
        owner: row.get(3)?,
        private: row.get(4)?,
        proxy: row.get(5)?,
        proxy_user: row.get(6)?,
        proxy_local: row.get(7)?,
        has_password: row.get(8)?,
        home: match (row.get(9)?, row.get(10)?) {
            (Some(key), Some(name)) => Some(HomeChosen {
                key,
                name,
                or_here: row.get(11)?,
            }),
            _ => None,
        },
        agent_ids: Vec::new(),
    })
}

fn taught_of(row: &Row<'_>) -> rusqlite::Result<Taught> {
    Ok(Taught {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        name: row.get(2)?,
        steps: row.get(3)?,
    })
}

impl Store {
    /// The profiles a person sees: the first, then theirs and those of others not private.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browser_profiles(
        &self,
        person: PersonId,
    ) -> Result<Vec<BrowserProfile>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT b.profile_id, b.agent_id FROM browser_profile_agents b
                JOIN agents a ON a.id = b.agent_id AND a.removed_at IS NULL
                ORDER BY a.created_at, a.id";
            let mut bots = granted_to::<ProfileId>(connection, sql, [])?;
            let sql = "SELECT id FROM agents a WHERE removed_at IS NULL AND NOT EXISTS
                (SELECT 1 FROM browser_profile_agents b WHERE b.agent_id = a.id)
                ORDER BY created_at, id";
            let mut query = connection.prepare_cached(sql)?;
            let rest = query.query_map([], |row| row.get(0))?;
            let rest: Vec<AgentId> = rest.collect::<Result<_, _>>()?;
            let sql = format!(
                "{PROFILE} WHERE private = 0 OR owner = ?1 ORDER BY id <> 'first', name, id"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let found = query.query_map([&person], profile_of)?;
            found
                .map(|found| {
                    let mut profile = found?;
                    profile.agent_ids = if profile.id.is_first() {
                        rest.clone()
                    } else {
                        bots.remove(&profile.id).unwrap_or_default()
                    };
                    Ok(profile)
                })
                .collect()
        })
        .await
    }

    /// The profile a bot uses when it answers this person, with the password of its other address
    /// as sealed. One private to another is as if there were none, and so is another person's that
    /// goes out by an address of theirs, unless that person owns the server.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browser_profile_of(
        &self,
        agent_id: AgentId,
        person: Option<PersonId>,
    ) -> Result<(BrowserProfile, Option<Sealed>), StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "{PROFILE} WHERE id = coalesce(
                    (SELECT b.profile_id FROM browser_profile_agents b
                        JOIN browser_profiles p ON p.id = b.profile_id
                        WHERE b.agent_id = ?1 AND (p.owner = ?2 OR (p.private = 0
                            AND (p.owner = 'owner' OR p.proxy IS NULL)))),
                    'first')"
            );
            let profile = connection.query_row(&sql, params![agent_id, person], profile_of)?;
            let sql =
                "SELECT nonce, value FROM browser_profiles WHERE id = ?1 AND value IS NOT NULL";
            let sealed = sealed_address(connection, sql, &profile.id)?;
            Ok((profile, sealed))
        })
        .await
    }

    /// Creates or changes a profile, with the bots that use it, which leave the one they were in.
    /// Without a password, keeps the one it has, unless its address changed. A bot that is in
    /// another person's profile stays there, unless it is the server's owner who asks.
    ///
    /// # Errors
    ///
    /// Fails when the profile is another person's, which only the server's owner changes when it
    /// is not private, or a bot does not exist.
    pub async fn put_browser_profile(
        &self,
        person: PersonId,
        profile: BrowserProfile,
        password: Option<Sealed>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT owner, private, proxy, proxy_user FROM browser_profiles
                WHERE id = ?1";
            let before = connection
                .query_row(sql, [&profile.id], |row| {
                    Ok((
                        row.get::<_, PersonId>(0)?,
                        row.get::<_, bool>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                })
                .optional()?;
            if let Some((owner, private, ..)) = &before
                && *owner != person
                && (*private || person != PersonId::owner())
            {
                return Err(StoreError::NotFound("profile"));
            }
            let same_address = before.as_ref().is_some_and(|(.., proxy, user)| {
                (proxy, user) == (&profile.proxy, &profile.proxy_user)
            });
            // Whoever changes the address says whether it may be near.
            let local = person == PersonId::owner();
            let owner = before.map_or_else(|| person.clone(), |(owner, ..)| owner);
            // Only who it belongs to makes it theirs alone, and the first is everybody's.
            let private = profile.private && !profile.id.is_first() && owner == person;
            let sql = "INSERT INTO browser_profiles
                    (id, name, color, owner, private, proxy, proxy_user)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT (id) DO UPDATE SET name = ?2, color = ?3, private = ?5, proxy = ?6,
                    proxy_user = ?7";
            connection.execute(
                sql,
                params![
                    profile.id,
                    profile.name,
                    profile.color,
                    owner,
                    private,
                    profile.proxy,
                    profile.proxy_user
                ],
            )?;
            // Only the server's owner has its bots go out by a computer of the account.
            if person == PersonId::owner() {
                let sql = "UPDATE browser_profiles SET home = ?2, home_name = ?3,
                    home_or_here = ?4 WHERE id = ?1";
                let home = profile.home.as_ref();
                let values = params![
                    profile.id,
                    home.map(|home| &home.key),
                    home.map(|home| &home.name),
                    home.is_some_and(|home| home.or_here)
                ];
                connection.execute(sql, values)?;
            }
            if !same_address {
                let sql = "UPDATE browser_profiles SET proxy_local = ?2 WHERE id = ?1";
                connection.execute(sql, params![profile.id, local])?;
            }
            if password.is_some() || !same_address {
                let sql = "UPDATE browser_profiles SET nonce = ?2, value = ?3 WHERE id = ?1";
                let (nonce, value) = password.map(|one| (one.nonce, one.value)).unzip();
                connection.execute(sql, params![profile.id, nonce, value])?;
            }
            let sql = "DELETE FROM browser_profile_agents WHERE profile_id = ?1";
            connection.execute(sql, [&profile.id])?;
            if !profile.id.is_first() {
                for agent in &profile.agent_ids {
                    let sql = "INSERT INTO browser_profile_agents (agent_id, profile_id)
                        SELECT id, ?2 FROM agents WHERE id = ?1 AND removed_at IS NULL
                        ON CONFLICT (agent_id) DO UPDATE SET profile_id = ?2
                        WHERE ?3 = 'owner' OR ?3 = (SELECT owner FROM browser_profiles
                            WHERE id = browser_profile_agents.profile_id)";
                    connection.execute(sql, params![agent, profile.id, person])?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Removes a profile of the person, or any not private for the server's owner, but never the
    /// first. Its bots go back to the first.
    ///
    /// # Errors
    ///
    /// Fails when there is no such profile for the person.
    pub async fn remove_browser_profile(
        &self,
        person: PersonId,
        id: ProfileId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM browser_profiles
                WHERE id = ?1 AND id <> 'first'
                    AND (owner = ?2 OR (private = 0 AND ?2 = 'owner'))";
            match connection.execute(sql, params![id, person])? {
                0 => Err(StoreError::NotFound("profile")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Of these folders of the browser, the ones of a bot, a person or a profile that was
    /// removed. A folder is `<bot or p-profile>` for whoever made it and `…@<person>` for each
    /// other; the bare folder of a bot goes too when its maker did.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn gone_browsers(&self, names: Vec<String>) -> Result<Vec<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM people
                        WHERE id = ?2 AND removed_at IS NOT NULL)
                    OR EXISTS (SELECT 1 FROM browser_profiles_gone WHERE 'p-' || id = ?1)
                    OR EXISTS (SELECT 1 FROM agents a WHERE a.id = ?1 AND (a.removed_at IS NOT NULL
                        OR ?2 IS NULL AND EXISTS (SELECT 1 FROM people p
                            WHERE p.id = a.owner AND p.removed_at IS NOT NULL)))";
            let mut gone = connection.prepare_cached(sql)?;
            let mut found = Vec::new();
            for name in names {
                let (kept, person) = match name.split_once('@') {
                    Some((kept, person)) => (kept, Some(person)),
                    None => (name.as_str(), None),
                };
                if gone.query_row(params![kept, person], |row| row.get(0))? {
                    found.push(name);
                }
            }
            Ok(found)
        })
        .await
    }

    /// What this person taught the bot.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn taught(
        &self,
        person: PersonId,
        agent_id: AgentId,
    ) -> Result<Vec<Taught>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, agent_id, name, steps FROM browser_taught
                WHERE owner = ?1 AND agent_id = ?2 ORDER BY created_at, id";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_map(params![person, agent_id], taught_of)?;
            Ok(found.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_taught(
        &self,
        person: PersonId,
        taught: Taught,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO browser_taught (id, agent_id, owner, name, steps, created_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            let values = params![
                taught.id,
                taught.agent_id,
                person,
                taught.name,
                taught.steps,
                at
            ];
            connection.execute(sql, values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_taught(&self, person: PersonId, id: TaughtId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM browser_taught WHERE id = ?1 AND owner = ?2";
            connection.execute(sql, params![id, person])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The sites where advertising is fetched too.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browser_whole(&self) -> Result<Vec<String>, StoreError> {
        self.column("SELECT site FROM browser_whole").await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_browser_whole(&self, site: String, whole: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = if whole {
                "INSERT OR IGNORE INTO browser_whole (site) VALUES (?1)"
            } else {
                "DELETE FROM browser_whole WHERE site = ?1"
            };
            connection.execute(sql, [&site])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
