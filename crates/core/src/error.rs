use anarchy_store::StoreError;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CoreError {
    #[error(transparent)]
    Store(#[from] StoreError),
    /// Something the person can correct.
    #[error("{0}")]
    Invalid(&'static str),
}
