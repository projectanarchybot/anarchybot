//! A file sent in pieces, which goes on from where it stopped after the network falls, the page is
//! loaded again or the server starts again.

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use anarchy_store::{
    Attachment, AttachmentId, ConversationId, Item, PendingUpload, PersonId, open_to_agents,
};
use serde::Serialize;
use tokio::{fs::File, io::AsyncWriteExt};

use crate::{Core, CoreError, Event, Upload, attachments::INCOMING, now};

/// What one file may weigh while the owner chose nothing.
pub const DEFAULT_LARGEST: u64 = 2_000_000_000;
/// What the owner may choose from.
const CHOICES: std::ops::RangeInclusive<u64> = 1024 * 1024..=64 * 1024 * 1024 * 1024;

pub(crate) type Busy = Arc<Mutex<HashSet<String>>>;

/// How far an upload is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sending {
    pub id: String,
    pub received: u64,
}

/// What an upload became once it was whole.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Received {
    Attached(Box<Attachment>),
    Kept(Box<Item>),
}

/// One piece of an upload being written. Only one at a time for each.
#[derive(Debug)]
pub struct Piece {
    file: File,
    /// What had arrived when it began.
    pub received: u64,
    left: u64,
    _held: Held,
}

#[derive(Debug)]
struct Held {
    busy: Busy,
    id: String,
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        busy.remove(&self.id);
    }
}

impl Piece {
    /// # Errors
    ///
    /// Fails when more arrives than the file was said to weigh, or it cannot be written.
    pub async fn write(&mut self, bytes: &[u8]) -> Result<(), CoreError> {
        self.left = self
            .left
            .checked_sub(bytes.len() as u64)
            .ok_or(CoreError::TooBig)?;
        self.file.write_all(bytes).await?;
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when what was written cannot reach the disk.
    pub async fn close(mut self) -> Result<(), CoreError> {
        Ok(self.file.flush().await?)
    }
}

impl Core {
    /// The largest file the server lets in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn largest_file(&self) -> Result<u64, CoreError> {
        let chosen = self.inner.store.largest_file().await?;
        Ok(chosen
            .and_then(|bytes| u64::try_from(bytes).ok())
            .unwrap_or(DEFAULT_LARGEST))
    }

    /// # Errors
    ///
    /// Fails when it is out of what may be chosen, or cannot be saved.
    pub async fn set_largest_file(&self, bytes: u64) -> Result<(), CoreError> {
        if !CHOICES.contains(&bytes) {
            return Err(CoreError::Invalid("choose between 1 MB and 64 GB"));
        }
        let bytes = i64::try_from(bytes).map_err(|_| CoreError::TooBig)?;
        self.inner.store.set_largest_file(Some(bytes)).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    fn sending_path(&self, id: &str) -> PathBuf {
        self.inner.files.root().join(INCOMING).join(id)
    }

    /// Begins to receive a file in pieces: an attachment of a conversation, or a document
    /// without one.
    ///
    /// # Errors
    ///
    /// Fails when the conversation is not reached, the file is too big or it cannot be created.
    pub async fn begin_upload(
        &self,
        person: PersonId,
        conversation_id: Option<ConversationId>,
        name: String,
        bytes: u64,
    ) -> Result<Sending, CoreError> {
        if let Some(conversation) = &conversation_id {
            self.reach(&person, conversation).await?;
        }
        if bytes > self.largest_file().await? {
            return Err(CoreError::TooBig);
        }
        let id = AttachmentId::random().to_string();
        let path = self.sending_path(&id);
        File::options()
            .write(true)
            .create_new(true)
            .open(&path)
            .await?;
        open_to_agents(&path, 0o644)?;
        let pending = PendingUpload {
            id: id.clone(),
            person,
            conversation_id,
            name,
            bytes: i64::try_from(bytes).map_err(|_| CoreError::TooBig)?,
        };
        self.inner.store.add_upload(pending, now()).await?;
        Ok(Sending { id, received: 0 })
    }

    async fn pending(
        &self,
        person: PersonId,
        id: String,
    ) -> Result<(PendingUpload, u64), CoreError> {
        let pending = self.inner.store.upload(id, person).await?;
        let received = tokio::fs::metadata(self.sending_path(&pending.id))
            .await?
            .len();
        Ok((pending, received))
    }

    /// How far an upload of the person is.
    ///
    /// # Errors
    ///
    /// Fails when there is no such upload.
    pub async fn sending(&self, person: PersonId, id: String) -> Result<Sending, CoreError> {
        let (pending, received) = self.pending(person, id).await?;
        Ok(Sending {
            id: pending.id,
            received,
        })
    }

    /// Opens an upload to take its next piece.
    ///
    /// # Errors
    ///
    /// Fails when there is no such upload, or a piece of it is being written.
    pub async fn open_piece(&self, person: PersonId, id: String) -> Result<Piece, CoreError> {
        let busy = Arc::clone(&self.inner.sending);
        let taken = !busy
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id.clone());
        if taken {
            return Err(CoreError::Busy);
        }
        let held = Held {
            busy,
            id: id.clone(),
        };
        let (pending, received) = self.pending(person, id).await?;
        let file = File::options()
            .append(true)
            .open(self.sending_path(&pending.id))
            .await?;
        let bytes = u64::try_from(pending.bytes).map_err(|_| CoreError::TooBig)?;
        Ok(Piece {
            file,
            received,
            left: bytes.saturating_sub(received),
            _held: held,
        })
    }

    /// Keeps an upload that arrived whole.
    ///
    /// # Errors
    ///
    /// Fails when pieces are missing, or it cannot be kept.
    pub async fn finish_upload(&self, person: PersonId, id: String) -> Result<Received, CoreError> {
        let (pending, received) = self.pending(person, id).await?;
        if u64::try_from(pending.bytes) != Ok(received) {
            return Err(CoreError::Invalid("pieces of the file are missing"));
        }
        if let Some(conversation) = &pending.conversation_id {
            self.reach(&pending.person, conversation).await?;
        }
        // Forgotten first: two asks keep it once.
        self.inner.store.remove_upload(pending.id.clone()).await?;
        let path = self.sending_path(&pending.id);
        let conversation = pending.conversation_id.clone();
        let limit = received;
        let upload =
            Upload::whole(conversation, pending.person, &pending.name, path, limit).await?;
        Ok(match pending.conversation_id {
            Some(_) => Received::Attached(Box::new(self.attach(upload).await?)),
            None => Received::Kept(Box::new(self.keep_upload(upload).await?)),
        })
    }

    /// Gives up an upload and removes what arrived of it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such upload.
    pub async fn cancel_upload(&self, person: PersonId, id: String) -> Result<(), CoreError> {
        let pending = self.inner.store.upload(id, person).await?;
        match tokio::fs::remove_file(self.sending_path(&pending.id)).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        Ok(self.inner.store.remove_upload(pending.id).await?)
    }
}
