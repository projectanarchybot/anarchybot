//! What can be awaited, in one table, and how each is looked at: by code, with no model. A new
//! source adds a line here and says in [`Inner::look_at`] how it is seen.

use std::{path::Component, path::Path, time::Duration, time::UNIX_EPOCH};

use anarchy_store::{ConversationId, ItemId, PersonId, ProjectId};
use anarchy_tools::{Address, Reach, unseen::in_page};
use sha2::{Digest, Sha256};

use crate::{CoreError, Inner, vault::hex};

const MINUTE: i64 = 60 * 1000;
/// How often a file, and an address of the web, are looked at.
const FILE_EVERY: i64 = MINUTE;
const PAGE_EVERY: i64 = 15 * MINUTE;
const LARGEST_PAGE: usize = 512 * 1024;
const PAGE_PATIENCE: Duration = Duration::from_secs(10);
/// Characters of a page told to who waited for it.
const PAGE_TOLD: usize = 4_000;
/// What is seen of a file that is not there, so that appearing is a change.
const ABSENT: &str = "-";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Of {
    /// An item of the person, by its id.
    Item,
    /// A conversation, by its title when asked.
    Conversation,
    /// A file, by its path inside the folder of the agent.
    File,
    /// An address of the web.
    Page,
}

#[derive(Debug)]
pub(crate) struct Condition {
    pub(crate) name: &'static str,
    pub(crate) of: Of,
    /// Holds when what is seen differs from what was seen before.
    pub(crate) change: bool,
}

const fn condition(name: &'static str, of: Of, change: bool) -> Condition {
    Condition { name, of, change }
}

/// Their names are kept in the database, and the first two also in its triggers.
pub(crate) const CONDITIONS: [Condition; 6] = [
    condition("item_done", Of::Item, false),
    condition("conversation_ended", Of::Conversation, false),
    condition("file_exists", Of::File, false),
    condition("file_changed", Of::File, true),
    condition("page_answers", Of::Page, false),
    condition("page_changed", Of::Page, true),
];

impl Condition {
    pub(crate) fn named(name: &str) -> Result<&'static Self, CoreError> {
        CONDITIONS
            .iter()
            .find(|one| one.name == name)
            .ok_or(CoreError::Invalid("this cannot be awaited"))
    }
}

/// How long between two looks. `None` for what is ours, which wakes by its own change.
pub(crate) fn period(name: &str) -> Option<i64> {
    match Condition::named(name).ok()?.of {
        Of::Item | Of::Conversation => None,
        Of::File => Some(FILE_EVERY),
        Of::Page => Some(PAGE_EVERY),
    }
}

/// What a look found.
#[derive(Debug)]
pub(crate) struct Look {
    pub(crate) holds: bool,
    /// What to compare the next one with.
    pub(crate) seen: Option<String>,
    /// What there is, which came from outside.
    pub(crate) found: String,
}

/// From where something is looked at: for whom, and where the agent works.
#[derive(Debug)]
pub(crate) struct Onlooker {
    pub(crate) person: PersonId,
    pub(crate) folder: String,
}

/// What is kept of what was asked about, checked. `project` is where titles are looked for.
pub(crate) async fn target(
    inner: &Inner,
    condition: &Condition,
    of: &str,
    person: &PersonId,
    project: &ProjectId,
) -> Result<String, CoreError> {
    check_written(inner, condition, of)?;
    let of = of.trim();
    Ok(match condition.of {
        Of::Item => {
            let id: ItemId = of.parse().map_err(|_| NO_ITEM)?;
            let item = inner.store.item(Some(person.clone()), id).await?;
            item.id.to_string()
        }
        Of::Conversation => {
            let found = inner.store.conversation_titled(
                project.clone(),
                of.to_owned(),
                Some(person.clone()),
            );
            found.await?.to_string()
        }
        Of::File | Of::Page => of.to_owned(),
    })
}

const NO_ITEM: CoreError = CoreError::Invalid("give the id of a thing");

