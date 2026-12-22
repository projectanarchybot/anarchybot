use anarchy_store::StoreError;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CoreError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("could not encrypt or decrypt a secret")]
    Crypto,
    #[error("this folder cannot be used")]
    Folder,
    #[error("the tool of this engine is not installed")]
    NotInstalled,
    #[error("the sign-in did not finish")]
    NotSignedIn,
    #[error("the address of the connector did not answer")]
    Offline,
    /// Something the person can correct.
    #[error("{0}")]
    Invalid(&'static str),
}
