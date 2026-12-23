//! Going back to an exact moment. The server notes what was asked and starts again; before it
//! opens the database, it puts it back. So nothing is using it, and a cut in the middle is tried
//! again at the next start.

use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

use anarchy_platform::files::private_options;
use serde::Serialize;

use crate::{BACKUPS, DATABASE, now};

/// Holds the time asked for, until it is done.
const ASKED: &str = "going-back";

/// How the last time it was asked went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Went {
    /// The moment asked for.
    at: i64,
    /// Everything is as it was before asking.
    failed: bool,
}

/// Notes that the database is to be put back as it was at `at` at the next start.
pub(crate) fn ask(data: &Path, at: i64) -> io::Result<()> {
    let unfinished = data.join(format!("{ASKED}.unfinished"));
    let mut file = private_options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&unfinished)?;
    write!(file, "{at}")?;
    file.sync_all()?;
    fs::rename(unfinished, asked(data))
}

fn asked(data: &Path) -> PathBuf {
    data.join(ASKED)
}

/// Does what was asked, when something was. Before the database is opened.
pub(crate) fn at_start(data: &Path, files: &Path) -> Option<Went> {
    let request = asked(data);
    let at: i64 = fs::read_to_string(&request).ok()?.trim().parse().ok()?;
    let went = anarchy_store::go_back(&data.join(DATABASE), files, &data.join(BACKUPS), at, now());
    if let Err(error) = &went {
        tracing::error!(
            error = error as &dyn std::error::Error,
            "could not go back: everything stays as it was"
        );
    }
    // Done or not, it is not tried again by itself.
    if let Err(error) = fs::remove_file(request) {
        tracing::error!(%error, "could not forget what was asked");
    }
    Some(Went {
        at,
        failed: went.is_err(),
    })
}
