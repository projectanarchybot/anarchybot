//! Copies of the whole database and of the attached files, and the way back from one.
//!
//! A copy is a file and, beside it, a folder with the attachments its database knows of. A file
//! that did not change since the copy before is shared with it, not written again.

use std::{
    collections::HashSet,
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
    files::{BIN_FILES, entries, files_in, link_or_copy},
    lock, make_folder, open_to_agents, private, schema,
};

/// Copies kept. The oldest goes when another is made.
const KEPT: usize = 14;
const PREFIX: &str = "anarchy-";
const SUFFIX: &str = ".db";
/// What the folder of the attachments of a copy is called, in place of [`SUFFIX`].
const FILES: &str = ".files";
/// After its time, the name of the copy made just before going back.
const BEFORE: &str = "-before";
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
    /// Made just before going back, of what was there.
    pub before: bool,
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
            before: name.ends_with(&format!("{BEFORE}{SUFFIX}")),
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
        bring_back(&files_beside(file), files, &recordings(&incoming)?)
    });
    if ready.is_err() {
        remove(&incoming)?;
    }
    ready?;
    swap(database, &incoming, aside.as_deref(), || Ok(()))?;
    Ok(aside)
}

/// Puts `incoming` where the database is, which stays at `aside`. At every point there is a whole
/// database at `database`: it is replaced in one step, after what `SQLite` kept beside it is gone.
/// `step` is called between the steps, where a test cuts it short.
fn swap(
    database: &Path,
    incoming: &Path,
    aside: Option<&Path>,
    mut step: impl FnMut() -> io::Result<()>,
) -> Result<(), StoreError> {
    if let Some(aside) = aside {
        // What is only in the log goes into the file, which is then whole by itself. A damaged
        // database refuses, and keeps its log beside where it goes.
        if let Err(error) = write_back(database)
            && check(database).is_ok()
        {
            return Err(error);
        }
        step()?;
        link_or_copy(database, aside)?;
        step()?;
    }
    // Before the new one takes the name, or the log of the old would be read over it.
    for companion in &COMPANIONS[1..] {
        let current = with_suffix(database, companion);
        if !current.try_exists()? {
            continue;
        }
        match aside {
            Some(aside) => fs::rename(current, with_suffix(aside, companion))?,
            None => remove(&current)?,
        }
        step()?;
    }
    fs::rename(incoming, database)?;
    step()?;
    Ok(sync_folder_of(database)?)
}

fn write_back(database: &Path) -> Result<(), StoreError> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let busy: i64 =
        connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
    if busy == 0 {
        Ok(())
    } else {
        Err(io::Error::other("the database is being used").into())
    }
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
/// there. Never shared: the agents can read these, but for the ones in `alone`.
fn bring_back(kept: &Path, files: &Path, alone: &HashSet<PathBuf>) -> Result<(), StoreError> {
    for file in files_in(kept)? {
        let target = files.join(&file);
        if target.try_exists()? {
            continue;
        }
        if let Some(conversation) = target.parent() {
            make_folder(files)?;
            // What is in the bin is not for the agents to read.
            if file.starts_with(BIN_FILES) {
                create_private_folder(&files.join(BIN_FILES))?;
            }
            make_folder(conversation)?;
        }
        fs::copy(kept.join(&file), &target)?;
        let mode = if alone.contains(&file) { 0o600 } else { 0o644 };
        open_to_agents(&target, mode)?;
    }
    Ok(())
}

/// The files the database keeps for one person alone, which no bot opens: the recordings of
/// calls, those in its bin included.
fn recordings(database: &Path) -> Result<HashSet<PathBuf>, StoreError> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    // A copy from before calls were recorded has none, and no column to ask.
    let sql = "SELECT EXISTS (SELECT 1 FROM pragma_table_info('attachments')
        WHERE name = 'recorded')";
    if !connection.query_row(sql, [], |row| row.get::<_, bool>(0))? {
        return Ok(HashSet::new());
    }
    let sql = "SELECT '', conversation_id, id || '.' || extension FROM attachments
        WHERE recorded IS NOT NULL
        UNION ALL SELECT ?1, f.conversation_id, f.file_id || '.' || f.extension FROM bin_files f
        JOIN bin_rows r ON r.entry = f.entry AND r.tbl = 'attachments'
            AND r.old ->> 'id' = f.file_id
        WHERE r.old ->> 'recorded' IS NOT NULL";
    Ok(paths(&connection, sql)?.into_iter().collect())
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
    let _turn = write_copy(database, files, folder, at, "")?;
    prune(folder)
}

