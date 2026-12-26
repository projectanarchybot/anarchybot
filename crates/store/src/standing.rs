//! All that may be done without asking, wherever it is kept: since when, how often it was used,
//! and how it is taken back. A new place that keeps such a leave belongs here.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    AgentId, Area, Level, PersonId, Store, StoreError, Trust,
    access::{changes, seen, used},
    items,
};

/// One leave a person may take back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    /// Names it, to take it back by.
    pub key: String,
    pub agent_id: AgentId,
    #[serde(flatten)]
    pub leave: Leave,
    /// Absent for one given before this was kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// Times it let something go without asking. Absent when it was not counted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uses: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Leave {
    /// A yes for good to exactly one thing, in one conversation.
    Yes { what: String },
    /// The bot acts by itself.
    Alone,
    /// The bot goes ahead by itself in one area.
    Area { area: Area },
    /// The bot goes ahead by itself with an app.
    App { name: String },
    /// A tool that spends and is not asked for.
    Spends { name: String, tool: String },
    /// Purchases up to a limit.
    #[serde(rename_all = "camelCase")]
    Pays {
        each_limit: u64,
        day_limit: u64,
        currency: String,
    },
    /// Signing in on a site with a password kept.
    Site { site: String },
}

/// A leave, with what takes it back.
struct Held {
    standing: Standing,
    by: Takes,
}

enum Takes {
    Yes(String),
    Alone,
    Area(Area),
    App(String),
    Spends(String, String),
    Pays,
    Site(String),
}

