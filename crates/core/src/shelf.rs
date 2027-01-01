//! The app of the files: the files there are, the folders of each person over them, and the sheets
//! and texts changed at the side.
//!
//! Every content change goes through one lock, reads the file as it is then and writes it whole
//! beside itself before taking its place, so that two who save at the same moment both stay. Who
//! may see a file is decided in one place, [`Core::file_of`].

mod approval;
mod board;
mod calc;
pub(crate) mod cloud;
mod csv;
mod grid;
mod merge;
mod sharing;
mod sheets;
mod slides;
pub(crate) mod tools;
mod xlsx;
mod xml;
mod zipped;

use std::{io, path::PathBuf, sync::Arc};

use anarchy_store::{
    AgentId, Attachment, AttachmentId, AttachmentKind, ConversationId, Document, FileId, FileList,
    FilesAsked, FolderId, KeptFile, May, NewChange, PersonId, ShelfChange, Sight, StoreError,
    make_folder, open_to_agents,
};
use serde::Serialize;

pub use approval::ApprovalView;
pub use board::{BoardPicture, BoardPiece, BoardPieceKind, BoardTone, BoardView, Present};
pub(crate) use board::{Boards, is_named as is_board, of_notes as board_of_notes};
pub use grid::Merge;
pub(crate) use grid::column_name;
pub use sharing::ShownLink;
pub(crate) use sheets::Cache;
pub use sheets::{CellSaved, CellView, Content, SheetView};
pub use slides::{Slide, SlideLine, SlidePicture, SlidesView};
pub(crate) use zipped::is_zip;

use crate::{Core, CoreError, Event, Inner, items::ItemInput, now};

/// Rows of a sheet told of a file that is read whole.
const ROWS_OF_A_WHOLE: u32 = 2_000;

/// The words of a sheet or of a Word document, as a bot is told them. `None` for another kind of
/// file, and for one that cannot be opened.
pub(crate) fn packed_words(name: &str, bytes: &[u8]) -> Option<String> {
    zipped::packed_words(name, bytes, (0, ROWS_OF_A_WHOLE))?.ok()
}

/// A text is changed here up to this many bytes.
const LONGEST_TEXT: u64 = 1024 * 1024;
/// Words of one file that are searched.
const INDEXED: usize = 200_000;
/// The longest name of a folder.
const LONGEST_FOLDER: usize = 60;

pub(crate) fn unreadable() -> CoreError {
    CoreError::Invalid("this file cannot be opened here")
}

/// Who changes a file.
#[derive(Debug, Clone)]
pub struct Hand {
    pub person: PersonId,
    /// The bot that does it for them.
    pub agent: Option<AgentId>,
}

impl Hand {
    #[must_use]
    pub fn person(person: PersonId) -> Self {
        Self {
            person,
            agent: None,
        }
    }

    fn change(&self, file_id: FileId, before: String, after: String) -> NewChange {
        NewChange {
            file_id,
            person: self.agent.is_none().then(|| self.person.clone()),
            agent: self.agent.clone(),
            tab: 0,
            cell: None,
            before,
            after,
        }
    }
}

/// A text as it is now. Where it has to be approved, `text` is the approved one.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextView {
    pub id: FileId,
    pub name: String,
    pub text: String,
    /// What a save is made over.
    pub version: i64,
    /// What another wrote meanwhile is in it too.
    pub merged: bool,
    pub history: Vec<ShelfChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval: Option<ApprovalView>,
    /// How far down the person was, from 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<f64>,
}

/// The content of a file as it is changed.
#[derive(Debug)]
pub(super) struct Opened {
    kept: KeptFile,
    path: PathBuf,
    may: May,
}

impl Opened {
    /// Refuses to change what the person, or their bot, was only given to read.
    fn writable(&self) -> Result<(), CoreError> {
        if self.may == May::Change {
            return Ok(());
        }
        Err(StoreError::Refused("this file may only be read".to_owned()).into())
    }
}

