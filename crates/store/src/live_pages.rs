//! The pages a bot keeps for a person, their versions and the link to look at one.
//!
//! A change reads and writes the page in one transaction, so that two at once are both kept, and
//! leaves behind what the page was before it.

mod blocks;
mod links;
mod made;

use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use serde::Serialize;

use crate::{
    AgentId, ConversationId, LivePageId, PersonId, Sight, Store, StoreError,
    binned::{self, Gone},
};

pub use blocks::{Block, Body, CheckLine, Dated, Number, Part, Tone};
pub use links::{LinkRow, LinkState, Opened};
pub use made::{Made, MadeKind};

/// Versions kept of each page, besides the current one.
const KEPT_VERSIONS: u32 = 50;
/// Pages a person keeps at most.
const MOST_KEPT: u32 = 500;
const MISSING: &str = "page";

/// The drawings a page may have, the first one when none is named.
const ICONS: [&str; 12] = [
    "fileText",
    "plane",
    "wallet",
    "bookOpen",
    "pill",
    "heartPulse",
    "calendar",
    "car",
    "house",
    "utensils",
    "gift",
    "shoppingCart",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePage {
    pub id: LivePageId,
    pub title: String,
    pub icon: String,
    /// The bot that keeps it.
    pub agent_id: AgentId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    pub version: u32,
    pub changed_at: i64,
    /// Among the pages, and not only shown in a conversation.
    pub kept: bool,
    pub everybody: bool,
    /// Of whoever asks for it, who alone changes it.
    pub mine: bool,
    pub blocks: Vec<Block>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkState>,
}

/// A page in the list of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePageLine {
    pub id: LivePageId,
    pub title: String,
    pub icon: String,
    pub agent_id: AgentId,
    pub changed_at: i64,
    pub mine: bool,
}

#[derive(Debug, Clone)]
pub struct NewLivePage {
    pub id: LivePageId,
    pub owner: PersonId,
    pub agent_id: AgentId,
    pub conversation_id: ConversationId,
    /// Empty for one only shown.
    pub title: String,
    pub icon: Option<String>,
    pub blocks: Vec<Body>,
    pub kept: bool,
    pub at: i64,
}

/// One thing to do to a page.
#[derive(Debug, Clone)]
pub enum LivePageChange {
    /// Puts one block in the place of that of `id`, takes it out without `to`, or adds one at
    /// the end without `id`.
    Block {
        id: Option<u32>,
        to: Option<Body>,
    },
    Title(String),
    /// A touch on a line of a checklist, which makes no version.
    Tick {
        block: u32,
        item: usize,
        done: bool,
    },
    /// Back to what it was before the last change.
    Before,
}

impl Store {
    /// # Errors
    ///
    /// Fails with [`StoreError::Refused`] when a block is not as it has to be.
    pub async fn new_live_page(&self, new: NewLivePage) -> Result<LivePage, StoreError> {
        let write = move |connection: &Connection| {
            let (owner, id) = (new.owner.clone(), new.id.clone());
            insert(connection, new)?;
            select(connection, &Some(owner), &id)
        };
        self.writer.write(write).await
    }

