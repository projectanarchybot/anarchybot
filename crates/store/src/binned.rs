//! The bin: what a person removes stays for a while, out of every list, search and briefing,
//! and can be brought back. Its rows leave the tables everything reads, so nothing that reads
//! has to know about it.

mod back;
mod caught;

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    AgentId, AttachmentId, AutomationId, BinId, BinKind, ConversationId, FlowId, FolderId, Item,
    LivePageId, NoteId, PageId, PersonId, RoutineId, Store, StoreError, items, moving::column,
};

/// How many rows of one entry are deleted in one write, for the others not to wait.
const PIECE: u32 = 500;
/// The most entries a list shows.
const LISTED: u32 = 500;

/// Something an entry pointed to that is not there any more when it comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BinMissing {
    Bot,
    Flow,
    Conversation,
    Folder,
    /// The link or key it had does not come back.
    Link,
}

/// One thing in the bin, as a person sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BinEntry {
    pub id: BinId,
    pub kind: BinKind,
    /// The id of what was removed, which undoing right after names.
    pub subject: String,
    pub name: String,
    /// Of a file its extension, of a thing its kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    pub at: i64,
    /// Who removed it, when it was not the person who reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// What came back from the bin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BroughtBack {
    pub kind: BinKind,
    /// The id of what came back.
    pub subject: String,
    pub missing: Vec<BinMissing>,
    /// The conversation of a file, or the one that came back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    /// The routines that are on again and have to be given their next time.
    #[serde(skip)]
    pub routines: Vec<RoutineId>,
}