impl Core {
    /// The folders of a person and the files asked for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn files(
        &self,
        person: PersonId,
        sight: Sight,
        asked: FilesAsked,
    ) -> Result<FileList, CoreError> {
        Ok(self.inner.store.shelf(person, sight, asked).await?)
    }

    /// Makes a folder of a person, or renames and moves one.
    ///
    /// # Errors
    ///
    /// Fails when the name is empty or the parent cannot hold it.
    pub async fn put_file_folder(
        &self,
        person: PersonId,
        id: FolderId,
        name: &str,
        parent: Option<FolderId>,
    ) -> Result<(), CoreError> {
        let name: String = name
            .trim()
            .chars()
            .filter(|one| !one.is_control())
            .take(LONGEST_FOLDER)
            .collect();
        if name.is_empty() {
            return Err(CoreError::Invalid("a folder needs a name"));
        }
        let store = &self.inner.store;
        store
            .put_shelf_folder(person, id, name, parent, now())
            .await?;
        self.inner.tell(Event::Files);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_file_folder(
        &self,
        person: PersonId,
        id: FolderId,
    ) -> Result<(), CoreError> {
        self.inner.store.remove_shelf_folder(person, id).await?;
        self.inner.tell(Event::Files);
        Ok(())
    }

    /// Puts a file the person sees in one of their folders, or in none.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file or folder.
    pub async fn move_file(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
        folder: Option<FolderId>,
    ) -> Result<(), CoreError> {
        self.file_of(&person, sight, id.clone(), None).await?;
        let store = &self.inner.store;
        store.place_file(person, id, folder, now()).await?;
        self.inner.tell(Event::Files);
        Ok(())
    }

    /// Where the bytes of a file are, for who the store says reaches it.
    pub(super) async fn file_of(
        &self,
        person: &PersonId,
        sight: Sight,
        id: FileId,
        agent: Option<&AgentId>,
    ) -> Result<Opened, CoreError> {
        let store = &self.inner.store;
        let (kept, may) = store
            .shelf_file(person.clone(), sight, id, agent.cloned())
            .await?;
        let path =
            self.inner
                .kept_path(&kept.id, &kept.extension, kept.conversation_id.as_ref())?;
        Ok(Opened { kept, path, may })
    }

    /// The name and all the bytes of a file, to go with something else.
    pub(crate) async fn shelf_bytes(
        &self,
        person: &PersonId,
        sight: Sight,
        id: FileId,
    ) -> Result<(String, Vec<u8>), CoreError> {
        let opened = self.file_of(person, sight, id, None).await?;
        if tokio::fs::metadata(&opened.path).await?.len() > self.largest_file().await? {
            return Err(CoreError::TooBig);
        }
        let bytes = tokio::fs::read(&opened.path).await?;
        Ok((opened.kept.name, bytes))
    }

    /// A text file as it is now.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file, or it is not a text that fits.
    pub async fn file_text(
        &self,
        person: &PersonId,
        sight: Sight,
        id: FileId,
    ) -> Result<TextView, CoreError> {
        let opened = self.file_of(person, sight, id, None).await?;
        let _order = self.inner.shelf.lock().await;
        self.inner.text_view(&opened, person, false).await
    }

    /// Saves a text written over `base`. What another saved meanwhile stays, joined to it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file or it cannot be written.
    pub async fn save_text(
        &self,
        hand: Hand,
        sight: Sight,
        id: FileId,
        text: &str,
        base: i64,
    ) -> Result<TextView, CoreError> {
        let agent = hand.agent.as_ref();
        let opened = self.file_of(&hand.person, sight, id, agent).await?;
        opened.writable()?;
        // A whole text would take the place of what others drew meanwhile.
        if board::is_named(&opened.kept.name) {
            return Err(CoreError::Invalid("a board is changed piece by piece"));
        }
        if text.len() as u64 > LONGEST_TEXT {
            return Err(CoreError::TooBig);
        }
        let _order = self.inner.shelf.lock().await;
        let filed = read_text(&opened).await?;
        let store = &self.inner.store;
        let approval = store.file_approval(opened.kept.id.clone()).await?;
        let waiting = approval
            .as_ref()
            .and_then(|approval| approval.draft.clone());
        let current = waiting.unwrap_or_else(|| filed.clone());
        let history = self
            .inner
            .store
            .shelf_changes(opened.kept.id.clone())
            .await?;
        let latest = history.first().map_or(0, |change| change.seq);
        let merged = base != latest;
        let saved = if merged {
            let before = match history.iter().find(|change| change.seq == base) {
                Some(change) => change.after.as_str(),
                None if base == 0 => history.last().map_or("", |first| first.before.as_str()),
                None => "",
            };
            merge::merge(before, &current, text)
        } else {
            text.to_owned()
        };
        if saved != current {
            let change = hand.change(opened.kept.id.clone(), current, saved.clone());
            if approval.is_some() {
                // The file keeps what was approved until someone approves this.
                let draft = (saved != filed).then(|| saved.clone());
                store.keep_draft(opened.kept.id.clone(), draft).await?;
                store.list_change(change, now()).await?;
                self.inner
                    .told_file(opened.kept.conversation_id.clone())
                    .await?;
            } else {
                let words = saved.chars().take(INDEXED).collect();
                self.inner
                    .rewrite(&opened, saved.as_bytes(), change, Some(words))
                    .await?;
            }
        }
        self.inner.text_view(&opened, &hand.person, merged).await
    }

    /// Puts a text back as it was after one of its changes.
    ///
    /// # Errors
    ///
    /// Fails when there is no such change.
    pub async fn restore_text(
        &self,
        hand: Hand,
        sight: Sight,
        id: FileId,
        seq: i64,
    ) -> Result<TextView, CoreError> {
        let history = self
            .file_history(&hand.person, sight.clone(), id.clone())
            .await?;
        let change = history.iter().find(|change| change.seq == seq);
        // Zero is the text as it arrived.
        let text = match (change, seq) {
            (Some(change), _) => change.after.clone(),
            (None, 0) => history
                .last()
                .map(|first| first.before.clone())
                .ok_or(StoreError::NotFound("version"))?,
            (None, _) => return Err(StoreError::NotFound("version").into()),
        };
        let latest = history.first().map_or(0, |change| change.seq);
        self.save_text(hand, sight, id, &text, latest).await
    }

    /// The changes of a file, newest first.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file.
    pub async fn file_history(
        &self,
        person: &PersonId,
        sight: Sight,
        id: FileId,
    ) -> Result<Vec<ShelfChange>, CoreError> {
        let opened = self.file_of(person, sight, id.clone(), None).await?;
        let mut history = self.inner.store.shelf_changes(id).await?;
        self.inner
            .approval_view(&opened, person, &mut history)
            .await?;
        Ok(history)
    }
}

