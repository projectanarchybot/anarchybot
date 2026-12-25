//! The folders of the server of the mail, counted, and the star of a message: what the server
//! keeps, never a second truth of our own.

use std::sync::Arc;

use anarchy_store::{MailAccount, PersonId, StoreError};
use anarchy_tools::{Criterion, Folder};
use serde::Serialize;

use super::{
    reading::{INBOX, Reference},
    refused,
};
use crate::{Core, CoreError, Event, Inner, log};

/// Folders of their own told, of all the accounts.
const MOST_FOLDERS: usize = 30;
/// Marks of a server for what is not a folder a person made.
const OF_THE_SERVER: [&str; 8] = [
    "\\Sent",
    "\\Drafts",
    "\\Trash",
    "\\Junk",
    "\\Archive",
    "\\All",
    "\\Flagged",
    "\\Noselect",
];
/// The names the servers that mark nothing give to their own.
const USUAL_NAMES: [&str; 4] = [INBOX, "Sent", "Drafts", "Trash"];

/// A folder the person made, and how many messages it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MailFolder {
    pub name: String,
    pub count: u32,
}

/// What the folders hold, of one account or all.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MailFolders {
    /// Unread in the inbox.
    pub unread: u32,
    pub starred: u32,
    pub folders: Vec<MailFolder>,
}

fn is_their_own(folder: &Folder) -> bool {
    let shown = folder.shown();
    !OF_THE_SERVER.iter().any(|mark| folder.is_for(mark))
        && !USUAL_NAMES
            .iter()
            .any(|name| shown.eq_ignore_ascii_case(name))
}

impl Inner {
    async fn count_folders(
        self: &Arc<Self>,
        account: &MailAccount,
        all: &mut MailFolders,
    ) -> Result<(), CoreError> {
        let mut session = self.session(account).await?;
        let folders = session.folders().await.map_err(refused)?;
        all.unread += session.status(INBOX).await.map_err(refused)?.unseen;
        match folders.iter().find(|one| one.is_for("\\Flagged")) {
            Some(flagged) => {
                all.starred += session
                    .status(&flagged.name)
                    .await
                    .map_err(refused)?
                    .messages;
            }
            None => {
                session.select(INBOX, false).await.map_err(refused)?;
                let found = session.search(&[Criterion::Flagged]).await;
                all.starred += u32::try_from(found.map_err(refused)?.len()).unwrap_or(u32::MAX);
            }
        }
        for folder in folders.iter().filter(|one| is_their_own(one)) {
            let count = session
                .status(&folder.name)
                .await
                .map_err(refused)?
                .messages;
            let name = folder.shown();
            let room = all.folders.len() < MOST_FOLDERS;
            match all.folders.iter_mut().find(|one| one.name == name) {
                Some(one) => one.count += count,
                None if room => {
                    all.folders.push(MailFolder { name, count });
                }
                None => {}
            }
        }
        session.done(self);
        Ok(())
    }
}

impl Core {
    /// The folders of one account or all. An account that does not answer is left out: the list of
    /// messages already names it.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such account.
    pub async fn mail_folders(
        &self,
        person: PersonId,
        account: Option<String>,
    ) -> Result<MailFolders, CoreError> {
        let accounts = self
            .inner
            .mail_accounts_of(person, account.as_deref())
            .await?;
        let mut all = MailFolders::default();
        for account in accounts {
            if let Err(error) = self.inner.count_folders(&account, &mut all).await {
                log("could not count the folders", &error);
            }
        }
        all.folders.sort_by(|one, other| one.name.cmp(&other.name));
        Ok(all)
    }

    /// Gives a message a star, or takes it, on the server of its account.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such message, or the server does not take it.
    pub async fn star_mail(&self, person: PersonId, id: &str, on: bool) -> Result<(), CoreError> {
        let reference = Reference::parse(id)?;
        let (_, mut session, _) = self.inner.open_at(person, &reference, true).await?;
        let found = session.headers(&[reference.uid]).await.map_err(refused)?;
        if found.is_empty() {
            return Err(StoreError::NotFound("message").into());
        }
        session.star(reference.uid, on).await.map_err(refused)?;
        session.done(&self.inner);
        self.inner.tell(Event::Mail);
        Ok(())
    }
}
