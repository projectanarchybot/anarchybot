//! The bin: what a person removed comes back from it, goes for good when they say, and goes by
//! itself after thirty days. The files follow what the database says of them.

use std::{collections::HashSet, fs, io, path::Path, sync::Arc, time::Duration};

use anarchy_platform::files::create_private_folder;
use anarchy_store::{
    BIN_FILES, BinEntry, BinId, BinKind, BroughtBack, ConversationId, Filed, PersonId, RoutineId,
    folder_entries, make_folder,
};
use tokio::time::sleep;

use crate::{
    Core, CoreError, Event, Inner, log, now, phone_notices::KEPT_MS as NOTICES_KEPT_MS,
    site_desk::VISIT_KEPT_MS,
};

/// How long what is removed stays.
const KEPT_FOR_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// How often what stayed that long is looked for.
const LOOKED_EVERY: Duration = Duration::from_secs(60 * 60);

impl Core {
    /// What `person` removed or was theirs, and can still be brought back.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bin(&self, person: PersonId) -> Result<Vec<BinEntry>, CoreError> {
        Ok(self.inner.store.bin(person).await?)
    }

    /// Brings back an entry of the bin, named by its id or by what it was.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such entry, or it cannot come back.
    pub async fn restore_from_bin(
        &self,
        person: PersonId,
        id: BinId,
    ) -> Result<BroughtBack, CoreError> {
        let inner = &self.inner;
        let writing = inner.writing_of(person.clone()).await?;
        let back = inner
            .store
            .restore_from_bin(person, id, move |item| writing.restored(item))
            .await?;
        inner.came_back(&back).await?;
        Ok(back)
    }

    /// Deletes for good an entry of the person, or all of them.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such entry, or the database cannot be written.
    pub async fn erase_bin(&self, person: PersonId, id: Option<BinId>) -> Result<(), CoreError> {
        self.inner.store.discard_bin(person, id).await?;
        // What was marked is older than any time.
        self.inner.purge_bin(1).await
    }
}

impl Inner {
    async fn came_back(self: &Arc<Self>, back: &BroughtBack) -> Result<(), CoreError> {
        if let Some(conversation) = &back.conversation_id {
            self.settle_bin_files(vec![conversation.clone()]).await?;
            self.tell_attachments(conversation.clone()).await?;
        }
        for id in &back.routines {
            self.schedule_again(id).await?;
        }
        match back.kind {
            BinKind::Thing => {
                self.drop_gone_documents().await;
                self.items_changed();
            }
            BinKind::Note | BinKind::Page => {
                self.engines.forget_warm();
                self.tell(Event::Memory);
            }
            BinKind::Routine => self.tell(Event::Routines),
            BinKind::Automation => self.automations_changed(),
            BinKind::Flow => {
                self.tell(Event::Flows);
                self.tell(Event::Routines);
            }
            BinKind::LivePage => self.tell(Event::Pages),
            BinKind::Folder | BinKind::File => self.tell(Event::Files),
            BinKind::Conversation | BinKind::Bot => {
                self.tell(Event::Workspace);
                self.tell(Event::Memory);
                self.tell(Event::Files);
                self.tell(Event::Routines);
            }
        }
        self.rescheduled.notify_one();
        Ok(())
    }

    /// Gives a routine that is on again its next time, from now.
    pub(crate) async fn schedule_again(&self, id: &RoutineId) -> Result<(), CoreError> {
        let routine = self.store.routine(id.clone()).await?;
        let next = self.next_of(&routine.plan, now());
        self.store.set_next_run(id.clone(), next).await?;
        Ok(())
    }

    /// Deletes for good what was removed before `before`, a piece at a time for the others not
    /// to wait, with its files.
    pub(crate) async fn purge_bin(&self, before: i64) -> Result<(), CoreError> {
        let mut any = false;
        while self.store.purge_bin(before).await? {
            any = true;
        }
        if any {
            self.drop_gone_documents().await;
            self.settle_every_bin_file().await?;
        }
        Ok(())
    }

    /// Settles every folder that the bin has files in, or should have.
    pub(crate) async fn settle_every_bin_file(&self) -> Result<(), CoreError> {
        let mut conversations: HashSet<ConversationId> = self
            .store
            .conversations_with_binned_files()
            .await?
            .into_iter()
            .collect();
        let bin = self.files.folder().join(BIN_FILES);
        conversations.extend(folders_named(&bin)?);
        self.settle_bin_files(conversations.into_iter().collect())
            .await
    }

    /// Puts each file of these conversations where the database says it is: in the folder of the
    /// conversation, in the bin, or nowhere. Done again after a stop in the middle, it ends the
    /// same.
    pub(crate) async fn settle_bin_files(
        &self,
        conversations: Vec<ConversationId>,
    ) -> Result<(), CoreError> {
        for conversation in conversations {
            let filed = self.store.filed(conversation.clone()).await?;
            let used = self.files.of(&conversation);
            let binned = self
                .files
                .folder()
                .join(BIN_FILES)
                .join(conversation.as_str());
            let root = self.files.folder().to_owned();
            tokio::task::spawn_blocking(move || settle(&root, &used, &binned, &filed))
                .await
                .map_err(io::Error::other)??;
        }
        Ok(())
    }
}

/// The conversations that have a folder in the bin.
fn folders_named(bin: &Path) -> io::Result<Vec<ConversationId>> {
    let names = folder_entries(bin)?
        .into_iter()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok());
    Ok(names.collect())
}

/// What a file is of: its name up to the first dot, which what was made from it shares.
fn of_file(entry: &fs::DirEntry) -> Option<String> {
    let name = entry.file_name();
    let name = name.to_str()?;
    Some(name.split('.').next().unwrap_or(name).to_owned())
}

fn settle(root: &Path, used: &Path, binned: &Path, filed: &Filed) -> io::Result<()> {
    for entry in folder_entries(used)? {
        if of_file(&entry).is_some_and(|id| filed.binned.contains(&id)) {
            make_folder(root)?;
            // What is in the bin is not for the agents to read.
            create_private_folder(&root.join(BIN_FILES))?;
            create_private_folder(binned)?;
            fs::rename(entry.path(), binned.join(entry.file_name()))?;
        }
    }
    for entry in folder_entries(binned)? {
        match of_file(&entry) {
            Some(id) if filed.live.contains(&id) => {
                make_folder(used)?;
                fs::rename(entry.path(), used.join(entry.file_name()))?;
            }
            Some(id) if filed.binned.contains(&id) => {}
            _ if entry.file_type()?.is_dir() => fs::remove_dir_all(entry.path())?,
            _ => fs::remove_file(entry.path())?,
        }
    }
    // Gone only when nothing is left in it.
    let _ = fs::remove_dir(binned);
    Ok(())
}

/// The clock of the bin, which also finishes what a stop left of the files.
pub(crate) async fn keep_bin(inner: Arc<Inner>) {
    if let Err(error) = inner.settle_every_bin_file().await {
        log("could not settle the files of the bin", &error);
    }
    loop {
        if let Err(error) = inner.purge_bin(now() - KEPT_FOR_MS).await {
            log("could not clear the bin", &error);
        }
        // What visitors of a site wrote is kept a month.
        let before = now() - VISIT_KEPT_MS;
        if let Err(error) = inner.store.forget_visits(before).await {
            log("could not forget old visits", &error);
        }
        if let Err(error) = inner
            .store
            .forget_phone_notices(now() - NOTICES_KEPT_MS)
            .await
        {
            log("could not forget old notices", &error);
        }
        inner.forget_old().await;
        sleep(LOOKED_EVERY).await;
    }
}