async fn read_text(opened: &Opened) -> Result<String, CoreError> {
    let is_text =
        opened.kept.kind == AttachmentKind::Text && sheets::kind_of(&opened.kept.name).is_none();
    if !is_text || tokio::fs::metadata(&opened.path).await?.len() > LONGEST_TEXT {
        return Err(unreadable());
    }
    String::from_utf8(tokio::fs::read(&opened.path).await?).map_err(|_| unreadable())
}

impl Inner {
    /// Where the bytes of a file are: in the folder of its conversation, or among the documents.
    pub(crate) fn kept_path(
        &self,
        id: &FileId,
        extension: &str,
        conversation: Option<&ConversationId>,
    ) -> Result<PathBuf, CoreError> {
        Ok(match conversation {
            Some(conversation) => self
                .files
                .of(conversation)
                .join(format!("{id}.{extension}")),
            None => {
                let id = id.as_str().parse().map_err(|_| unreadable())?;
                self.documents.join(Document::file_name(&id, extension))
            }
        })
    }

    async fn text_view(
        &self,
        opened: &Opened,
        person: &PersonId,
        merged: bool,
    ) -> Result<TextView, CoreError> {
        let id = opened.kept.id.clone();
        let mut history = self.store.shelf_changes(id.clone()).await?;
        let version = history.first().map_or(0, |change| change.seq);
        let approval = self.approval_view(opened, person, &mut history).await?;
        Ok(TextView {
            name: opened.kept.name.clone(),
            text: read_text(opened).await?,
            place: self.store.place_of(person.clone(), id.clone()).await?,
            id,
            version,
            merged,
            history,
            approval,
        })
    }

    /// Puts `content` in the place of a file, all of it or none, and notes the change.
    async fn rewrite(
        &self,
        opened: &Opened,
        content: &[u8],
        change: NewChange,
        words: Option<String>,
    ) -> Result<(), CoreError> {
        self.replace(opened, content).await?;
        let bytes = i64::try_from(content.len()).map_err(|_| CoreError::TooBig)?;
        self.store
            .record_change(change, bytes, words, now())
            .await?;
        self.told_file(opened.kept.conversation_id.clone()).await
    }