    /// The pages `sight` keeps and those shared by their owners, the latest changed first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn live_pages(&self, sight: Sight) -> Result<Vec<LivePageLine>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, title, icon, agent_id, changed_at, ifnull(owner = ?1, 0)
                FROM pages WHERE kept AND (owner = ?1 OR everybody)
                ORDER BY changed_at DESC, id";
            let mut query = connection.prepare_cached(sql)?;
            let lines = query.query_map([&sight], |row| {
                Ok(LivePageLine {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    icon: row.get(2)?,
                    agent_id: row.get(3)?,
                    changed_at: row.get(4)?,
                    mine: row.get(5)?,
                })
            })?;
            Ok(lines.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such page for `sight`.
    pub async fn live_page(&self, sight: Sight, id: LivePageId) -> Result<LivePage, StoreError> {
        self.read(move |connection| select(connection, &sight, &id))
            .await
    }

    /// Changes a page of `person`. What was only shown in a conversation is also ticked by
    /// whoever takes part in it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such page for them, or what results is not as it has to be.
    pub async fn change_live_page(
        &self,
        person: PersonId,
        id: LivePageId,
        change: LivePageChange,
        at: i64,
    ) -> Result<LivePage, StoreError> {
        let work = move |connection: &Connection, page: &LivePage, _: &PersonId| {
            let versioned = !matches!(change, LivePageChange::Tick { .. });
            // What was only shown is answered by touch by whoever takes part.
            if !page.mine && (page.kept || versioned) {
                let why = "only who keeps the page changes it".to_owned();
                return Err(StoreError::Refused(why));
            }
            let (title, blocks) = changed(connection, page, change)?;
            if versioned {
                blocks::check(&blocks).map_err(StoreError::Refused)?;
                // Those it had stay, even when their conversation is gone.
                let new = blocks.iter().filter(|block| !page.blocks.contains(block));
                pictures_of(connection, new, page.conversation_id.as_ref())?;
                keep_version(connection, page)?;
            }
            let sql = "UPDATE pages SET title = ?2, blocks = ?3, version = version + ?4,
                    changed_at = ?5 WHERE id = ?1";
            let step = u32::from(versioned);
            connection.execute(sql, params![page.id, title, json(&blocks)?, step, at])?;
            Ok(())
        };
        self.on_live_page(person, id, work).await
    }

    /// Puts among the pages what was only shown, as one of `person`.
    ///
    /// # Errors
    ///
    /// Fails when there is no such thing shown.
    pub async fn keep_live_page(
        &self,
        person: PersonId,
        id: LivePageId,
        at: i64,
    ) -> Result<LivePage, StoreError> {
        let work = move |connection: &Connection, page: &LivePage, person: &PersonId| {
            if !page.kept {
                room(connection, person)?;
                let title = page.blocks.iter().find_map(|block| block.body.title());
                let sql = "UPDATE pages SET kept = 1, owner = ?2, title = ?3, changed_at = ?4
                    WHERE id = ?1";
                let title = title.unwrap_or_default();
                connection.execute(sql, params![page.id, person, title, at])?;
            }
            Ok(())
        };
        self.on_live_page(person, id, work).await
    }

    /// Does `work` to a page `person` sees and tells how it stands then, all at once.
    async fn on_live_page(
        &self,
        person: PersonId,
        id: LivePageId,
        work: impl FnOnce(&Connection, &LivePage, &PersonId) -> Result<(), StoreError> + Send + 'static,
    ) -> Result<LivePage, StoreError> {
        let write = move |connection: &Connection| {
            let sight = Some(person.clone());
            let page = select(connection, &sight, &id)?;
            work(connection, &page, &person)?;
            select(connection, &sight, &id)
        };
        self.writer.write(write).await
    }

    /// Lets whoever uses the server look at a page of `person`, or only them again.
    ///
    /// # Errors
    ///
    /// Fails when they have no such page.
    pub async fn share_live_page(
        &self,
        person: PersonId,
        id: LivePageId,
        everybody: bool,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let sql = "UPDATE pages SET everybody = ?3 WHERE id = ?1 AND owner = ?2";
            one(connection.execute(sql, params![id, person, everybody])?)
        };
        self.writer.write(write).await
    }

    /// Removes a page of `person` with its versions and its link.
    ///
    /// # Errors
    ///
    /// Fails when they have no such page.
    pub async fn remove_live_page(
        &self,
        person: PersonId,
        id: LivePageId,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            binned::keeping(connection, Gone::LivePage(&id), &person, |connection| {
                let sql = "DELETE FROM pages WHERE id = ?1 AND owner = ?2";
                one(connection.execute(sql, params![id, person])?)
            })
        };
        self.writer.write(write).await
    }
}

fn one(rows: usize) -> Result<(), StoreError> {
    if rows == 0 {
        return Err(StoreError::NotFound(MISSING));
    }
    Ok(())
}

/// Makes a page, inside whatever write the caller is in.
pub(crate) fn insert(connection: &Connection, new: NewLivePage) -> Result<(), StoreError> {
    let blocks: Vec<Block> = (1..)
        .zip(new.blocks)
        .map(|(id, body)| Block { id, body })
        .collect();
    blocks::check(&blocks).map_err(StoreError::Refused)?;
    pictures_of(connection, &blocks, Some(&new.conversation_id))?;
    let title = if new.kept {
        room(connection, &new.owner)?;
        blocks::title(&new.title).map_err(StoreError::Refused)?
    } else {
        String::new()
    };
    let icon = new.icon.as_deref().unwrap_or(ICONS[0]);
    if !ICONS.contains(&icon) {
        let known = ICONS.join(", ");
        return Err(StoreError::Refused(format!("the icon is one of: {known}")));
    }
    let sql = "INSERT INTO pages (id, owner, agent_id, conversation_id, title, icon,
            blocks, kept, changed_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";
    connection.execute(
        sql,
        params![
            new.id,
            new.owner,
            new.agent_id,
            new.conversation_id,
            title,
            icon,
            json(&blocks)?,
            new.kept,
            new.at
        ],
    )?;
    Ok(())
}

fn select(connection: &Connection, sight: &Sight, id: &LivePageId) -> Result<LivePage, StoreError> {
    let sql = "SELECT p.id, p.title, p.icon, p.agent_id, p.conversation_id, p.version,
            p.changed_at, p.kept, p.everybody, ifnull(p.owner = ?2, 0), p.blocks, l.until,
            l.password IS NOT NULL
        FROM pages p LEFT JOIN page_links l ON l.page_id = p.id
        WHERE p.id = ?1 AND (p.owner = ?2 OR p.everybody OR NOT p.kept AND NOT EXISTS (
            SELECT 1 FROM conversations c WHERE c.id = p.conversation_id
                AND c.owner IS NOT NULL AND c.owner IS NOT ?2))";
    let page = connection
        .prepare_cached(sql)?
        .query_row(params![id, sight], read_page)
        .optional()?;
    page.ok_or(StoreError::NotFound(MISSING))
}

