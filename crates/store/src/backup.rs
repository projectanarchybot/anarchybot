//! Copies of the whole database and of the attached files, and the way back from one.
//!
//! A copy is a file and, beside it, a folder with the attachments its database knows of. A file
//! that did not change since the copy before is shared with it, not written again.

use std::{
    ffi::OsString,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use anarchy_platform::files::{create_private_folder, lock_folder, sync, sync_folder_of};
use rusqlite::{Connection, OpenFlags, params};

use crate::{
    Store, StoreError, conversations,
    files::{entries, files_in, link_or_copy},
    lock, make_folder, open_to_agents, private, schema,
};

/// Copies kept. The oldest goes when another is made.
const KEPT: usize = 14;
const PREFIX: &str = "anarchy-";
const SUFFIX: &str = ".db";
/// What the folder of the attachments of a copy is called, in place of [`SUFFIX`].
const FILES: &str = ".files";
/// Where a copy is made before it takes its name.
const UNFINISHED: &str = "unfinished";
/// The files SQLite may keep next to a database.
const COMPANIONS: [&str; 3] = ["", "-wal", "-shm"];

/// One copy on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub path: PathBuf,
    pub at: i64,
    /// Of the database and of its attachments.
    pub bytes: u64,
}

impl Store {
    /// Writes a copy of the database into `folder`, checked before it takes its name, with the
    /// attachments kept in `files`, and drops the oldest ones.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be written, or the copy does not pass the check.
    pub async fn back_up(
        &self,
        folder: PathBuf,
        files: PathBuf,
        at: i64,
    ) -> Result<(), StoreError> {
        let database = self.readers.path().to_owned();
        tokio::task::spawn_blocking(move || back_up(&database, &files, &folder, at))
            .await
            .map_err(|_| StoreError::Stopped)?
    }
}

/// Whether `database`, which no server may be using, is whole and of a version this program reads.
///
/// # Errors
///
/// Fails when it is damaged, or of a newer version.
pub fn readable(database: &Path) -> Result<(), StoreError> {
    check(database)
}

/// The copies in a folder, the oldest first.
///
/// # Errors
///
/// Fails when the folder exists and cannot be read.
pub fn backups(folder: &Path) -> Result<Vec<Backup>, StoreError> {
    let mut backups = Vec::new();
    for entry in entries(folder)? {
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
            bytes: metadata.len() + bytes_in(&files_beside(&entry.path()))?,
        });
    }
    // The names carry the time they were made.
    backups.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(backups)
}

/// Puts a copy in the place of the database, which is kept aside, and its attachments back in
/// `files`. Returns where the database went, when there was one. No server may be using it.
///
/// # Errors
///
/// Fails, leaving the database as it was, when a server holds it, or the file is damaged, is not
/// one of this program or comes from a newer version.
pub fn restore(
    database: &Path,
    files: &Path,
    file: &Path,
    at: i64,
) -> Result<Option<PathBuf>, StoreError> {
    let _guard = lock(database)?;
    let incoming = with_suffix(database, ".restoring");
    let aside = database
        .try_exists()?
        .then(|| with_suffix(database, &format!(".before-restore-{at}")));
    let ready = take_in(file, &incoming).and_then(|()| {
        pays_nothing_alone(&incoming)?;
        // The next start removes the files the database does not know of: the ones there are now
        // stay with the database they belong to.
        if let Some(aside) = &aside {
            share(files, &files_beside(aside))?;
        }
        Ok(bring_back(&files_beside(file), files)?)
    });
    if ready.is_err() {
        remove(&incoming)?;
    }
    ready?;
    for companion in COMPANIONS {
        let current = with_suffix(database, companion);
        if let Some(aside) = &aside
            && current.try_exists()?
        {
            fs::rename(current, with_suffix(aside, companion))?;
        }
    }
    fs::rename(&incoming, database)?;
    sync_folder_of(database)?;
    Ok(aside)
}

/// A copy put back, here or on another server, brings nobody's leave to pay without asking.
fn pays_nothing_alone(database: &Path) -> Result<(), StoreError> {
    let connection = Connection::open(database)?;
    // A copy from before there was such a leave has no table of it.
    let sql = "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = 'pay_alone')";
    if connection.query_row(sql, [], |row| row.get(0))? {
        connection.execute("DELETE FROM pay_alone", [])?;
    }
    Ok(())
}

/// Has in `into` every file of the conversations in `files`.
fn share(files: &Path, into: &Path) -> io::Result<()> {
    for file in files_in(files)? {
        link_or_copy(&files.join(&file), &into.join(&file))?;
    }
    Ok(())
}

