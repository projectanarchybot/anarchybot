//! Services outside that keep files or make pictures, each behind a trait. None is linked: what
//! each needs is an account only the owner of the server can register, and nothing is sent
//! outside until then.

use std::{future::Future, path::Path};

use anarchy_store::{FileId, Item, Sight};

use crate::{Core, CoreError, shelf::Hand};

/// A file as a service outside lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudFile {
    pub key: String,
    pub name: String,
}

/// Google Drive, OneDrive and the like.
pub trait CloudFiles: Send + Sync {
    fn list(&self) -> impl Future<Output = Result<Vec<CloudFile>, CoreError>> + Send;
    /// Gives the file whole in memory: before a real service is linked, this has to write it to
    /// disk in pieces, as what is sent in pieces does.
    fn fetch(&self, key: &str) -> impl Future<Output = Result<Vec<u8>, CoreError>> + Send;
    /// Takes the file from where it is, so that a big one is never whole in memory.
    fn store(&self, name: &str, from: &Path) -> impl Future<Output = Result<(), CoreError>> + Send;
}

/// Who makes a picture from words.
pub trait PictureMaker: Send + Sync {
    fn make(&self, words: &str) -> impl Future<Output = Result<Vec<u8>, CoreError>> + Send;
}

impl Core {
    /// Brings a file of a service into the documents of the person.
    ///
    /// # Errors
    ///
    /// Fails when the service does not give it, or it cannot be kept.
    pub async fn bring_file(
        &self,
        cloud: &impl CloudFiles,
        file: &CloudFile,
        hand: &Hand,
    ) -> Result<Item, CoreError> {
        let content = cloud.fetch(&file.key).await?;
        let mut upload = self
            .upload_document(&file.name, hand.person.clone())
            .await?;
        upload.write(&content).await?;
        self.keep_upload(upload).await
    }

    /// Sends a file the person sees to a service.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file, or the service does not take it.
    pub async fn send_file(
        &self,
        cloud: &impl CloudFiles,
        hand: &Hand,
        sight: Sight,
        id: FileId,
    ) -> Result<(), CoreError> {
        let opened = self.file_of(&hand.person, sight, id, None).await?;
        cloud.store(&opened.kept.name, &opened.path).await
    }

    /// A picture made of `words`, kept among the documents of the person.
    ///
    /// # Errors
    ///
    /// Fails when the maker does not answer or what it gives is not kept.
    pub async fn make_picture(
        &self,
        maker: &impl PictureMaker,
        name: &str,
        words: &str,
        hand: &Hand,
    ) -> Result<Item, CoreError> {
        let content = maker.make(words).await?;
        let mut upload = self.upload_document(name, hand.person.clone()).await?;
        upload.write(&content).await?;
        self.keep_upload(upload).await
    }
}
