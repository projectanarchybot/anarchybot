//! The files the person keeps. Each is a copy of an attachment, tied to a thing of kind
//! `document`, and leaves with it.

use std::{io, path::PathBuf};

use anarchy_store::{
    AttachmentId, AttachmentKind, Document, Item, ItemId, PersonId, Sight, StoreError, make_folder,
};

use crate::{Core, CoreError, Inner, items::ItemInput, log, now};

/// Bytes of the text of a document that are searched.
const LONGEST_TEXT: u64 = 200_000;

impl Core {
    /// Keeps a file sent to a conversation as a document of the person, with the text of a plain
    /// one searchable.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file, its conversation keeps nothing, or it cannot be copied.
    pub async fn keep_document(
        &self,
        by: PersonId,
        attachment_id: AttachmentId,
        title: Option<String>,
    ) -> Result<Item, CoreError> {
        let inner = &self.inner;
        let (conversation_id, attachment) = inner.store.attachment(attachment_id).await?;
        if inner.unkept.has(&conversation_id) {
            return Err(CoreError::Invalid("nothing is kept of this conversation"));
        }
        let source = inner
            .files
            .of(&conversation_id)
            .join(attachment.file_name());
        let text = match attachment.kind {
            AttachmentKind::Text => read_start(source.clone()).await?,
            AttachmentKind::Image | AttachmentKind::Other => String::new(),
        };
        let input = ItemInput {
            kind: Some("document".to_owned()),
            title: Some(title.unwrap_or_else(|| attachment.name.clone())),
            ..ItemInput::default()
        };
        let item = self.save_item(by, input).await?;
        make_folder(&inner.documents)?;
        let target = inner
            .documents
            .join(Document::file_name(&item.id, &attachment.extension));
        if tokio::fs::hard_link(&source, &target).await.is_err() {
            tokio::fs::copy(&source, &target).await?;
        }
        let document = Document {
            item_id: item.id.clone(),
            name: attachment.name,
            extension: attachment.extension,
            kind: attachment.kind,
            bytes: attachment.bytes,
        };
        inner.store.keep_document(document, text, now()).await?;
        Ok(item)
    }

    /// The file of a document the person sees, and where it is.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such document.
    pub async fn document(
        &self,
        sight: Sight,
        item_id: ItemId,
    ) -> Result<(Document, PathBuf), CoreError> {
        let document = self.inner.store.document(sight, item_id).await?;
        let name = Document::file_name(&document.item_id, &document.extension);
        let path = self.inner.documents.join(name);
        Ok((document, path))
    }
}

impl Inner {
    /// Deletes the files of the documents removed. What fails is tried again another time.
    pub(crate) async fn drop_gone_documents(&self) {
        let gone = match self.store.documents_gone().await {
            Ok(gone) => gone,
            Err(error) => {
                log("could not read the documents removed", &error);
                return;
            }
        };
        let mut deleted = Vec::new();
        for (item_id, extension) in gone {
            let path = self
                .documents
                .join(Document::file_name(&item_id, &extension));
            match tokio::fs::remove_file(path).await {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    log("could not delete the file of a document", &error);
                }
                _ => deleted.push(item_id),
            }
        }
        if !deleted.is_empty() {
            self.store.documents_deleted(deleted);
        }
    }
}

/// The beginning of a text file.
async fn read_start(path: PathBuf) -> Result<String, CoreError> {
    let read = tokio::task::spawn_blocking(move || {
        let mut bytes = Vec::new();
        let file = std::fs::File::open(path)?;
        io::Read::read_to_end(&mut io::Read::take(file, LONGEST_TEXT), &mut bytes)?;
        Ok::<_, io::Error>(String::from_utf8_lossy(&bytes).into_owned())
    });
    Ok(read.await.map_err(|_| StoreError::Stopped)??)
}