/// Copies the attachments of a copy to where the server keeps them, leaving the ones already
/// there. Never shared: the agents can read these.
fn bring_back(kept: &Path, files: &Path) -> io::Result<()> {
    for file in files_in(kept)? {
        let target = files.join(&file);
        if target.try_exists()? {
            continue;
        }
        if let Some(conversation) = target.parent() {
            make_folder(files)?;
            make_folder(conversation)?;
        }
        fs::copy(kept.join(&file), &target)?;
        open_to_agents(&target, 0o644)?;
    }
    Ok(())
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

/// What [`Store::back_up`] does, which a server using the database does not have to be asked for.
///
/// # Errors
///
/// Fails when the folder cannot be written, or the copy does not pass the check.
pub fn back_up(database: &Path, files: &Path, folder: &Path, at: i64) -> Result<(), StoreError> {
    create_private_folder(folder)?;
    // One at a time, whoever makes it: another waits for its turn.
    let _turn = lock_folder(folder)?;
    let unfinished = folder.join(UNFINISHED);
    let unfinished_files = folder.join(format!("{UNFINISHED}{FILES}"));
    remove(&unfinished)?;
    remove_folder(&unfinished_files)?;
    // SQLite accepts an empty file, and so it is never readable by others.
    private(&unfinished)?;
    let previous = backups(folder)?.pop();
    let previous = previous.map(|backup| files_beside(&backup.path));
    let made = vacuum(database, &unfinished, at).and_then(|stamp| {
        check(&unfinished)?;
        keep_attachments(&unfinished, files, &unfinished_files, previous.as_deref())?;
        sync(&unfinished)?;
        let finished = folder.join(format!("{PREFIX}{stamp}{SUFFIX}"));
        // The folder first: the file is what says there is a copy.
        if unfinished_files.try_exists()? {
            fs::rename(&unfinished_files, files_beside(&finished))?;
        }
        fs::rename(&unfinished, finished)?;
        Ok(sync_folder_of(&unfinished)?)
    });
    if made.is_err() {
        remove(&unfinished)?;
        remove_folder(&unfinished_files)?;
    }
    made?;
    let kept = backups(folder)?;
    for old in kept.iter().take(kept.len().saturating_sub(KEPT)) {
        remove(&old.path)?;
        remove_folder(&files_beside(&old.path))?;
    }
    Ok(())
}

/// Puts in `into` the attachments the database at `copy` knows of: shared with the copy before
/// when it has them, taken from `files` otherwise. One removed meanwhile is left out.
fn keep_attachments(
    copy: &Path,
    files: &Path,
    into: &Path,
    previous: Option<&Path>,
) -> Result<(), StoreError> {
    let connection = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    for file in attached_files(&connection)? {
        let target = into.join(&file);
        let shared = previous.map(|previous| link_or_copy(&previous.join(&file), &target));
        if matches!(shared, Some(Ok(()))) {
            continue;
        }
        match copy_live(&files.join(&file), &target) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}

/// The attachments a database knows of, as `conversation/file`.
pub(crate) fn attached_files(connection: &Connection) -> rusqlite::Result<Vec<PathBuf>> {
    let sql = "SELECT conversation_id, id || '.' || extension FROM attachments";
    let mut query = connection.prepare(sql)?;
    let files = query.query_map([], |row| {
        Ok(Path::new(&row.get::<_, String>(0)?).join(row.get::<_, String>(1)?))
    })?;
    files.collect()
}

/// A copy of its own of a file the server still uses, which nothing done to that one changes.
fn copy_live(live: &Path, target: &Path) -> io::Result<()> {
    if let Some(folder) = target.parent() {
        create_private_folder(folder)?;
    }
    fs::copy(live, target)?;
    open_to_agents(target, 0o600)
}

/// The folder of the attachments that goes with a copy.
fn files_beside(copy: &Path) -> PathBuf {
    if copy.to_string_lossy().ends_with(SUFFIX) {
        // [`FILES`] without its dot.
        copy.with_extension(&FILES[1..])
    } else {
        with_suffix(copy, FILES)
    }
}

fn bytes_in(folder: &Path) -> io::Result<u64> {
    let mut bytes = 0;
    for file in files_in(folder)? {
        bytes += fs::metadata(folder.join(file))?.len();
    }
    Ok(bytes)
}

/// Takes away a folder and all in it, when it is there.
///
/// # Errors
///
/// Fails when it is there and cannot be taken away.
pub fn remove_folder(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Writes the copy and returns the time to name it with, in UTC.
pub(crate) fn vacuum(database: &Path, target: &Path, at: i64) -> Result<String, StoreError> {
    let target = target
        .to_str()
        .ok_or_else(|| io::Error::other("the folder has no name in UTF-8"))?;
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.execute("VACUUM INTO ?1", [target])?;
    drop_unkept(Path::new(target), at)?;
    let sql = "SELECT strftime('%Y%m%dT%H%M%fZ', ?1 / 1000.0, 'unixepoch')";
    Ok(connection.query_row(sql, params![at], |row| row.get(0))?)
}

/// Takes out of a copy the conversations that keep nothing and are open as it is made.
fn drop_unkept(copy: &Path, at: i64) -> Result<(), StoreError> {
    let mut connection = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    // What is deleted is overwritten, and takes what hangs from it along.
    connection.execute_batch("PRAGMA secure_delete = ON; PRAGMA foreign_keys = ON")?;
    let transaction = connection.transaction()?;
    conversations::remove_where(&transaction, "unkept_of IS NOT NULL", at)?;
    transaction.commit()?;
    Ok(())
}

/// Whether a file is a whole database of this program that this version can read.
pub(crate) fn check(path: &Path) -> Result<(), StoreError> {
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

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
}

/// Removes a database no server uses, with what `SQLite` keeps next to it.
pub(crate) fn remove_database(database: &Path) -> io::Result<()> {
    for companion in COMPANIONS {
        remove(&with_suffix(database, companion))?;
    }
    Ok(())
}

/// Gives back every file the database knows of that is gone from `files` and a copy in `folder`
/// still has.
pub(crate) fn bring_back_attached(
    database: &Path,
    files: &Path,
    folder: &Path,
) -> Result<(), StoreError> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let missing: Vec<PathBuf> = attached_files(&connection)?
        .into_iter()
        .filter(|file| !files.join(file).exists())
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    for backup in backups(folder)?.iter().rev() {
        bring_back(&files_beside(&backup.path), files)?;
    }
    Ok(())
}

pub(crate) fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
