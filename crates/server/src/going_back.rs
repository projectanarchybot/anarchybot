//! Going back to an exact moment. The server notes what was asked and starts again; before it
//! opens the database, it puts it back. So nothing is using it, and a cut in the middle is tried
//! again at the next start.

use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use anarchy_platform::files::private_options;
use anarchy_store::{StoreError, backups, restore};
use serde::Serialize;

use crate::{BACKUPS, DATABASE, happened::What, now};

/// Holds the time asked for, until it is done.
const ASKED: &str = "going-back";
/// In place of a time: the newest copy that is whole, for a database found damaged.
const LAST_COPY: &str = "copy";
/// In place of a time: the copy the person brought, opened in [`OPENED`].
const OPENED_COPY: &str = "opened";
/// The file the person brought, as it came.
pub(crate) const BROUGHT: &str = "brought-copy";
/// The folder of the data it is opened into.
pub(crate) const OPENED: &str = "own-copy";

/// How the last time it was asked went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Went {
    /// The moment asked for.
    at: i64,
    /// Everything is as it was before asking.
    failed: bool,
}

impl Went {
    /// Whether everything stayed as it was.
    pub(crate) fn failed(self) -> bool {
        self.failed
    }

    /// What is noted of it.
    pub(crate) fn mark(self) -> What {
        match self.failed {
            true => What::NotWentBack,
            false => What::WentBack { to: self.at },
        }
    }
}

/// Notes that the database is to be put back as it was at `at` at the next start.
pub(crate) fn ask(data: &Path, at: i64) -> io::Result<()> {
    keep(data, &at.to_string())
}

/// Notes that the newest whole copy is to take the place of the database at the next start. The
/// damaged one is kept beside it, as it is.
pub(crate) fn ask_for_copy(data: &Path) -> io::Result<()> {
    keep(data, LAST_COPY)
}

/// Notes that the database is to give way to the copy the person brought, at the next start.
pub(crate) fn ask_for_opened(data: &Path) -> io::Result<()> {
    keep(data, OPENED_COPY)
}

fn keep(data: &Path, request: &str) -> io::Result<()> {
    let unfinished = data.join(format!("{ASKED}.unfinished"));
    let mut file = private_options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&unfinished)?;
    file.write_all(request.as_bytes())?;
    file.sync_all()?;
    fs::rename(unfinished, asked(data))
}

fn asked(data: &Path) -> PathBuf {
    data.join(ASKED)
}

/// Does what was asked, when something was. Before the database is opened.
pub(crate) fn at_start(data: &Path, files: &Path) -> Option<Went> {
    let request = asked(data);
    let Ok(written) = fs::read_to_string(&request) else {
        // A copy opened and left is not kept: it can be read by whoever reads the folder.
        forget_opened(data);
        // One brought and never opened goes too.
        if let Err(error) = fs::remove_file(data.join(BROUGHT))
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::error!(%error, "could not remove the copy that was brought");
        }
        return None;
    };
    let database = data.join(DATABASE);
    let copies = data.join(BACKUPS);
    let (at, went) = match written.trim() {
        LAST_COPY => newest_whole(&database, files, &copies),
        OPENED_COPY => opened_copy(data, &database, files, &copies),
        time => {
            let at = time.parse().ok()?;
            let went = anarchy_store::go_back(&database, files, &copies, at, now());
            (at, went)
        }
    };
    if let Err(error) = &went {
        tracing::error!(
            cause = error.cause(),
            "could not go back: everything stays as it was"
        );
    }
    // Done or not, it is not tried again by itself.
    if let Err(error) = fs::remove_file(request) {
        tracing::error!(%error, "could not forget what was asked");
    }
    forget_opened(data);
    Some(Went {
        at,
        failed: went.is_err(),
    })
}

/// Puts the copy the person opened in the place of the database, and says of when it was.
fn opened_copy(
    data: &Path,
    database: &Path,
    files: &Path,
    copies: &Path,
) -> (i64, Result<(), StoreError>) {
    let opened = data.join(OPENED).join(DATABASE);
    let at = made_at(&opened).unwrap_or_else(now);
    let went = anarchy_store::go_back_to(database, files, copies, &opened, now());
    (at, went)
}

/// When a file was last written, which for an opened copy is when the copy was made.
pub(crate) fn made_at(file: &Path) -> Option<i64> {
    let modified = fs::metadata(file).ok()?.modified().ok()?;
    let since = modified.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_millis()).ok()
}

fn forget_opened(data: &Path) {
    match fs::remove_dir_all(data.join(OPENED)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            tracing::error!(%error, "could not remove the copy that was opened");
        }
        _ => {}
    }
}

/// Puts the newest copy that passes the check in the place of the database, and says of when it
/// was.
fn newest_whole(database: &Path, files: &Path, copies: &Path) -> (i64, Result<(), StoreError>) {
    // The last minutes too, when the changes kept still make a whole database.
    let latest = now();
    if anarchy_store::go_back_damaged(database, files, copies, latest).is_ok() {
        return (latest, Ok(()));
    }
    let mut found = match backups(copies) {
        Ok(found) => found,
        Err(error) => return (now(), Err(error)),
    };
    let mut failed = StoreError::NotFound("copy");
    while let Some(copy) = found.pop() {
        match restore(database, files, &copy.path, now()) {
            Ok(_) => return (copy.at, Ok(())),
            Err(error) => failed = error,
        }
    }
    (now(), Err(failed))
}

#[cfg(test)]
mod tests {
    use anarchy_store::{Store, back_up};
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn a_damaged_database_gives_way_to_the_last_whole_copy() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let data = folder.path();
        let (database, files) = (data.join(DATABASE), data.join("files"));
        Store::open(&database)?.close();
        back_up(&database, &files, &data.join(BACKUPS), 1_000)?;
        fs::write(&database, b"not a database any more")?;
        ask_for_copy(data)?;

        let went = at_start(data, &files);

        ensure!(went.is_some_and(|went| !went.failed), "{went:?}");
        Store::open(&database)?.close();
        // The damaged one is beside it, as it was.
        let beside = fs::read_dir(data)?.flatten().find(|entry| {
            let name = entry.file_name();
            name.to_string_lossy().contains(".before-restore-")
                && entry.path().is_file()
                && fs::read(entry.path()).is_ok_and(|bytes| bytes.starts_with(b"not a database"))
        });
        ensure!(beside.is_some(), "the damaged database was not kept");
        Ok(())
    }
}