/// What can be told of what was asked about without looking for it.
pub(crate) fn check_written(
    inner: &Inner,
    condition: &Condition,
    of: &str,
) -> Result<(), CoreError> {
    let of = of.trim();
    let usable = !of.is_empty()
        && of.len() <= 2_000
        && match condition.of {
            Of::Item => of.parse::<ItemId>().is_ok(),
            Of::Conversation => true,
            Of::File => Path::new(of)
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir)),
            Of::Page => Address::parse(of).is_ok_and(|address| inner.may_watch(&address, of)),
        };
    if usable {
        return Ok(());
    }
    Err(CoreError::Invalid(match condition.of {
        Of::Item => "give the id of a thing",
        Of::Conversation => "give the title of a conversation",
        Of::File => "give a path inside your folder",
        Of::Page => "give a public address of the web",
    }))
}

impl Inner {
    /// Only what is out on the web: never this machine nor its network, whatever the name.
    pub(crate) fn may_watch(&self, address: &Address, written: &str) -> bool {
        self.is_tested(written) || address.reach() == Reach::World && !address.is_metadata()
    }

    /// Whether what is written is under the origin that stands for the web in the tests.
    pub(crate) fn is_tested(&self, written: &str) -> bool {
        let tested = self.watched_origin.as_deref();
        tested.is_some_and(|origin| written.starts_with(origin))
    }

    /// Looks at what `target` gave. With nothing `seen` before, a change holds when
    /// `unseen_counts`, and is otherwise only taken as what to compare with.
    pub(crate) async fn look_at(
        &self,
        condition: &Condition,
        target: &str,
        onlooker: &Onlooker,
        seen: Option<&str>,
        unseen_counts: bool,
    ) -> Result<Look, CoreError> {
        let (present, now, found) = match condition.of {
            Of::Item => {
                let id: ItemId = target.parse().map_err(|_| NO_ITEM)?;
                let item = self
                    .store
                    .item(Some(onlooker.person.clone()), id)
                    .await
                    .ok();
                let done = item.as_ref().is_some_and(|item| item.done_at.is_some());
                let title = item.map_or_else(String::new, |item| item.title);
                (done, None, title)
            }
            Of::Conversation => {
                let id: ConversationId = target
                    .parse()
                    .map_err(|_| CoreError::Invalid("there is no such conversation"))?;
                (!self.store.is_working(id).await?, None, String::new())
            }
            Of::File => {
                let file = fingerprint(&onlooker.folder, target).await;
                let present = file.is_some();
                let now = file.unwrap_or_else(|| ABSENT.to_owned());
                (present, Some(now), String::new())
            }
            Of::Page => self.look_at_page(target).await,
        };
        let holds = match (condition.change, &now, seen) {
            (false, ..) => present,
            (true, Some(now), Some(seen)) => now != seen,
            (true, Some(_), None) => unseen_counts,
            (true, None, _) => false,
        };
        Ok(Look {
            holds,
            seen: now.or_else(|| seen.map(str::to_owned)),
            found,
        })
    }

    /// The status and the beginning of what an address answers, when it may be watched.
    pub(crate) async fn fetch_page(&self, target: &str) -> Option<(u16, Vec<u8>)> {
        let address = Address::parse(target).ok()?;
        if !self.may_watch(&address, target) {
            return None;
        }
        let guarded = &self.connectors.guarded;
        guarded.look(&address, LARGEST_PAGE, PAGE_PATIENCE).await
    }

    /// Whether it answered well, a mark of what it answered, and its text.
    async fn look_at_page(&self, target: &str) -> (bool, Option<String>, String) {
        let Some((status, body)) = self.fetch_page(target).await else {
            return (false, None, String::new());
        };
        let mut mark = Sha256::new_with_prefix(status.to_be_bytes());
        mark.update(&body);
        let text = String::from_utf8_lossy(&body);
        let mut looked = in_page(&text);
        looked.text = looked
            .text
            .chars()
            .take(PAGE_TOLD)
            .collect::<String>()
            .into();
        let told = looked.noted().into_owned();
        (
            (200..300).contains(&status),
            Some(hex(&mark.finalize())),
            told,
        )
    }
}

/// The size and time of a file inside a folder. `None` when there is none, or it leads out.
async fn fingerprint(folder: &str, path: &str) -> Option<String> {
    let folder = tokio::fs::canonicalize(folder).await.ok()?;
    let file = tokio::fs::canonicalize(folder.join(path)).await.ok()?;
    if !file.starts_with(&folder) {
        return None;
    }
    let about = tokio::fs::metadata(&file).await.ok()?;
    let changed = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(format!("{}:{}", about.len(), changed.as_nanos()))
}