/// What is being removed, for the bin to know its name and whose it is.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Gone<'a> {
    Conversation(&'a ConversationId),
    Bot(&'a AgentId),
    Routine(&'a RoutineId),
    Automation(&'a AutomationId),
    Flow(&'a FlowId),
    Note(&'a NoteId),
    Page(&'a PageId),
    LivePage(&'a LivePageId),
    Folder(&'a FolderId),
    File(&'a AttachmentId),
}

/// What an entry says of what was removed.
struct About {
    name: String,
    sort: Option<String>,
    owner: Option<String>,
    keyed: bool,
}

impl Gone<'_> {
    fn kind(self) -> BinKind {
        match self {
            Self::Conversation(_) => BinKind::Conversation,
            Self::Bot(_) => BinKind::Bot,
            Self::Routine(_) => BinKind::Routine,
            Self::Automation(_) => BinKind::Automation,
            Self::Flow(_) => BinKind::Flow,
            Self::Note(_) => BinKind::Note,
            Self::Page(_) => BinKind::Page,
            Self::LivePage(_) => BinKind::LivePage,
            Self::Folder(_) => BinKind::Folder,
            Self::File(_) => BinKind::File,
        }
    }

    fn subject(&self) -> &str {
        match self {
            Self::Conversation(id) => id.as_str(),
            Self::Bot(id) => id.as_str(),
            Self::Routine(id) => id.as_str(),
            Self::Automation(id) => id.as_str(),
            Self::Flow(id) => id.as_str(),
            Self::Note(id) => id.as_str(),
            Self::Page(id) => id.as_str(),
            Self::LivePage(id) => id.as_str(),
            Self::Folder(id) => id.as_str(),
            Self::File(id) => id.as_str(),
        }
    }

    /// Its name, sort, owner and whether it has a link or key, while it is there.
    fn about(self, connection: &Connection) -> rusqlite::Result<Option<About>> {
        let sql = match self {
            Self::Conversation(_) => {
                "SELECT title, NULL, owner, EXISTS (SELECT 1 FROM page_links l
                    JOIN pages p ON p.id = l.page_id
                    WHERE p.conversation_id = ?1 AND NOT p.kept)
                FROM conversations c WHERE id = ?1 AND removed_at IS NULL AND unkept_of IS NULL
                    AND (EXISTS (SELECT 1 FROM messages WHERE conversation_id = c.id)
                        OR EXISTS (SELECT 1 FROM attachments WHERE conversation_id = c.id))"
            }
            Self::Bot(_) => {
                "SELECT name, NULL, owner, 0 FROM agents WHERE id = ?1 AND removed_at IS NULL"
            }
            Self::Routine(_) => {
                "SELECT name, NULL, person_id, secret IS NOT NULL FROM routines WHERE id = ?1"
            }
            Self::Automation(_) => {
                "SELECT name, NULL, person_id, secret IS NOT NULL FROM automations WHERE id = ?1"
            }
            Self::Flow(_) => {
                "SELECT name, NULL, NULL, EXISTS (SELECT 1 FROM flow_forms
                    WHERE flow_id = ?1 AND token IS NOT NULL)
                FROM flows WHERE id = ?1"
            }
            Self::Note(_) => {
                "SELECT substr(text, 1, 80), NULL, owner, 0 FROM memory_notes WHERE id = ?1"
            }
            Self::Page(_) => "SELECT title, NULL, owner, 0 FROM memory_pages WHERE id = ?1",
            Self::LivePage(_) => {
                "SELECT title, NULL, owner, EXISTS (SELECT 1 FROM page_links WHERE page_id = ?1)
                FROM pages WHERE id = ?1"
            }
            Self::Folder(_) => {
                "SELECT name, NULL, person_id,
                    EXISTS (SELECT 1 FROM shelf_links WHERE thing_id = ?1)
                FROM shelf_folders WHERE id = ?1"
            }
            Self::File(_) => {
                "SELECT a.name, a.extension, coalesce(a.recorded ->> 'by', c.owner),
                    EXISTS (SELECT 1 FROM shelf_links WHERE thing_id = ?1)
                FROM attachments a
                LEFT JOIN conversations c ON c.id = a.conversation_id WHERE a.id = ?1"
            }
        };
        connection
            .prepare_cached(sql)?
            .query_row([self.subject()], |row| {
                Ok(About {
                    name: row.get(0)?,
                    sort: row.get(1)?,
                    owner: row.get(2)?,
                    keyed: row.get(3)?,
                })
            })
            .optional()
    }
}

/// Runs `remove`, and keeps in the bin what it takes away, as removed by `by`. A removal that
/// takes nothing keeps nothing.
pub(crate) fn keeping<T>(
    connection: &Connection,
    gone: Gone<'_>,
    by: &PersonId,
    remove: impl FnOnce(&Connection) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let Some(about) = gone.about(connection)? else {
        return remove(connection);
    };
    let caught = caught::begin(connection)?;
    let value = remove(connection)?;
    let id = BinId::random();
    let entry = Entry {
        id: &id,
        kind: gone.kind(),
        subject: gone.subject(),
        person: by,
        about: &about,
    };
    caught.keep(connection, &entry)?;
    Ok(value)
}

/// An entry about to be written.
struct Entry<'a> {
    id: &'a BinId,
    kind: BinKind,
    subject: &'a str,
    person: &'a PersonId,
    about: &'a About,
}

impl Entry<'_> {
    fn insert(&self, connection: &Connection) -> rusqlite::Result<()> {
        let sql = "INSERT INTO bin (id, kind, subject, name, sort, person, owner, keyed, at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                CAST(unixepoch('subsec') * 1000 AS INTEGER))";
        connection.prepare_cached(sql)?.execute(params![
            self.id,
            self.kind,
            self.subject,
            self.about.name,
            self.about.sort,
            self.person,
            self.about.owner,
            self.about.keyed,
        ])?;
        Ok(())
    }
}

/// Keeps a thing just removed, which its history brings back.
pub(crate) fn thing(connection: &Connection, item: &Item, by: &PersonId) -> rusqlite::Result<()> {
    let about = About {
        name: item.title.clone(),
        sort: Some(item.kind.clone()),
        owner: item.owner.as_ref().map(ToString::to_string),
        keyed: false,
    };
    let id = BinId::random();
    Entry {
        id: &id,
        kind: BinKind::Thing,
        subject: item.id.as_str(),
        person: by,
        about: &about,
    }
    .insert(connection)
}

/// Takes out the entry of something that came back some other way.
pub(crate) fn drop_entry(
    connection: &Connection,
    kind: BinKind,
    subject: &str,
) -> rusqlite::Result<()> {
    let sql = "DELETE FROM bin WHERE kind = ?1 AND subject = ?2";
    connection
        .prepare_cached(sql)?
        .execute(params![kind, subject])?;
    Ok(())
}

/// What a person removed, or was theirs, goes with them.
pub(crate) fn forget_person(connection: &Connection, person: &PersonId) -> rusqlite::Result<()> {
    let sql = "DELETE FROM bin WHERE person = ?1 OR owner = ?1";
    connection.execute(sql, [person])?;
    Ok(())
}

impl Store {
    /// What is in the bin that `person` removed or was theirs, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bin(&self, person: PersonId) -> Result<Vec<BinEntry>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT b.id, b.kind, b.name, b.sort, b.at,
                    CASE WHEN b.person <> ?1 THEN p.name END, b.subject
                FROM bin b LEFT JOIN people p ON p.id = b.person
                WHERE (b.person = ?1 OR b.owner = ?1) AND b.at > 0
                ORDER BY b.at DESC, b.id LIMIT ?2";
            let mut query = connection.prepare_cached(sql)?;
            let entries = query.query_map(params![person, LISTED], |row| {
                let mut name: String = row.get(2)?;
                mask.hide(&mut name);
                Ok(BinEntry {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    name,
                    sort: row.get(3)?,
                    at: row.get(4)?,
                    by: row.get(5)?,
                    subject: row.get(6)?,
                })
            })?;
            Ok(entries.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Which files of a conversation are in use and which are in the bin.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn filed(&self, conversation: ConversationId) -> Result<Filed, StoreError> {
        self.read(move |connection| {
            let ids = |sql| {
                connection
                    .prepare_cached(sql)?
                    .query_map([&conversation], |row| row.get(0))?
                    .collect::<rusqlite::Result<HashSet<String>>>()
            };
            Ok(Filed {
                live: ids("SELECT id FROM attachments WHERE conversation_id = ?1")?,
                binned: ids("SELECT file_id FROM bin_files WHERE conversation_id = ?1")?,
            })
        })
        .await
    }

    /// The conversations that have files in the bin.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversations_with_binned_files(&self) -> Result<Vec<ConversationId>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT DISTINCT conversation_id FROM bin_files";
            Ok(column(connection, sql)?)
        })
        .await
    }

    /// Brings back an entry of the bin, named by its id or by what it was. `fix` adjusts a thing
    /// before it is put back.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such entry, or it cannot come back whole.
    pub async fn restore_from_bin(
        &self,
        person: PersonId,
        id: BinId,
        fix: impl Fn(&mut Item) + Send + 'static,
    ) -> Result<BroughtBack, StoreError> {
        let change = move |connection: &Connection| {
            let found = find(connection, &person, id.as_str())?;
            let found = found.ok_or(StoreError::NotFound("entry"))?;
            match found.kind {
                BinKind::Thing => {
                    let item = id_of(&found.subject)?;
                    items::bring_back(connection, &person, &item, &fix)?;
                    Ok(BroughtBack {
                        kind: found.kind,
                        subject: found.subject,
                        missing: Vec::new(),
                        conversation_id: None,
                        routines: Vec::new(),
                    })
                }
                _ => back::restore(connection, &person, found),
            }
        };
        self.writer.write(change).await
    }

    /// Marks an entry of the person, or all of them, to be deleted for good by
    /// [`Store::purge_bin`]. From then on it is out of the list and cannot come back.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such entry.
    pub async fn discard_bin(&self, person: PersonId, id: Option<BinId>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE bin SET at = 0
                WHERE (person = ?1 OR owner = ?1) AND (?2 IS NULL OR id = ?2)";
            let marked = connection.execute(sql, params![person, id])?;
            if marked == 0 && id.is_some() {
                return Err(StoreError::NotFound("entry"));
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Deletes for good a piece of the oldest entry removed before `before`. Says whether there
    /// may be more.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn purge_bin(&self, before: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT id, kind, subject FROM bin WHERE at < ?1 ORDER BY at LIMIT 1";
            let oldest = connection
                .prepare_cached(sql)?
                .query_row([before], |row| {
                    Ok((
                        row.get::<_, BinId>(0)?,
                        row.get::<_, BinKind>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .optional()?;
            let Some((id, kind, subject)) = oldest else {
                return Ok(false);
            };
            let sql = "DELETE FROM bin_rows WHERE entry = ?1 AND seq IN
                (SELECT seq FROM bin_rows WHERE entry = ?1 LIMIT ?2)";
            let deleted = connection
                .prepare_cached(sql)?
                .execute(params![id, PIECE])?;
            if u32::try_from(deleted).is_ok_and(|deleted| deleted == PIECE) {
                return Ok(true);
            }
            match kind {
                // Its history goes, and with it the file kept for it.
                BinKind::Thing => items::forget(connection, &id_of(&subject)?)?,
                // The files removed from it cannot come back without it.
                BinKind::Conversation => {
                    let sql = "UPDATE bin SET at = 0 WHERE kind = 'file' AND id IN
                        (SELECT entry FROM bin_files WHERE conversation_id = ?1)";
                    connection.execute(sql, [&subject])?;
                }
                _ => {}
            }
            connection
                .prepare_cached("DELETE FROM bin WHERE id = ?1")?
                .execute([&id])?;
            Ok(true)
        };
        self.writer.write(change).await
    }
}

fn id_of<T: std::str::FromStr>(text: &str) -> Result<T, StoreError> {
    text.parse().map_err(|_| StoreError::NotFound("entry"))
}

/// The files of a conversation as the database has them now, for the folders to follow.
#[derive(Debug, Default)]
pub struct Filed {
    pub live: HashSet<String>,
    pub binned: HashSet<String>,
}

/// An entry as the database has it.
struct Found {
    id: BinId,
    kind: BinKind,
    subject: String,
    keyed: bool,
}

fn find(connection: &Connection, person: &PersonId, id: &str) -> rusqlite::Result<Option<Found>> {
    let sql = "SELECT id, kind, subject, keyed FROM bin
        WHERE (id = ?2 OR subject = ?2) AND (person = ?1 OR owner = ?1) AND at > 0
        ORDER BY at DESC LIMIT 1";
    connection
        .prepare_cached(sql)?
        .query_row(params![person, id], |row| {
            Ok(Found {
                id: row.get(0)?,
                kind: row.get(1)?,
                subject: row.get(2)?,
                keyed: row.get(3)?,
            })
        })
        .optional()
}