impl Store {
    /// All that goes without asking among what the person sees and may change, the newest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn standing(&self, person: PersonId) -> Result<Vec<Standing>, StoreError> {
        let mask = self.mask();
        let mut held = self
            .read(move |connection| list(connection, &person))
            .await?;
        for one in &mut held {
            if let Leave::Yes { what } = &mut one.standing.leave {
                mask.hide(what);
            }
        }
        held.sort_by(|a, b| b.standing.since.cmp(&a.standing.since));
        Ok(held.into_iter().map(|one| one.standing).collect())
    }

    /// Takes back the leave of `key`, or every one the person is shown. One that is not theirs to
    /// take is as one that is not there.
    ///
    /// # Errors
    ///
    /// Fails when there is no such leave, or the database cannot be written.
    pub async fn take_back(&self, person: PersonId, key: Option<String>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let mut held = list(connection, &person)?;
            if let Some(key) = &key {
                held.retain(|one| one.standing.key == *key);
                if held.is_empty() {
                    return Err(StoreError::NotFound("leave"));
                }
            }
            for one in held {
                take(connection, &person, &one)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Counts a use of each of these leaves, by their keys. Without waiting.
    pub fn leaves_used(&self, keys: Vec<String>) {
        self.writer.write_later(move |connection| {
            let sql = "INSERT INTO standing (key, uses) VALUES (?1, 1)
                ON CONFLICT (key) DO UPDATE SET uses = uses + 1";
            let mut count = connection.prepare_cached(sql)?;
            for key in &keys {
                count.execute([key])?;
            }
            Ok(())
        });
    }
}

fn list(connection: &Connection, person: &PersonId) -> Result<Vec<Held>, StoreError> {
    let kept = kept(connection)?;
    let mut held = Vec::new();
    let mut add = |key: String, agent_id: AgentId, leave: Leave, by: Takes| {
        let found = kept.get(&key);
        let since = found.and_then(|(since, _)| *since);
        let uses = found.map(|(_, uses)| *uses);
        held.push(Held {
            standing: Standing {
                key,
                agent_id,
                leave,
                since,
                uses,
            },
            by,
        });
    };
    let mine = format!(
        "a.removed_at IS NULL AND {} AND {}",
        used("a", "?1"),
        changes("a", 1)
    );

    let sql = format!("SELECT a.id FROM agents a WHERE a.autonomy = 'act' AND {mine}");
    let mut query = connection.prepare(&sql)?;
    for found in query.query_map([person], |row| row.get::<_, AgentId>(0))? {
        let id = found?;
        add(
            format!("bot:{}", id.as_str()),
            id,
            Leave::Alone,
            Takes::Alone,
        );
    }

    let sql =
        format!("SELECT a.id, t.data FROM trust t JOIN agents a ON a.id = t.agent_id WHERE {mine}");
    let mut query = connection.prepare(&sql)?;
    let trusts = query.query_map([person], |row| {
        Ok((row.get::<_, AgentId>(0)?, items::json::<Trust>(row, 1)?))
    })?;
    let names = names(connection)?;
    for found in trusts {
        let (id, trust) = found?;
        let Some(trust) = trust else { continue };
        for (area, level) in &trust.areas {
            if *level == Level::Does {
                let key = format!("area:{}:{}", id.as_str(), area.as_str());
                let leave = Leave::Area { area: *area };
                add(key, id.clone(), leave, Takes::Area(*area));
            }
        }
        for (app, tools) in &trust.spends {
            let app = app.to_string();
            let name = names.get(&app).cloned().unwrap_or_else(|| app.clone());
            for (tool, spends) in tools {
                if !spends {
                    let key = format!("spend:{}:{app}:{tool}", id.as_str());
                    let leave = Leave::Spends {
                        name: name.clone(),
                        tool: tool.clone(),
                    };
                    add(
                        key,
                        id.clone(),
                        leave,
                        Takes::Spends(app.clone(), tool.clone()),
                    );
                }
            }
        }
    }

    let sql = format!(
        "SELECT a.id, c.id, c.name FROM agent_connectors l JOIN agents a ON a.id = l.agent_id
            JOIN connectors c ON c.id = l.connector_id WHERE l.level = 'does' AND {mine}"
    );
    let mut query = connection.prepare(&sql)?;
    let apps = query.query_map([person], |row| {
        Ok((
            row.get::<_, AgentId>(0)?,
            row.get::<_, String>(1)?,
            row.get(2)?,
        ))
    })?;
    for found in apps {
        let (id, app, name) = found?;
        let key = format!("app:{}:{app}", id.as_str());
        add(key, id, Leave::App { name }, Takes::App(app));
    }

    let used_agent = format!("a.removed_at IS NULL AND {}", used("a", "?1"));
    let sql = format!(
        "SELECT a.id, p.each_limit, p.day_limit, p.currency,
            (SELECT count(*) FROM pay_alone_spending s WHERE s.agent_id = a.id AND s.person = ?1)
        FROM pay_alone p JOIN agents a ON a.id = p.agent_id
        WHERE p.person = ?1 AND {used_agent}"
    );
    let mut query = connection.prepare(&sql)?;
    let paid = query.query_map([person], |row| {
        let leave = Leave::Pays {
            each_limit: row.get(1)?,
            day_limit: row.get(2)?,
            currency: row.get(3)?,
        };
        Ok((row.get::<_, AgentId>(0)?, leave, row.get::<_, u32>(4)?))
    })?;
    let mut counted = Vec::new();
    for found in paid {
        let (id, leave, times) = found?;
        let key = format!("pay:{}:{}", id.as_str(), person.as_str());
        counted.push((key.clone(), times));
        add(key, id, leave, Takes::Pays);
    }

    let sql = format!(
        "SELECT a.id, p.id, p.site FROM site_password_agents s
            JOIN site_passwords p ON p.id = s.password_id AND p.owner = ?1
            JOIN agents a ON a.id = s.agent_id WHERE {used_agent}"
    );
    let mut query = connection.prepare(&sql)?;
    let sites = query.query_map([person], |row| {
        Ok((
            row.get::<_, AgentId>(0)?,
            row.get::<_, String>(1)?,
            row.get(2)?,
        ))
    })?;
    for found in sites {
        let (id, password, site) = found?;
        let key = format!("site:{password}:{}", id.as_str());
        add(key, id, Leave::Site { site }, Takes::Site(password));
    }

    yes_for_good(connection, person, &mut held)?;
    // A payment made alone is kept for itself: that count is the true one.
    for (key, times) in counted {
        for one in &mut held {
            if one.standing.key == key {
                one.standing.uses = Some(times);
            }
        }
    }
    Ok(held)
}

/// The requests answered "always" that still hold, each once, however many times it was said.
fn yes_for_good(
    connection: &Connection,
    person: &PersonId,
    held: &mut Vec<Held>,
) -> Result<(), StoreError> {
    let sql = format!(
        "SELECT min(a.id), a.agent_id, coalesce(a.reason, a.command, a.target),
            min(a.answered_at), sum(max(a.uses, 0)), min(a.uses)
        FROM approvals a JOIN conversations c ON c.id = a.conversation_id
            JOIN agents g ON g.id = a.agent_id AND g.removed_at IS NULL
        WHERE a.answer = 'always' AND NOT a.revoked AND NOT a.each_time AND c.unkept_of IS NULL
            AND {} AND {}
        GROUP BY a.conversation_id, a.agent_id, a.folder, a.tool, a.input",
        seen("c", 1),
        used("g", "?1")
    );
    let mut query = connection.prepare(&sql)?;
    let mut rows = query.query(params![person])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let total: u32 = row.get(4)?;
        let counted = row.get::<_, i64>(5)? >= 0;
        held.push(Held {
            standing: Standing {
                key: format!("yes:{id}"),
                agent_id: row.get(1)?,
                leave: Leave::Yes { what: row.get(2)? },
                since: row.get(3)?,
                uses: (counted || total > 0).then_some(total),
            },
            by: Takes::Yes(id),
        });
    }
    Ok(())
}

