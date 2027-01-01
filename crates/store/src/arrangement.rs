//! The order each person gave to their bots, their groups and the apps of the menu.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::{Muted, OwnWay, PersonId, Shelved, Store, StoreError, access::seen, contacts, way};

/// Keys of apps a menu may hold: far more than there are, so that no one fills the database.
const MENU_ROOM: usize = 40;
const LONGEST_KEY: usize = 40;
/// A file is told apart by its conversation and its path.
const LONGEST_MADE: usize = 400;
const MADE_ROOM: usize = 100;
const UNREAD_ROOM: usize = 200;

/// What can be put in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arrangeable {
    Bot,
    Group,
    App,
    /// A page or a file a bot made: only pinned or not.
    Made,
    /// A conversation left for later: `pinned` while it is.
    Unread,
}

impl Arrangeable {
    fn as_str(self) -> &'static str {
        match self {
            Self::Bot => "bot",
            Self::Group => "group",
            Self::App => "app",
            Self::Made => "made",
            Self::Unread => "unread",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Placed {
    pub id: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
}

/// All a person arranged, each list in its order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Arrangement {
    /// Every bot but the assistant, the pinned first. Empty until the person moves one.
    pub bots: Vec<Placed>,
    /// The pinned groups only: the others go by when they were last used.
    pub groups: Vec<String>,
    /// The apps of the menu. Empty until the person chooses.
    pub apps: Vec<String>,
    /// The bots this person does not list. They go on working.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// What the bots made and the person keeps on top.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub made: Vec<String>,
    /// The conversations the person marked as not read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<String>,
    /// The bots and groups whose notices the person turned off, those that are over too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub muted: Vec<Muted>,
    /// The bots the person keeps in a folder.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shelved: Vec<Shelved>,
    /// The models this person keeps out of the lists where one is chosen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
    /// The program the way this person has it.
    #[serde(skip_serializing_if = "OwnWay::is_default")]
    pub way: OwnWay,
}

/// One thing taken to another place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub kind: Arrangeable,
    pub id: String,
    /// For a bot and a group, whether it stays on top; for an app, whether it is in the menu.
    pub pinned: bool,
    /// What it goes ahead of. Without one, or with one that is gone, it goes last.
    pub before: Option<String>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn arrangement(&self, person: PersonId) -> Result<Arrangement, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT kind, id, pinned FROM arrangement WHERE person = ?1
                ORDER BY kind, place";
            let mut query = connection.prepare_cached(sql)?;
            let mut rows = query.query([&person])?;
            let mut arrangement = Arrangement::default();
            while let Some(row) = rows.next()? {
                let (kind, id): (String, String) = (row.get(0)?, row.get(1)?);
                match kind.as_str() {
                    "bot" => arrangement.bots.push(Placed {
                        id,
                        pinned: row.get(2)?,
                    }),
                    "group" => arrangement.groups.push(id),
                    "made" => arrangement.made.push(id),
                    "unread" => arrangement.unread.push(id),
                    _ => arrangement.apps.push(id),
                }
            }
            let sql = "SELECT agent_id FROM hidden_bots WHERE person = ?1 ORDER BY agent_id";
            let mut query = connection.prepare_cached(sql)?;
            let hidden = query.query_map([&person], |row| row.get(0))?;
            arrangement.hidden = hidden.collect::<rusqlite::Result<_>>()?;
            let sql = "SELECT model FROM hidden_models WHERE person = ?1 ORDER BY model";
            let mut query = connection.prepare_cached(sql)?;
            let models = query.query_map([&person], |row| row.get(0))?;
            arrangement.models = models.collect::<rusqlite::Result<_>>()?;
            arrangement.muted = contacts::muted(connection, &person)?;
            arrangement.shelved = contacts::shelved(connection, &person)?;
            arrangement.way = way::read(connection, &person)?;
            Ok(arrangement)
        })
        .await
    }

    /// Takes one thing to another place, reading the list and writing it in one transaction, so
    /// that two devices at once never lose one. What is gone, or is not for this person to see,
    /// changes nothing. Says whether something changed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn arrange(&self, person: PersonId, moved: Move) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let before = current(connection, &person, moved.kind)?;
            let known = match moved.kind {
                Arrangeable::Bot => before.iter().any(|one| one.id == moved.id),
                Arrangeable::Group => is_group(connection, &person, &moved.id)?,
                Arrangeable::App => is_key(&moved.id) && before.len() < MENU_ROOM,
                Arrangeable::Made => moved.id.len() <= LONGEST_MADE && before.len() < MADE_ROOM,
                Arrangeable::Unread => {
                    is_conversation(connection, &person, &moved.id)? && before.len() < UNREAD_ROOM
                }
            };
            if !known {
                return Ok(false);
            }
            let after = placed(&before, &moved);
            if after == before {
                return Ok(false);
            }
            write(connection, &person, moved.kind, &after)?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Keeps the menu a browser already had, for a person who has none here. Says whether it was
    /// kept.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn start_menu(
        &self,
        person: PersonId,
        keys: Vec<String>,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            if !current(connection, &person, Arrangeable::App)?.is_empty() {
                return Ok(false);
            }
            let mut menu: Vec<Placed> = Vec::new();
            for id in keys.into_iter().filter(|key| is_key(key)).take(MENU_ROOM) {
                if menu.iter().all(|one| one.id != id) {
                    menu.push(Placed { id, pinned: true });
                }
            }
            write(connection, &person, Arrangeable::App, &menu)?;
            Ok(!menu.is_empty())
        };
        self.writer.write(change).await
    }
}

