//! Copies of the whole database, and the way back from one.

use std::{
    ffi::OsString,
    fs::{self, DirBuilder, File},
    io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use rusqlite::{Connection, OpenFlags, params};

use crate::{Store, StoreError, lock, private, schema};

/// Copies kept. The oldest goes when another is made.
const KEPT: usize = 14;
const PREFIX: &str = "anarchy-";
const SUFFIX: &str = ".db";
/// The files SQLite may keep next to a database.
const COMPANIONS: [&str; 3] = ["", "-wal", "-shm"];

/// One copy on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub path: PathBuf,
    pub at: i64,
    pub bytes: u64,
}

impl Store {
    /// Writes a copy of the database into `folder`, checked before it takes its name, and drops
    /// the oldest ones. Call one at a time.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be written, or the copy does not pass the check.
    pub async fn back_up(&self, folder: PathBuf, at: i64) -> Result<(), StoreError> {
        let database = self.readers.path().to_owned();
        tokio::task::spawn_blocking(move || copy(&database, &folder, at))
            .await
            .map_err(|_| StoreError::Stopped)?
    }
}

/// The copies in a folder, the oldest first.
///
/// # Errors
///
/// Fails when the folder exists and cannot be read.
pub fn backups(folder: &Path) -> Result<Vec<Backup>, StoreError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut backups = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !(name.starts_with(PREFIX) && name.ends_with(SUFFIX)) {
            continue;
        }
        let metadata = entry.metadata()?;
        let modified = metadata.modified()?.duration_since(UNIX_EPOCH);
        backups.push(Backup {
            path: entry.path(),
            at: modified.map_or(0, |since| {
                i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
            }),
            bytes: metadata.len(),
        });
    }
    // The names carry the time they were made.
    backups.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(backups)
}

/// Puts a copy in the place of the database, which is kept aside. Returns where it went, when
/// there was one. No server may be using it.
///
/// # Errors
///
/// Fails, changing nothing, when a server holds the database, or the file is damaged, is not one
/// of this program or comes from a newer version.
pub fn restore(database: &Path, file: &Path, at: i64) -> Result<Option<PathBuf>, StoreError> {
    let _guard = lock(database)?;
    let incoming = with_suffix(database, ".restoring");
    let checked = take_in(file, &incoming);
    if checked.is_err() {
        remove(&incoming)?;
    }
    checked?;
    let aside = database
        .try_exists()?
        .then(|| with_suffix(database, &format!(".before-restore-{at}")));
    for companion in COMPANIONS {
        let current = with_suffix(database, companion);
        if let Some(aside) = &aside
            && current.try_exists()?
        {
            fs::rename(current, with_suffix(aside, companion))?;
        }
    }
    fs::rename(&incoming, database)?;
    sync_folder(database)?;
    Ok(aside)
}

/// Copies the file next to the database and checks the copy, so that what is checked is what is
/// used.
fn take_in(file: &Path, incoming: &Path) -> Result<(), StoreError> {
    let mut source = File::open(file)?;
    remove(incoming)?;
    let mut target = private(incoming)?;
    io::copy(&mut source, &mut target)?;
    target.sync_all()?;
    check(incoming)
}

fn copy(database: &Path, folder: &Path, at: i64) -> Result<(), StoreError> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let unfinished = folder.join("unfinished");
    remove(&unfinished)?;
    // SQLite accepts an empty file, and so it is never readable by others.
    private(&unfinished)?;
    let made = vacuum(database, &unfinished, at).and_then(|stamp| {
        check(&unfinished)?;
        File::open(&unfinished)?.sync_all()?;
        let finished = folder.join(format!("{PREFIX}{stamp}{SUFFIX}"));
        fs::rename(&unfinished, finished)?;
        Ok(sync_folder(&unfinished)?)
    });
    if made.is_err() {
        remove(&unfinished)?;
    }
    made?;
    let kept = backups(folder)?;
    for old in kept.iter().take(kept.len().saturating_sub(KEPT)) {
        remove(&old.path)?;
    }
    Ok(())
}

/// Writes the copy and returns the time to name it with, in UTC.
fn vacuum(database: &Path, target: &Path, at: i64) -> Result<String, StoreError> {
    let target = target
        .to_str()
        .ok_or_else(|| io::Error::other("the folder has no name in UTF-8"))?;
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.execute("VACUUM INTO ?1", [target])?;
    let sql = "SELECT strftime('%Y%m%dT%H%M%fZ', ?1 / 1000.0, 'unixepoch')";
    Ok(connection.query_row(sql, params![at], |row| row.get(0))?)
}

/// Whether a file is a whole database of this program that this version can read.
fn check(path: &Path) -> Result<(), StoreError> {
    let inspect = || -> rusqlite::Result<(String, usize, bool)> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let health = connection.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
        let version = schema::version(&connection)?;
        let sql = "SELECT count(*) = 1 FROM sqlite_schema WHERE name = 'conversations'";
        let ours = connection.query_row(sql, [], |row| row.get(0))?;
        Ok((health, version, ours))
    };
    match inspect() {
        Ok((health, version, true)) if health == "ok" && version > 0 => schema::known(version),
        _ => Err(StoreError::Damaged),
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Makes a rename last through a power failure.
fn sync_folder(file: &Path) -> io::Result<()> {
    match file.parent() {
        Some(folder) => File::open(folder)?.sync_all(),
        None => Ok(()),
    }
}
