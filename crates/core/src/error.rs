use anarchy_store::StoreError;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CoreError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("could not encrypt or decrypt a secret")]
    Crypto,
    /// The routine has not finished its last run, or is off; the program is busy with itself.
    #[error("it cannot be done now")]
    Busy,
    /// Every bot was paused at once.
    #[error("every bot is paused")]
    Paused,
    /// The copy from before removing the server.
    #[error("the copy before removing was not kept, and nothing was erased")]
    NotCopied,
    /// A call without the secret of the address it came to.
    #[error("the call was not accepted")]
    Denied,
    #[error("this folder cannot be used")]
    Folder,
    #[error("the tool of this engine is not installed")]
    NotInstalled,
    #[error("what may be spent this month was spent")]
    OverLimit,
    /// The engine ended without what was asked of it.
    #[error("the engine did not answer as asked")]
    Unanswered,
    #[error("the sign-in did not finish")]
    NotSignedIn,
    #[error("the address of the connector did not answer")]
    Offline,
    #[error("the file is too big")]
    TooBig,
    #[error(transparent)]
    Voice(#[from] anarchy_voice::ClientError),
    #[error("could not use the files of the server")]
    Files(#[from] std::io::Error),
    #[error("git did not do it: {0}")]
    Git(&'static str),
    /// Something the person can correct.
    #[error("{0}")]
    Invalid(&'static str),
}