/// The server does not know the apps of the screen, so it only holds their keys to a shape.
fn is_key(id: &str) -> bool {
    (1..=LONGEST_KEY).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_lowercase())
}

/// A conversation with more than one bot that the person sees.
pub(crate) fn is_group(
    connection: &Connection,
    person: &PersonId,
    id: &str,
) -> rusqlite::Result<bool> {
    let sql = "SELECT count(*) > 1 FROM participants WHERE conversation_id = ?1";
    let several: bool = connection.query_row(sql, [id], |row| row.get(0))?;
    Ok(several && is_conversation(connection, person, id)?)
}

fn is_conversation(connection: &Connection, person: &PersonId, id: &str) -> rusqlite::Result<bool> {
    let seen = seen("c", 2);
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM conversations c
            WHERE c.id = ?1 AND c.removed_at IS NULL AND c.unkept_of IS NULL AND {seen})"
    );
    connection.query_row(&sql, params![id, person], |row| row.get(0))
}

/// A whole list as it stands. The bots are all there: the ones never moved come last, oldest
/// first, as the screen shows them.
fn current(
    connection: &Connection,
    person: &PersonId,
    kind: Arrangeable,
) -> rusqlite::Result<Vec<Placed>> {
    let sql = if kind == Arrangeable::Bot {
        "SELECT a.id, ifnull(o.pinned, 0) FROM agents a
            LEFT JOIN arrangement o ON o.person = ?1 AND o.kind = ?2 AND o.id = a.id
            WHERE a.removed_at IS NULL AND a.id IS NOT
                (SELECT assistant_id FROM preferences WHERE person_id = ?1)
            ORDER BY o.place IS NULL, o.place, a.created_at, a.id"
    } else {
        "SELECT id, pinned FROM arrangement WHERE person = ?1 AND kind = ?2 ORDER BY place"
    };
    let mut query = connection.prepare_cached(sql)?;
    let rows = query.query_map(params![person, kind.as_str()], |row| {
        Ok(Placed {
            id: row.get(0)?,
            pinned: row.get(1)?,
        })
    })?;
    rows.collect()
}

/// The list with the thing where it was taken. The pinned stay ahead of the others, and only
/// the bots keep a place without being pinned.
fn placed(list: &[Placed], moved: &Move) -> Vec<Placed> {
    let mut list: Vec<Placed> = list
        .iter()
        .filter(|one| one.id != moved.id)
        .cloned()
        .collect();
    if moved.kind != Arrangeable::Bot && !moved.pinned {
        return list;
    }
    let pinned = list.iter().filter(|one| one.pinned).count();
    let (first, last) = if moved.pinned {
        (0, pinned)
    } else {
        (pinned, list.len())
    };
    let wanted = moved
        .before
        .as_ref()
        .and_then(|before| list.iter().position(|one| one.id == *before));
    let at = wanted.unwrap_or(last).clamp(first, last);
    list.insert(
        at,
        Placed {
            id: moved.id.clone(),
            pinned: moved.pinned,
        },
    );
    list
}

fn write(
    connection: &Connection,
    person: &PersonId,
    kind: Arrangeable,
    list: &[Placed],
) -> rusqlite::Result<()> {
    let sql = "DELETE FROM arrangement WHERE person = ?1 AND kind = ?2";
    connection.execute(sql, params![person, kind.as_str()])?;
    let sql = "INSERT INTO arrangement (person, kind, id, place, pinned)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    let mut insert = connection.prepare_cached(sql)?;
    for (place, one) in (0_i64..).zip(list) {
        insert.execute(params![person, kind.as_str(), one.id, place, one.pinned])?;
    }
    Ok(())
}