/// What is kept of each leave that is not a yes to a request: since when, and its uses.
fn kept(connection: &Connection) -> rusqlite::Result<HashMap<String, (Option<i64>, u32)>> {
    let mut query = connection.prepare("SELECT key, since, uses FROM standing")?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))?;
    rows.collect()
}

/// The names of the apps, by their ids.
fn names(connection: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut query = connection.prepare("SELECT id, name FROM connectors")?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}

fn take(connection: &Connection, person: &PersonId, one: &Held) -> Result<(), StoreError> {
    let agent = &one.standing.agent_id;
    match &one.by {
        Takes::Yes(id) => {
            let sql = "UPDATE approvals SET revoked = 1 WHERE answer = 'always'
                AND (conversation_id, agent_id, folder, tool, input) = (SELECT conversation_id,
                    agent_id, folder, tool, input FROM approvals WHERE id = ?1)";
            connection.execute(sql, [id])?;
        }
        Takes::Alone => {
            connection.execute("UPDATE agents SET autonomy = 'ask' WHERE id = ?1", [agent])?;
        }
        Takes::Area(area) => change_trust(connection, agent, |trust| {
            trust.areas.insert(*area, Level::Prepares);
        })?,
        Takes::Spends(app, tool) => change_trust(connection, agent, |trust| {
            trust.spends.retain(|id, tools| {
                if id.to_string() == *app {
                    tools.remove(tool);
                }
                !tools.is_empty()
            });
        })?,
        Takes::App(app) => {
            let sql = "UPDATE agent_connectors SET level = 'asks'
                WHERE agent_id = ?1 AND connector_id = ?2";
            connection.execute(sql, params![agent, app])?;
        }
        Takes::Pays => {
            let sql = "DELETE FROM pay_alone WHERE agent_id = ?1 AND person = ?2";
            connection.execute(sql, params![agent, person])?;
        }
        Takes::Site(password) => {
            let sql = "DELETE FROM site_password_agents WHERE password_id = ?1 AND agent_id = ?2";
            connection.execute(sql, params![password, agent])?;
        }
    }
    // A Codex thread keeps what it was allowed when it began.
    let sql = "DELETE FROM sessions WHERE agent_id = ?1 AND engine = 'codex'";
    connection.execute(sql, [agent])?;
    Ok(())
}

fn change_trust(
    connection: &Connection,
    agent: &AgentId,
    change: impl FnOnce(&mut Trust),
) -> Result<(), StoreError> {
    let sql = "SELECT data FROM trust WHERE agent_id = ?1";
    let kept = connection
        .query_row(sql, [agent], |row| items::json::<Trust>(row, 0))
        .optional()?;
    let Some(mut trust) = kept.flatten() else {
        return Ok(());
    };
    change(&mut trust);
    let sql = "UPDATE trust SET data = ?2 WHERE agent_id = ?1";
    connection.execute(sql, params![agent, items::written(&trust)])?;
    Ok(())
}
