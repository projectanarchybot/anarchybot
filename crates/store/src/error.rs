use std::{io, sync::Arc};

use rusqlite::{ErrorCode, ffi};

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    #[error("the database is already open in another server")]
    InUse,
    #[error("the database was written by a newer version ({found}, this one knows {known})")]
    Newer { found: usize, known: usize },
    #[error("could not open the database files")]
    Files(#[from] io::Error),
    #[error("the database refused an operation")]
    Sqlite(#[source] rusqlite::Error),
    /// Everything written together failed together, so several callers receive the same cause.
    #[error("could not save to the database")]
    NotSaved(#[source] Arc<rusqlite::Error>),
    #[error("the database stopped answering")]
    Stopped,
    #[error("there is no such {0}")]
    NotFound(&'static str),
    /// Apart from [`StoreError::NotFound`], because whoever still shows it has to be told.
    #[error("the conversation was deleted")]
    Removed,
    #[error("this name or folder is already taken")]
    Taken,
    #[error("the conversation cannot hold more files")]
    Full,
    #[error("there is no room for more {0}")]
    NoRoom(&'static str),
    /// Another change arrived first, and nothing was overwritten.
    #[error("it was changed meanwhile")]
    Changed,
    /// A text read with words hidden, saved in a way that does not tell which word each mask is.
    #[error("a hidden word would be lost: leave each •••• with the words around it")]
    Masked,
    /// A change that does not make sense, said in words whoever asked can act on.
    #[error("{0}")]
    Refused(String),
    #[error("the file is damaged, or is not a database of this program")]
    Damaged,
}

impl StoreError {
    /// What failed, without a word of what was being kept: it may be written down and handed to
    /// somebody.
    #[must_use]
    pub fn cause(&self) -> String {
        match self {
            Self::Files(error) => format!("files: {:?}", error.kind()),
            Self::Sqlite(error) => format!("database: {:?}", error.sqlite_error_code()),
            Self::NotSaved(error) => format!("not saved: {:?}", error.sqlite_error_code()),
            Self::Damaged => "database: damaged".to_owned(),
            _ => "database".to_owned(),
        }
    }

    /// The kind of failure as a number, to be counted by. Like [`StoreError::cause`], it says
    /// nothing of what was being kept.
    #[must_use]
    pub fn number(&self) -> u16 {
        match self {
            Self::Files(error) => file_number(error),
            Self::Sqlite(error) => database_number(error),
            Self::NotSaved(error) => database_number(error),
            Self::Damaged => DAMAGED,
            _ => DATABASE,
        }
    }
}

const DATABASE: u16 = 10;
const DAMAGED: u16 = 13;

fn database_number(error: &rusqlite::Error) -> u16 {
    match error.sqlite_error_code() {
        Some(ErrorCode::DiskFull) => 11,
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => 12,
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => DAMAGED,
        _ => DATABASE,
    }
}

/// [`StoreError::number`] of a failure with the files of the server.
#[must_use]
pub fn file_number(error: &io::Error) -> u16 {
    match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => 21,
        io::ErrorKind::StorageFull => 22,
        io::ErrorKind::NotFound => 23,
        _ => 20,
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_extended_error_code() {
            Some(ffi::SQLITE_CONSTRAINT_UNIQUE) => Self::Taken,
            Some(ffi::SQLITE_CONSTRAINT_FOREIGNKEY) => Self::NotFound("record"),
            _ => Self::Sqlite(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Catches: two kinds of failure counted as one, or a number that moved, which whoever reads
    /// the counts knows them by.
    #[test]
    fn each_kind_of_failure_has_its_number() {
        let database = |code| {
            let failed = ffi::Error::new(code);
            StoreError::from(rusqlite::Error::SqliteFailure(failed, None)).number()
        };
        assert_eq!(database(ffi::SQLITE_FULL), 11);
        assert_eq!(database(ffi::SQLITE_BUSY), 12);
        assert_eq!(database(ffi::SQLITE_CORRUPT), 13);
        assert_eq!(database(ffi::SQLITE_ERROR), 10);
        assert_eq!(StoreError::Damaged.number(), 13);
        assert_eq!(StoreError::Stopped.number(), 10);
        let files = |kind| StoreError::from(io::Error::from(kind)).number();
        assert_eq!(files(io::ErrorKind::PermissionDenied), 21);
        assert_eq!(files(io::ErrorKind::StorageFull), 22);
        assert_eq!(files(io::ErrorKind::NotFound), 23);
        assert_eq!(files(io::ErrorKind::BrokenPipe), 20);
    }
}
