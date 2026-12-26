//! The files the person keeps, sent for that or copied from a conversation. Each is tied to a
//! thing of kind `document`, and leaves with it.

use std::{
    io,
    path::{Path, PathBuf},
};

use anarchy_store::{
    Attachment, AttachmentId, AttachmentKind, Document, Item, ItemId, PersonId, Sight, StoreError,
    make_folder,
};

use crate::{Core, CoreError, Event, Inner, Upload, items::ItemInput, log, now};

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
        let (conversation_id, attachment) = inner.store.attachment(attachment_id.clone()).await?;
        if inner.unkept.has(&conversation_id) {
            return Err(CoreError::Invalid("nothing is kept of this conversation"));
        }
        let source = inner
            .files
            .of(&conversation_id)
            .join(attachment.file_name());
        let title = title.unwrap_or_else(|| attachment.name.clone());
        let item = self.file_away(by, title, attachment, &source).await?;
        // The list of files shows the one of the conversation, not the two.
        inner
            .store
            .record_copy(item.id.to_string(), attachment_id.to_string());
        Ok(item)
    }

    /// Keeps a file that arrived whole as a document of the person, called as the file is.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be saved.
    pub async fn keep_upload(&self, mut upload: Upload) -> Result<Item, CoreError> {
        let file = upload.arrived().await?;
        let title = Path::new(&file.name).file_stem().map_or_else(
            || file.name.clone(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let source = upload.path().await?;
        self.file_away(upload.by.clone(), title, file, &source)
            .await
    }

    /// Makes the thing of a document, and puts a copy of its file beside it.
    async fn file_away(
        &self,
        by: PersonId,
        title: String,
        file: Attachment,
        source: &Path,
    ) -> Result<Item, CoreError> {
        let inner = &self.inner;
        let text = match file.kind {
            AttachmentKind::Text => read_start(source.to_owned()).await?,
            AttachmentKind::Image | AttachmentKind::Other => String::new(),
        };
        let input = ItemInput {
            kind: Some("document".to_owned()),
            title: Some(title),
            ..ItemInput::default()
        };
        let item = self.save_item(by, input).await?;
        make_folder(&inner.documents)?;
        let target = inner
            .documents
            .join(Document::file_name(&item.id, &file.extension));
        if tokio::fs::hard_link(source, &target).await.is_err() {
            tokio::fs::copy(source, &target).await?;
        }
        let document = Document {
            item_id: item.id.clone(),
            name: file.name,
            extension: file.extension,
            kind: file.kind,
            bytes: file.bytes,
        };
        inner.store.keep_document(document, text, now()).await?;
        inner.tell(Event::Files);
        Ok(item)
    }

    /// The documents of the things the person sees.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn documents(&self, sight: Sight) -> Result<Vec<Document>, CoreError> {
        Ok(self.inner.store.documents(sight).await?)
    }

    /// The file of a document the person sees or was given, and where it is.
    ///
    /// # Errors
    ///
    /// Fails when the person reaches no such document.
    pub async fn document(
        &self,
        person: &PersonId,
        sight: Sight,
        item_id: ItemId,
    ) -> Result<(Document, PathBuf), CoreError> {
        let store = &self.inner.store;
        let document = match store.document(sight, item_id.clone()).await {
            Err(StoreError::NotFound(_)) => store.lent_document(person.clone(), item_id).await?,
            found => found?,
        };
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
            // Its smaller copies go with it, when there are any.
            let _ = tokio::fs::remove_dir_all(self.files.sized(item_id.as_str())).await;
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
