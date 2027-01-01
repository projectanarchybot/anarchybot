//! Documents that have to be approved. A yes is of a person and of one version: what is written
//! after it waits beside the file, which keeps the approved one, so that every way of reading the
//! file shows that one. A bot asks and never approves.

use anarchy_store::{
    ChangedBy, FileApproval, FileId, May, PersonId, ShelfChange, Sight, StoreError,
};
use serde::Serialize;
use tokio::sync::MutexGuard;

use super::{Cache, Opened, board, read_text, sheets};
use crate::{Core, CoreError, Event, Inner, now};

/// The longest thing asked to be changed.
const LONGEST_NOTE: usize = 500;

/// What a person is told of a document that has to be approved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalView {
    pub waits: bool,
    /// The number of the version that waits, or else of the approved one.
    pub version: u32,
    /// Whether whoever asks is who approves it.
    pub mine: bool,
    /// The text that waits, for who may change or approve it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<String>,
    /// Who wrote the version that waits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<ChangedBy>,
    /// What was asked to be changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Who may say yes: who was asked, or whoever may change it once that person left.
fn approves(approval: &FileApproval, person: &PersonId, may: May) -> bool {
    match &approval.approver {
        Some(approver) => approver == person && may != May::Nothing,
        None => may == May::Change,
    }
}

/// The history as a person may see it: what waits is of who may change or approve it.
fn hidden_from(history: &mut Vec<ShelfChange>, approval: &FileApproval, sees: bool) {
    if !sees && approval.draft.is_some() {
        history.retain(|change| change.at <= approval.approved_at);
    }
}

impl Inner {
    /// What `person` is told of the approval of a file, taking out of `history` what they may not
    /// see of it.
    pub(super) async fn approval_view(
        &self,
        opened: &Opened,
        person: &PersonId,
        history: &mut Vec<ShelfChange>,
    ) -> Result<Option<ApprovalView>, CoreError> {
        let id = opened.kept.id.clone();
        let Some(approval) = self.store.file_approval(id).await? else {
            return Ok(None);
        };
        let waits = approval.waits();
        let mine = approves(&approval, person, opened.may);
        let sees = waits && mine || opened.may == May::Change;
        let by = history.first().map(|change| ChangedBy {
            person: change.person.clone(),
            agent: change.agent.clone(),
        });
        hidden_from(history, &approval, sees);
        Ok(Some(ApprovalView {
            waits,
            version: approval.approved + u32::from(waits),
            mine,
            by: by.filter(|_| waits && sees),
            note: approval.note.clone().filter(|_| sees),
            pending: approval.draft.filter(|_| sees),
        }))
    }

    /// Puts what waited in the place of the file. The change was listed when it was written.
    async fn publish(&self, opened: &Opened, text: &str) -> Result<(), CoreError> {
        self.replace(opened, text.as_bytes()).await?;
        let bytes = i64::try_from(text.len()).map_err(|_| CoreError::TooBig)?;
        let words = text.chars().take(super::INDEXED).collect();
        let id = opened.kept.id.clone();
        self.store.resize_file(id, bytes, Some(words)).await?;
        Ok(())
    }
}

impl Core {
    /// Makes what is written in a text from now on wait for the yes of the person who asks.
    ///
    /// # Errors
    ///
    /// Fails when there is no such text for that person, or they may only read it.
    pub async fn ask_approval(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
    ) -> Result<(), CoreError> {
        let opened = self.file_of(&person, sight, id.clone(), None).await?;
        opened.writable()?;
        // A sheet and a board are written piece by piece, which would go past the yes.
        let name = &opened.kept.name;
        if sheets::kind_of(name).is_some() || board::is_named(name) {
            return Err(CoreError::Invalid("only a text or slides can be approved"));
        }
        read_text(&opened).await?;
        let store = &self.inner.store;
        store.ask_approval(id, person, now()).await?;
        self.inner.told_file(opened.kept.conversation_id).await
    }

    /// Says yes to the version whose latest change is `seq`, which whoever says it has read.
    ///
    /// # Errors
    ///
    /// Fails when it is not theirs to approve, or it changed since they read it.
    pub async fn approve_file(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
        seq: i64,
    ) -> Result<(), CoreError> {
        let (_order, opened, approval) = self.to_approve(&person, sight, id.clone()).await?;
        let Some(draft) = &approval.draft else {
            return Ok(());
        };
        let store = &self.inner.store;
        let history = store.shelf_changes(id.clone()).await?;
        if history.first().map_or(0, |change| change.seq) != seq {
            return Err(StoreError::Changed.into());
        }
        self.inner.publish(&opened, draft).await?;
        store.approve_file(id, person, now()).await?;
        self.inner.told_file(opened.kept.conversation_id).await
    }

    /// Asks for something to be changed before saying yes.
    ///
    /// # Errors
    ///
    /// Fails when it is not theirs to approve, or nothing was said.
    pub async fn ask_adjustment(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
        note: &str,
    ) -> Result<(), CoreError> {
        let note: String = note.trim().chars().take(LONGEST_NOTE).collect();
        if note.is_empty() {
            return Err(CoreError::Invalid("say what to change"));
        }
        let _held = self.to_approve(&person, sight, id.clone()).await?;
        self.inner.store.ask_adjustment(id, note).await?;
        self.inner.tell(Event::Files);
        Ok(())
    }

    /// The file no longer has to be approved, and what waited becomes it.
    ///
    /// # Errors
    ///
    /// Fails when it is not theirs to approve.
    pub async fn drop_approval(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
    ) -> Result<(), CoreError> {
        let (_order, opened, approval) = self.to_approve(&person, sight, id.clone()).await?;
        if let Some(draft) = &approval.draft {
            self.inner.publish(&opened, draft).await?;
        }
        self.inner.store.drop_approval(id).await?;
        self.inner.told_file(opened.kept.conversation_id).await
    }

    /// Keeps how far down a text the person was, from 0 to 1.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file for that person.
    pub async fn keep_place(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
        place: f64,
    ) -> Result<(), CoreError> {
        if !(0.0..=1.0).contains(&place) {
            return Err(CoreError::Invalid(
                "a place is between the start and the end",
            ));
        }
        self.file_of(&person, sight, id.clone(), None).await?;
        let store = &self.inner.store;
        Ok(store.keep_place(person, id, place, now()).await?)
    }

    /// The file and its approval, for who may say yes to it, held still while it is said.
    async fn to_approve(
        &self,
        person: &PersonId,
        sight: Sight,
        id: FileId,
    ) -> Result<(MutexGuard<'_, Cache>, Opened, FileApproval), CoreError> {
        let order = self.inner.shelf.lock().await;
        let opened = self.file_of(person, sight, id.clone(), None).await?;
        let approval = self.inner.store.file_approval(id).await?;
        let approval = approval.ok_or(StoreError::NotFound("approval"))?;
        if !approves(&approval, person, opened.may) {
            return Err(StoreError::Refused("another person approves it".to_owned()).into());
        }
        Ok((order, opened, approval))
    }
}
