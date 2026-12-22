use anarchy_store::StoreError;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CoreError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("could not encrypt or decrypt a secret")]
    Vault,
    /// Something the person can correct.
    #[error("{0}")]
    Invalid(&'static str),
}
