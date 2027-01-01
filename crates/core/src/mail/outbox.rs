//! The moment between pressing Send and the message leaving, in which it may still be stopped.
//! It is the server that waits: closing the page still sends, and a server that stops in those
//! seconds sends it once when it is back, never twice. Also the files put with a draft.

use std::{sync::Arc, time::Duration};

use anarchy_store::{MailDraft, MailDraftId, MailHeld, PersonId, Sight, StoreError};
use tokio::{task::JoinHandle, time::sleep};

use super::drafts::MOST_DAYS;
use crate::{Core, CoreError, Event, Inner, Upload, attachments::shown, log, now};

const MOST_FILES: usize = 20;

/// What came of a message that was about to leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gone {
    Sent,
    /// The person stopped it, and it is a draft again.
    Stopped,
    /// The server is stopping: it leaves when it is back.
    Waits,
}

impl Inner {
    /// Puts a draft aside to leave in a moment, and tells what comes of it.
    pub(super) async fn hold_draft(
        self: &Arc<Self>,
        draft: &MailDraft,
        chase_days: Option<u32>,
    ) -> Result<JoinHandle<Result<Gone, CoreError>>, CoreError> {
        if chase_days.is_some_and(|days| !(1..=MOST_DAYS).contains(&days)) {
            return Err(CoreError::Invalid("say in how many days, up to a year"));
        }
        self.ready_to_send(draft).await?;
        let wait = i64::try_from(self.mail.hold.as_millis()).unwrap_or(i64::MAX);
        let at = now().saturating_add(wait);
        let (person, id) = (draft.person_id.clone(), draft.id.clone());
        self.store
            .hold_mail_draft(person.clone(), id.clone(), draft.changed_at, at, chase_days)
            .await?;
        self.tell(Event::Mail);
        Ok(self.let_go_at(person, id, at, chase_days))
    }

    /// Sends a draft the person said yes to, and waits for it. False when they stopped it.
    pub(crate) async fn send_now(self: &Arc<Self>, draft: &MailDraft) -> Result<bool, CoreError> {
        let going = self.hold_draft(draft, None).await?;
        Ok(going.await.map_err(|_| StoreError::Stopped)?? != Gone::Stopped)
    }

    /// Waits for the time of a held draft and sends it, unless it was stopped meanwhile.
    fn let_go_at(
        self: &Arc<Self>,
        person: PersonId,
        id: MailDraftId,
        at: i64,
        chase_days: Option<u32>,
    ) -> JoinHandle<Result<Gone, CoreError>> {
        let inner = Arc::clone(self);
        self.tasks.spawn(async move {
            let gone = inner.send_when_due(person, id, at, chase_days).await;
            // With nobody waiting for it, this is where a failure is told of.
            gone.inspect_err(|error| log("could not send an e-mail", error))
        })
    }

    async fn send_when_due(
        self: &Arc<Self>,
        person: PersonId,
        id: MailDraftId,
        at: i64,
        chase_days: Option<u32>,
    ) -> Result<Gone, CoreError> {
        let wait = Duration::from_millis(u64::try_from(at - now()).unwrap_or(0));
        tokio::select! {
            () = self.stop.cancelled() => return Ok(Gone::Waits),
            () = sleep(wait) => {}
        }
        let claimed = self.store.claim_mail_draft(person, id, at).await?;
        let Some(draft) = claimed else {
            return Ok(Gone::Stopped);
        };
        match self.deliver(&draft, chase_days).await {
            Ok((account, sent)) => {
                self.store.drop_sent_mail(draft.id).await?;
                self.tell(Event::Mail);
                self.keep_copy(&account, &sent).await;
                Ok(Gone::Sent)
            }
            Err((why, error)) => {
                self.store.fail_mail_draft(draft.id, why).await?;
                self.tell(Event::Mail);
                Err(error)
            }
        }
    }

    /// Takes up what waited to leave when the server stopped. One that was already being handed
    /// over may have gone: the person is told, and it is never sent again by itself.
    pub(crate) async fn resume_held_mail(self: &Arc<Self>) -> Result<(), CoreError> {
        for held in self.store.held_mail().await? {
            let Some(at) = held.send_at else {
                continue;
            };
            if held.leaving {
                self.store.fail_mail_draft(held.id, "unsure").await?;
                self.tell(Event::Mail);
            } else {
                drop(self.let_go_at(held.person_id, held.id, at, held.chase_days));
            }
        }
        Ok(())
    }
}

impl Core {
    /// Stops a message that was sent a moment ago, which is a draft again.
    ///
    /// # Errors
    ///
    /// Fails when it already left, or the person has no such draft.
    pub async fn unsend_mail(&self, person: PersonId, id: MailDraftId) -> Result<(), CoreError> {
        self.inner.store.unhold_mail_draft(person, id).await?;
        self.inner.tell(Event::Mail);
        Ok(())
    }

    /// What waits to leave, or did not leave, of everybody: each is told only to whose it is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn held_mail(&self) -> Result<Vec<MailHeld>, CoreError> {
        let mut held = self.inner.store.held_mail().await?;
        let mask = self.inner.store.mask();
        for to in held.iter_mut().flat_map(|one| one.to.iter_mut()) {
            mask.hide(to);
        }
        Ok(held)
    }

    /// Puts a file that arrived whole with a draft.
    ///
    /// # Errors
    ///
    /// Fails when there is no such draft, or its files would weigh more than one file may.
    pub async fn attach_to_mail(
        &self,
        person: PersonId,
        draft: MailDraftId,
        mut upload: Upload,
    ) -> Result<MailDraft, CoreError> {
        let (name, content) = upload.named_bytes().await?;
        self.put_mail_file(person, draft, name, content).await
    }

    /// Puts a file of Arquivos, as it is now, with a draft.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such file or draft.
    pub async fn attach_file_to_mail(
        &self,
        person: PersonId,
        sight: Sight,
        draft: MailDraftId,
        file: anarchy_store::FileId,
    ) -> Result<MailDraft, CoreError> {
        let (name, content) = self.shelf_bytes(&person, sight, file).await?;
        self.put_mail_file(person, draft, name, content).await
    }

    async fn put_mail_file(
        &self,
        person: PersonId,
        id: MailDraftId,
        name: String,
        content: Vec<u8>,
    ) -> Result<MailDraft, CoreError> {
        let store = &self.inner.store;
        let draft = store.mail_draft(person.clone(), id.clone()).await?;
        let weighs: u64 = draft
            .files
            .iter()
            .map(|file| u64::try_from(file.bytes).unwrap_or(0))
            .sum();
        if draft.files.len() >= MOST_FILES
            || weighs + content.len() as u64 > self.largest_file().await?
        {
            return Err(CoreError::TooBig);
        }
        store
            .add_mail_file(person.clone(), id.clone(), shown(&name), content)
            .await?;
        self.inner.tell(Event::Mail);
        Ok(store.mail_draft(person, id).await?)
    }

    /// # Errors
    ///
    /// Fails when the person has no such draft or file.
    pub async fn remove_mail_file(
        &self,
        person: PersonId,
        draft: MailDraftId,
        seq: u32,
    ) -> Result<MailDraft, CoreError> {
        let store = &self.inner.store;
        store
            .remove_mail_file(person.clone(), draft.clone(), seq)
            .await?;
        self.inner.tell(Event::Mail);
        let kept = store.mail_draft(person, draft).await;
        kept.map_err(StoreError::into)
    }
}