/// The copy of what is there before going back. None goes to make room for it: one of the old
/// ones may be the one being gone back to.
pub(crate) fn back_up_before(
    database: &Path,
    files: &Path,
    folder: &Path,
    at: i64,
) -> Result<(), StoreError> {
    write_copy(database, files, folder, at, BEFORE).map(drop)
}

/// Drops the oldest copies.
pub(crate) fn prune(folder: &Path) -> Result<(), StoreError> {
    let kept = backups(folder)?;
    for old in kept.iter().take(kept.len().saturating_sub(KEPT)) {
        remove(&old.path)?;
        remove_folder(&files_beside(&old.path))?;
    }
    Ok(())
}

/// Writes a copy and returns the turn of the folder, held while the caller still works in it.
fn write_copy(
    database: &Path,
    files: &Path,
    folder: &Path,
    at: i64,
    mark: &str,
) -> Result<impl Sized, StoreError> {
    create_private_folder(folder)?;
    // One at a time, whoever makes it: another waits for its turn.
    let turn = lock_folder(folder)?;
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
        let finished = folder.join(format!("{PREFIX}{stamp}{mark}{SUFFIX}"));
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
    Ok(turn)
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

/// The attachments a database knows of, as `conversation/file`, those in its bin included.
pub(crate) fn attached_files(connection: &Connection) -> rusqlite::Result<Vec<PathBuf>> {
    let sql = "SELECT '', conversation_id, id || '.' || extension FROM attachments
        UNION ALL SELECT ?1, conversation_id, file_id || '.' || extension FROM bin_files";
    paths(connection, sql)
}

/// What `sql` selects as the folder of the bin or none, the conversation and the file name.
fn paths(connection: &Connection, sql: &str) -> rusqlite::Result<Vec<PathBuf>> {
    let mut query = connection.prepare(sql)?;
    let files = query.query_map([BIN_FILES], |row| {
        let folder = PathBuf::from(row.get::<_, String>(0)?);
        Ok(folder
            .join(row.get::<_, String>(1)?)
            .join(row.get::<_, String>(2)?))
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
    let alone = recordings(database)?;
    for backup in backups(folder)?.iter().rev() {
        bring_back(&files_beside(&backup.path), files, &alone)?;
    }
    Ok(())
}

pub(crate) fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    fn said(database: &Path) -> Result<Vec<String>> {
        let connection = Connection::open(database)?;
        let mut query = connection.prepare("SELECT text FROM said ORDER BY rowid")?;
        let said = query.query_map([], |row| row.get(0))?;
        Ok(said.collect::<rusqlite::Result<_>>()?)
    }

    /// A database as a server that was cut leaves it: what was last said only in the log.
    fn cut(folder: &Path, database: &Path) -> Result<()> {
        let live = folder.join("live.db");
        let connection = Connection::open(&live)?;
        connection.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;
             CREATE TABLE said (text TEXT); INSERT INTO said VALUES ('old')",
        )?;
        for companion in ["", "-wal"] {
            fs::copy(
                with_suffix(&live, companion),
                with_suffix(database, companion),
            )?;
        }
        Ok(())
    }

    #[test]
    fn a_fall_at_any_step_of_putting_a_copy_back_leaves_a_whole_database() -> Result<()> {
        for falls_at in 1..10 {
            let folder = tempfile::tempdir()?;
            let root = folder.path();
            let database = root.join("anarchy.db");
            let incoming = root.join("incoming.db");
            let aside = root.join("aside.db");
            cut(root, &database)?;
            Connection::open(&incoming)?
                .execute_batch("CREATE TABLE said (text TEXT); INSERT INTO said VALUES ('new')")?;

            let mut left = falls_at;
            let done = swap(&database, &incoming, Some(&aside), || {
                left -= 1;
                match left {
                    0 => Err(io::Error::other("fell")),
                    _ => Ok(()),
                }
            });

            let found = said(&database).with_context(|| format!("fell at {falls_at}"))?;
            ensure!(
                found == ["old"] || found == ["new"],
                "{falls_at}: {found:?}"
            );
            if done.is_ok() {
                ensure!(found == ["new"] && said(&aside)? == ["old"]);
                return Ok(());
            }
        }
        anyhow::bail!("it never got to the end")
    }
}
