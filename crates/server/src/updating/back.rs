//! Going back to the program that was there, with a database it can read. What was written under
//! the new version is not lost: the database goes on as it is when the old program reads it, and
//! is kept aside, beside the one of before, when it does not.

use std::{ffi::OsString, fs, io, path::Path, time::Duration};

use anarchy_core::now;
use anarchy_platform::{process, signals};
use anarchy_store::{readable, restore};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::time::timeout;

use super::{
    FOLDER, restore_programs,
    watch::{self, Watch},
    write_whole,
};
use crate::DATABASE;

const FILE: &str = "went-back.json";
/// How long a server is given to end when asked, before it is ended.
const PATIENCE: Duration = Duration::from_secs(30);

/// The version that was gone back from, which is not taken again by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WentBack {
    pub(crate) version: String,
    /// When what was written from then on is kept aside, the moment from which.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) apart_since: Option<i64>,
}

pub(crate) fn went(folder: &Path) -> Option<WentBack> {
    serde_json::from_slice(&fs::read(folder.join(FILE)).ok()?).ok()
}

/// A later version that proved itself makes the one gone back from old news.
pub(crate) fn forget(folder: &Path) {
    let removed = fs::remove_file(folder.join(FILE));
    if let Err(error) = removed
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "could not forget the version gone back from");
    }
}

/// Ends the server of the new version, puts the one of before back and starts it. Only once for a
/// version: the watch ends here.
pub(super) async fn go_back(data: &Path, watch: &Watch, args: &[OsString]) -> Result<()> {
    let folder = data.join(FOLDER);
    stop(data, &folder).await;
    restore_programs(&watch.program).context("could not put the program of before back")?;
    note(data, watch)?;
    watch::start_server(data, &watch.program, args)?;
    Ok(())
}

/// With the program of before in place: puts the data where it reads it, and writes down the
/// version gone back from. The watch ends here.
pub(super) fn note(data: &Path, watch: &Watch) -> Result<()> {
    let folder = data.join(FOLDER);
    let apart_since = database(data, watch)?;
    let went = WentBack {
        version: watch.to.clone(),
        apart_since,
    };
    write_whole(&folder.join(FILE), &serde_json::to_vec(&went)?)?;
    watch::end(&folder);
    Ok(())
}

async fn stop(data: &Path, folder: &Path) {
    let asked = timeout(PATIENCE, signals::ask_to_stop(data)).await;
    if !matches!(asked, Ok(Ok(_))) {
        tracing::warn!("the new version did not end when asked");
    }
    if let Some(pid) = watch::running(folder) {
        process::end(&[pid]);
    }
}

/// Leaves the database as it is when the program of before reads it, and puts the one of before
/// the change in its place otherwise. The moment of that one, then.
fn database(data: &Path, watch: &Watch) -> Result<Option<i64>> {
    let database = data.join(DATABASE);
    let Err(error) = readable(&database) else {
        return Ok(None);
    };
    tracing::warn!(cause = %error, "the program of before cannot read the data as it is");
    let (copy, at) = watch.copy.as_ref().context("there is no copy of before")?;
    restore(&database, &watch.files, copy, now()).context("could not put the data back")?;
    Ok(Some(*at))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use anarchy_store::{Store, back_up, backups};
    use anyhow::ensure;

    use super::*;

    /// A database with a copy of it from before the change.
    fn changed(data: &Path) -> Result<Watch> {
        let (database, files) = (data.join(DATABASE), data.join("files"));
        Store::open(&database)?.close();
        back_up(&database, &files, &data.join("backups"), 1_000)?;
        let copy = backups(&data.join("backups"))?.pop().context("no copy")?;
        Ok(Watch {
            from: "1.0.0".into(),
            to: "1.1.0".into(),
            program: PathBuf::new(),
            files,
            copy: Some((copy.path, 1_000)),
            up: false,
            up_since: None,
            falls: 2,
        })
    }

    #[test]
    fn a_database_the_program_of_before_reads_goes_on_as_it_is() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let watch = changed(temp.path())?;

        assert_eq!(database(temp.path(), &watch)?, None);
        Ok(())
    }

    #[test]
    fn one_it_cannot_read_is_kept_beside_the_one_of_before() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let watch = changed(temp.path())?;
        // As a version with a later step of the database leaves it.
        let path = temp.path().join(DATABASE);
        let connection = rusqlite::Connection::open(&path)?;
        connection.pragma_update(None, "user_version", 999)?;
        drop(connection);

        assert_eq!(database(temp.path(), &watch)?, Some(1_000));

        readable(&path)?;
        let aside = fs::read_dir(temp.path())?.flatten().any(|entry| {
            let name = entry.file_name();
            name.to_string_lossy().contains(".before-restore-")
        });
        ensure!(aside, "the newer database was not kept");
        Ok(())
    }
}