    /// The new content takes the place of the old one by name, which leaves alone what else was
    /// linked to it: a copy given to another conversation stays as it was.
    async fn replace(&self, opened: &Opened, content: &[u8]) -> Result<(), CoreError> {
        let beside = opened.path.with_extension("new");
        tokio::fs::write(&beside, content).await?;
        open_to_agents(&beside, 0o644)?;
        tokio::fs::rename(&beside, &opened.path).await?;
        Ok(())
    }

    async fn told_file(&self, conversation_id: Option<ConversationId>) -> Result<(), CoreError> {
        self.tell(Event::Files);
        match conversation_id {
            Some(conversation_id) => self.tell_attachments(conversation_id).await,
            None => Ok(()),
        }
    }

    /// Keeps the words of the files that are plain text, so that they are found by them.
    pub(crate) async fn index_text(
        &self,
        id: &AttachmentId,
        path: PathBuf,
    ) -> Result<(), CoreError> {
        let text = tokio::task::spawn_blocking(move || {
            let mut bytes = Vec::new();
            let file = std::fs::File::open(path)?;
            io::Read::read_to_end(&mut io::Read::take(file, INDEXED as u64), &mut bytes)?;
            Ok::<_, io::Error>(String::from_utf8_lossy(&bytes).into_owned())
        })
        .await
        .map_err(|_| StoreError::Stopped)??;
        let id = id.as_str().parse().map_err(|_| unreadable())?;
        Ok(self.store.index_file(id, text).await?)
    }
}

impl Core {
    /// Keeps a file that a change could not take the place of, as a new one beside it.
    pub(super) async fn keep_copy(
        &self,
        hand: &Hand,
        opened: &Opened,
        name: String,
        content: &[u8],
    ) -> Result<FileId, CoreError> {
        let kept = &opened.kept;
        let extension = name.rsplit_once('.').map_or("bin", |(_, end)| end);
        let attachment = Attachment {
            id: AttachmentId::random(),
            extension: extension.to_ascii_lowercase(),
            bytes: i64::try_from(content.len()).map_err(|_| CoreError::TooBig)?,
            kind: kept.kind,
            name,
            heard: None,
            said_in: None,
            message_id: None,
            pages: None,
            made: None,
            recorded: None,
        };
        let inner = &self.inner;
        let id: FileId = attachment.id.as_str().parse().map_err(|_| unreadable())?;
        let id = match &kept.conversation_id {
            Some(conversation) => {
                make_folder(&inner.files.of(conversation))?;
                let path = inner.files.of(conversation).join(attachment.file_name());
                tokio::fs::write(&path, content).await?;
                open_to_agents(&path, 0o644)?;
                inner
                    .store
                    .add_attachment(conversation.clone(), attachment, hand.person.clone(), now())
                    .await?;
                inner.told_file(Some(conversation.clone())).await?;
                id
            }
            None => {
                let input = ItemInput {
                    kind: Some("document".to_owned()),
                    title: Some(attachment.name.clone()),
                    ..ItemInput::default()
                };
                let item = self.save_item(hand.person.clone(), input).await?;
                make_folder(&inner.documents)?;
                let name = Document::file_name(&item.id, &attachment.extension);
                tokio::fs::write(inner.documents.join(name), content).await?;
                let id = item.id.as_str().parse().map_err(|_| unreadable())?;
                let document = Document {
                    item_id: item.id,
                    name: attachment.name,
                    extension: attachment.extension,
                    kind: attachment.kind,
                    bytes: attachment.bytes,
                };
                inner
                    .store
                    .keep_document(document, String::new(), now())
                    .await?;
                inner.tell(Event::Files);
                id
            }
        };
        // Who saw the file sees what was kept in its place.
        let original = kept.id.clone();
        let store = &inner.store;
        store
            .share_alike(original, id.clone(), hand.person.clone())
            .await?;
        Ok(id)
    }
}

/// The shelf is shared by the whole program: what is open and the order of the saves.
pub(crate) type Lock = tokio::sync::Mutex<Cache>;

pub(crate) fn lock() -> Arc<Lock> {
    Arc::default()
}