fn read_page(row: &Row<'_>) -> rusqlite::Result<LivePage> {
    let mine: bool = row.get(9)?;
    let until: Option<i64> = row.get(11)?;
    let link = match until {
        // Only who keeps the page is told of its link.
        Some(until) if mine => Some(LinkState {
            until,
            password: row.get(12)?,
        }),
        _ => None,
    };
    Ok(LivePage {
        id: row.get(0)?,
        title: row.get(1)?,
        icon: row.get(2)?,
        agent_id: row.get(3)?,
        conversation_id: row.get(4)?,
        version: row.get(5)?,
        changed_at: row.get(6)?,
        kept: row.get(7)?,
        everybody: row.get(8)?,
        mine,
        blocks: blocks_of(row, 10)?,
        link,
    })
}

fn blocks_of(row: &Row<'_>, at: usize) -> rusqlite::Result<Vec<Block>> {
    let text: String = row.get(at)?;
    serde_json::from_str(&text)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(at, Type::Text, error.into()))
}

fn json(blocks: &[Block]) -> Result<String, StoreError> {
    serde_json::to_string(blocks)
        .map_err(|_| StoreError::Refused("the page could not be written".to_owned()))
}

/// The title and the blocks the page has after a change.
fn changed(
    connection: &Connection,
    page: &LivePage,
    change: LivePageChange,
) -> Result<(String, Vec<Block>), StoreError> {
    let mut title = page.title.clone();
    let mut blocks = page.blocks.clone();
    let no_block = || StoreError::Refused("the page has no such block".to_owned());
    let place = |blocks: &[Block], id: u32| {
        blocks
            .iter()
            .position(|block| block.id == id)
            .ok_or_else(no_block)
    };
    match change {
        LivePageChange::Block { id: Some(id), to } => {
            let at = place(&blocks, id)?;
            match to {
                Some(body) => blocks[at].body = body,
                None => {
                    blocks.remove(at);
                }
            }
        }
        LivePageChange::Block { id: None, to } => {
            let body = to.ok_or_else(no_block)?;
            let id = blocks
                .iter()
                .map(|block| block.id)
                .max()
                .unwrap_or_default()
                + 1;
            blocks.push(Block { id, body });
        }
        LivePageChange::Title(to) => title = blocks::title(&to).map_err(StoreError::Refused)?,
        LivePageChange::Tick { block, item, done } => {
            let at = place(&blocks, block)?;
            let Body::Checklist { items, .. } = &mut blocks[at].body else {
                return Err(no_block());
            };
            items.get_mut(item).ok_or_else(no_block)?.done = done;
        }
        LivePageChange::Before => {
            let sql = "SELECT title, blocks FROM page_versions
                WHERE page_id = ?1 AND version = ?2";
            let before = connection
                .query_row(sql, params![page.id, page.version - 1], |row| {
                    Ok((row.get(0)?, blocks_of(row, 1)?))
                })
                .optional()?;
            let nothing = || StoreError::Refused("there is no version before this".to_owned());
            (title, blocks) = before.ok_or_else(nothing)?;
        }
    }
    Ok((title, blocks))
}

fn keep_version(connection: &Connection, page: &LivePage) -> Result<(), StoreError> {
    let sql = "INSERT INTO page_versions (page_id, version, title, blocks) VALUES (?1, ?2, ?3, ?4)";
    connection.execute(
        sql,
        params![page.id, page.version, page.title, json(&page.blocks)?],
    )?;
    let sql = "DELETE FROM page_versions WHERE page_id = ?1 AND version <= ?2";
    let oldest = page.version.saturating_sub(KEPT_VERSIONS);
    connection.execute(sql, params![page.id, oldest])?;
    Ok(())
}

fn room(connection: &Connection, owner: &PersonId) -> Result<(), StoreError> {
    let sql = "SELECT count(*) FROM pages WHERE owner = ?1 AND kept";
    let kept: u32 = connection.query_row(sql, [owner], |row| row.get(0))?;
    if kept >= MOST_KEPT {
        let why = format!("there are {MOST_KEPT} pages already");
        return Err(StoreError::Refused(why));
    }
    Ok(())
}

/// A picture of a page is one of those sent to its conversation.
fn pictures_of<'a>(
    connection: &Connection,
    blocks: impl IntoIterator<Item = &'a Block>,
    conversation_id: Option<&ConversationId>,
) -> Result<(), StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM attachments
        WHERE id = ?1 AND conversation_id = ?2 AND kind = 'image')";
    for block in blocks {
        let Body::Image { file, .. } = &block.body else {
            continue;
        };
        let here: bool =
            connection.query_row(sql, params![file, conversation_id], |row| row.get(0))?;
        if !here {
            let why = "a picture is one the person sent to this conversation".to_owned();
            return Err(StoreError::Refused(why));
        }
    }
    Ok(())
}
