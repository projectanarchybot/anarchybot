//! Copies of the changes of the database, between two copies of it, so that it can go back to an
//! exact moment.
//!
//! A moment begins with a copy of the database page by page, and each save after it adds the pages
//! it changed, with the time it was made: what `SQLite` wrote in its write-ahead log. Going back
//! writes those pages over the copy, up to the moment asked for.

use std::{
    ffi::c_int,
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anarchy_platform::files::{create_private_folder, private_options};
use rusqlite::{Connection, backup::Backup, backup::StepResult, hooks::Wal};

use crate::{
    StoreError,
    backup::{remove, with_suffix},
    files::entries,
};

const MOMENTS: &str = "moments";
const PREFIX: &str = "moment-";
/// The copy a moment begins with.
const BASE: &str = ".db";
/// What was saved after it.
const LOG: &str = ".log";
/// How far back it can be gone.
const KEPT_FOR: i64 = 7 * 24 * 60 * 60 * 1000;
/// The longest a save waits before it is made to reach the disk, so that a machine that dies
/// loses less than a minute.
const SYNC_AFTER: Duration = Duration::from_secs(30);
/// The most that all moments take. The oldest goes first.
const MOST: u64 = 2 * 1024 * 1024 * 1024;
/// A log longer than this begins another moment.
const LONGEST: u64 = 512 * 1024 * 1024;
/// Frames of the write-ahead log after which it is written back, as `SQLite` does by itself.
const CHECKPOINT_AT: usize = 1000;
/// Before another try, when a moment could not be written.
const REST: i64 = 60 * 60 * 1000;

/// A record summed with CRC-32, which the processor does many bytes at a time.
const MAGIC: [u8; 4] = *b"MOM2";
/// One written before, summed byte by byte. It is still gone back to.
const OLD_MAGIC: [u8; 4] = *b"MOM1";
/// Room kept from one save to the next, so that a common one asks for none.
const ROOM: usize = 1024 * 1024;
const WAL_HEADER: usize = 32;
const FRAME_HEADER: usize = 24;

/// What the thread that writes keeps to copy what it saves.
pub(crate) struct Keeping {
    folder: PathBuf,
    database: PathBuf,
    /// Frames of the write-ahead log, told by `SQLite` after each save.
    frames: Arc<AtomicUsize>,
    /// Which write-ahead log the copied frames are of, and how many were.
    salt: [u8; 8],
    copied: usize,
    log: Option<Log>,
    failed_at: Option<i64>,
    /// Since when something saved may not have reached the disk.
    unsynced: Option<Instant>,
    /// The write-ahead log, open while the connection that writes it is.
    wal: Option<File>,
    /// What was read of it, and the record made of that.
    read: Vec<u8>,
    record: Vec<u8>,
}

struct Log {
    file: File,
    bytes: u64,
}

impl Keeping {
    /// Takes the place of the checkpoints `SQLite` makes by itself, which would take away what was
    /// not copied yet.
    pub(crate) fn start(connection: &mut Connection, folder: PathBuf) -> Result<Self, StoreError> {
        let database = connection
            .path()
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::other("the database has no file"))?;
        let frames = Arc::new(AtomicUsize::new(0));
        let told = Arc::clone(&frames);
        connection.wal_hook(Some(move |_: &mut Wal, pages: c_int| {
            told.store(usize::try_from(pages).unwrap_or(0), Ordering::Relaxed);
            Ok(())
        }))?;
        Ok(Self {
            folder,
            database,
            frames,
            salt: [0; 8],
            copied: 0,
            log: None,
            failed_at: None,
            unsynced: None,
            wal: None,
            read: Vec::new(),
            record: Vec::new(),
        })
    }

    /// Begins another moment, with a copy of the database as it is.
    pub(crate) fn begin(&mut self, connection: &Connection) -> Result<(), StoreError> {
        self.log = None;
        // What keeps nothing is copied nowhere.
        if unkept(connection)? {
            return Ok(());
        }
        create_private_folder(&self.folder)?;
        let at = now();
        let base = self.folder.join(format!("{PREFIX}{at:013}{BASE}"));
        let unfinished = with_suffix(&base, ".unfinished");
        remove(&unfinished)?;
        drop(
            private_options()
                .write(true)
                .create_new(true)
                .open(&unfinished)?,
        );
        let copied = copy_pages(connection, &unfinished).and_then(|()| {
            let log = base.with_extension(&LOG[1..]);
            let file = private_options()
                .write(true)
                .create(true)
                .truncate(true)
                .open(log)?;
            fs::rename(&unfinished, &base)?;
            Ok(Log { file, bytes: 0 })
        });
        if copied.is_err() {
            remove(&unfinished)?;
        }
        self.log = Some(copied?);
        prune(&self.folder, at)?;
        Ok(())
    }

    /// How long until what was saved is due on the disk, while something is not there.
    pub(crate) fn sync_due_in(&self) -> Option<Duration> {
        let since = self.unsynced?;
        Some(SYNC_AFTER.saturating_sub(since.elapsed()))
    }

    /// Makes what was saved, and its copy, reach the disk.
    pub(crate) fn sync(&mut self) {
        self.unsynced = None;
        let log = self.log.as_ref().map(|log| &log.file);
        for file in self.wal.iter().chain(log) {
            if let Err(error) = file.sync_data() {
                tracing::warn!(%error, "could not make the last changes reach the disk");
            }
        }
    }

    /// Copies what the last save wrote. `at` is when that save began.
    pub(crate) fn follow(&mut self, connection: &Connection, at: i64) {
        self.unsynced.get_or_insert_with(Instant::now);
        if let Err(error) = self.copy(connection, at) {
            // A log with a hole would put the database back wrong: this moment ends here.
            self.log = None;
            self.failed_at = Some(at);
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not keep the changes"
            );
        }
        if self.frames.load(Ordering::Relaxed) >= CHECKPOINT_AT {
            let written = connection.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()));
            if let Err(error) = written {
                tracing::warn!(%error, "could not write the log back");
            }
        }
    }

    fn copy(&mut self, connection: &Connection, at: i64) -> Result<(), StoreError> {
        if unkept(connection)? {
            self.log = None;
            return Ok(());
        }
        let resting = self.failed_at.is_some_and(|failed| at - failed < REST);
        let Some(log) = &mut self.log else {
            // After what kept nothing went away, or a while after a failure.
            return if resting {
                Ok(())
            } else {
                self.begin(connection)
            };
        };
        let frames = self.frames.load(Ordering::Relaxed);
        let wal = match &mut self.wal {
            Some(wal) => wal,
            None => self
                .wal
                // To write too, or some systems do not let it be synced.
                .insert(
                    File::options()
                        .read(true)
                        .write(true)
                        .open(with_suffix(&self.database, "-wal"))?,
                ),
        };
        wal.rewind()?;
        let mut header = [0; WAL_HEADER];
        wal.read_exact(&mut header)?;
        let salt: [u8; 8] = field(&header, 16);
        if salt != self.salt {
            (self.salt, self.copied) = (salt, 0);
        }
        if frames <= self.copied {
            return Ok(());
        }
        let page = u32::from_be_bytes(field(&header, 8));
        let frame = FRAME_HEADER + page as usize;
        wal.seek(SeekFrom::Start((WAL_HEADER + self.copied * frame) as u64))?;
        let count = frames - self.copied;
        self.read.resize(count * frame, 0);
        wal.read_exact(&mut self.read)?;
        record(&mut self.record, at, page, &self.read)?;
        let kept = log.file.write_all(&self.record);
        if kept.is_err() {
            log.file.set_len(log.bytes)?;
        }
        kept?;
        log.bytes += self.record.len() as u64;
        self.copied = frames;
        for buffer in [&mut self.read, &mut self.record] {
            buffer.clear();
            buffer.shrink_to(ROOM);
        }
        if log.bytes > LONGEST {
            self.begin(connection)?;
        }
        Ok(())
    }
}

/// Whether a conversation that keeps nothing is open.
fn unkept(connection: &Connection) -> rusqlite::Result<bool> {
    connection
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM unkept)")?
        .query_row([], |row| row.get(0))
}

fn copy_pages(connection: &Connection, into: &Path) -> Result<(), StoreError> {
    let mut target = Connection::open(into)?;
    let backup = Backup::new(connection, &mut target)?;
    match backup.step(-1)? {
        StepResult::Done => Ok(()),
        _ => Err(io::Error::other("the database was busy while being copied").into()),
    }
}

/// One save as it is kept: when, the size the database had after it, its pages and a sum that
/// tells a record cut short.
fn record(record: &mut Vec<u8>, at: i64, page: u32, frames: &[u8]) -> Result<(), StoreError> {
    let frame = FRAME_HEADER + page as usize;
    let short = || io::Error::other("the write-ahead log is not as expected");
    let pages = frames.chunks_exact(frame);
    let count = u32::try_from(pages.len()).map_err(|_| short())?;
    // The last frame of a save says the size of the database after it.
    let size: [u8; 4] = field(pages.clone().next_back().ok_or_else(short)?, 4);
    record.clear();
    record.reserve(32 + frames.len());
    record.extend(MAGIC);
    record.extend(at.to_le_bytes());
    record.extend(page.to_le_bytes());
    record.extend(u32::from_be_bytes(size).to_le_bytes());
    record.extend(count.to_le_bytes());
    for one in pages {
        record.extend(u32::from_be_bytes(field(one, 0)).to_le_bytes());
        record.extend(&one[FRAME_HEADER..]);
    }
    record.extend(u64::from(crc32fast::hash(record)).to_le_bytes());
    Ok(())
}

/// FNV-1a, of a record written before.
fn old_sum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn field<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    let mut field = [0; N];
    field.copy_from_slice(&bytes[at..at + N]);
    field
}

/// The folder of the moments of the database whose copies are in `copies`: beside it, since that
/// one holds only copies.
#[must_use]
pub fn moments_folder(copies: &Path) -> PathBuf {
    copies.with_file_name(MOMENTS)
}

/// When each moment in `folder` began, the oldest first.
///
/// # Errors
///
/// Fails when the folder exists and cannot be read.
pub fn moments(folder: &Path) -> Result<Vec<i64>, StoreError> {
    let mut starts = Vec::new();
    for entry in entries(folder)? {
        let name = entry.file_name();
        let start = name.to_str().and_then(|name| {
            let start = name.strip_prefix(PREFIX)?.strip_suffix(BASE)?;
            start.parse::<i64>().ok()
        });
        starts.extend(start);
    }
    starts.sort_unstable();
    Ok(starts)
}

fn files_of(folder: &Path, start: i64) -> [PathBuf; 2] {
    [BASE, LOG].map(|kind| folder.join(format!("{PREFIX}{start:013}{kind}")))
}

/// Drops the moments that are too old, and the oldest while all take too much. The last stays.
fn prune(folder: &Path, at: i64) -> Result<(), StoreError> {
    let starts = moments(folder)?;
    let mut bytes = 0;
    let mut sizes = Vec::with_capacity(starts.len());
    for start in &starts {
        let size: u64 = files_of(folder, *start)
            .iter()
            .map(|file| fs::metadata(file).map_or(0, |found| found.len()))
            .sum();
        bytes += size;
        sizes.push(size);
    }
    // A moment covers what comes until the next one begins.
    for (index, next) in starts.iter().enumerate().skip(1) {
        if *next > at - KEPT_FOR && bytes <= MOST {
            break;
        }
        for file in files_of(folder, starts[index - 1]) {
            remove(&file)?;
        }
        bytes -= sizes[index - 1];
    }
    Ok(())
}

/// Writes into `into` the database as it was at `at`. `false` when no moment reaches that far.
///
/// # Errors
///
/// Fails when it cannot be written whole.
pub fn rebuild(folder: &Path, at: i64, into: &Path) -> Result<bool, StoreError> {
    let Some(start) = moments(folder)?.into_iter().rfind(|start| *start <= at) else {
        return Ok(false);
    };
    let [base, log] = files_of(folder, start);
    fs::copy(base, into)?;
    let mut database = private_options().write(true).open(into)?;
    let mut log = BufReader::new(File::open(log)?);
    while let Some(save) = next_save(&mut log)? {
        if save.at > at {
            break;
        }
        for (number, page) in save.pages() {
            database.seek(SeekFrom::Start(u64::from(number - 1) * page.len() as u64))?;
            database.write_all(page)?;
        }
        database.set_len(u64::from(save.size) * u64::from(save.page))?;
    }
    database.sync_all()?;
    Ok(true)
}

struct Save {
    at: i64,
    page: u32,
    size: u32,
    record: Vec<u8>,
}

impl Save {
    fn pages(&self) -> impl Iterator<Item = (u32, &[u8])> {
        let pages = &self.record[HEAD..self.record.len() - 8];
        pages
            .chunks_exact(4 + self.page as usize)
            .map(|one| (u32::from_le_bytes(field(one, 0)), &one[4..]))
    }
}

/// What a record says before its pages.
const HEAD: usize = 24;

/// The next whole record. A log cut short, by a full disk or the power, ends before the cut.
fn next_save(log: &mut impl Read) -> io::Result<Option<Save>> {
    let mut record = vec![0; HEAD];
    if !filled(log, &mut record)? {
        return Ok(None);
    }
    let summed: fn(&[u8]) -> u64 = match field(&record, 0) {
        MAGIC => |bytes| crc32fast::hash(bytes).into(),
        OLD_MAGIC => old_sum,
        _ => return Ok(None),
    };
    let at = i64::from_le_bytes(field(&record, 4));
    let page = u32::from_le_bytes(field(&record, 12));
    let size = u32::from_le_bytes(field(&record, 16));
    let count = u32::from_le_bytes(field(&record, 20));
    let length = (4 + u64::from(page)) * u64::from(count) + 8;
    if length > LONGEST {
        return Ok(None);
    }
    let Ok(length) = usize::try_from(length) else {
        return Ok(None);
    };
    record.resize(HEAD + length, 0);
    if !filled(log, &mut record[HEAD..])? {
        return Ok(None);
    }
    let end = record.len() - 8;
    let whole = summed(&record[..end]) == u64::from_le_bytes(field(&record, end));
    Ok(whole.then_some(Save {
        at,
        page,
        size,
        record,
    }))
}

/// Fills `into`, or says the file ends before.
///
/// # Errors
///
/// Fails when the file cannot be read.
pub fn filled(from: &mut impl Read, into: &mut [u8]) -> io::Result<bool> {
    match from.read_exact(into) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

/// The time now. A save is told by the time it began.
pub(crate) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let since = since.unwrap_or(Duration::ZERO);
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};
    use tempfile::TempDir;

    use super::*;

    /// A database whose saves are being kept, from the moment `began`.
    struct Kept {
        folder: TempDir,
        connection: Connection,
        keeping: Keeping,
        began: i64,
    }

    impl Kept {
        fn new() -> Result<Self> {
            let folder = tempfile::tempdir()?;
            let mut connection = Connection::open(folder.path().join("kept.db"))?;
            connection.execute_batch(
                "PRAGMA journal_mode = WAL; PRAGMA synchronous = OFF;
                 CREATE TABLE unkept (id TEXT); CREATE TABLE said (text TEXT)",
            )?;
            let mut keeping = Keeping::start(&mut connection, folder.path().join(MOMENTS))?;
            keeping.begin(&connection)?;
            let began = now();
            Ok(Self {
                folder,
                connection,
                keeping,
                began,
            })
        }

        /// Saves `text`, `after` milliseconds after the moment began.
        fn say(&mut self, after: i64, text: &str) -> Result<()> {
            self.connection
                .execute("INSERT INTO said VALUES (?1)", [text])?;
            self.keeping.follow(&self.connection, self.began + after);
            Ok(())
        }

        fn said_at(&self, after: i64) -> Result<Vec<String>> {
            let into = self.folder.path().join("then.db");
            let moments = self.folder.path().join(MOMENTS);
            ensure!(rebuild(&moments, self.began + after, &into)?);
            let then = Connection::open(into)?;
            let mut query = then.prepare("SELECT text FROM said ORDER BY rowid")?;
            let said = query.query_map([], |row| row.get(0))?;
            Ok(said.collect::<rusqlite::Result<_>>()?)
        }

        fn log(&self) -> Result<PathBuf> {
            let folder = self.folder.path().join(MOMENTS);
            let start = moments(&folder)?.pop().context("no moment")?;
            let [_, log] = files_of(&folder, start);
            Ok(log)
        }
    }

    #[test]
    fn it_goes_back_to_between_two_saves() -> Result<()> {
        let mut kept = Kept::new()?;
        kept.say(1000, "one")?;
        kept.say(3000, "two")?;

        ensure!(kept.said_at(2000)? == ["one"]);
        ensure!(kept.said_at(3000)? == ["one", "two"]);
        Ok(())
    }

    #[test]
    fn what_was_saved_is_due_on_the_disk_soon() -> Result<()> {
        let mut kept = Kept::new()?;
        ensure!(kept.keeping.sync_due_in().is_none());
        kept.say(1000, "one")?;

        ensure!(
            kept.keeping
                .sync_due_in()
                .is_some_and(|left| left <= SYNC_AFTER)
        );
        kept.keeping.sync();
        ensure!(kept.keeping.sync_due_in().is_none());
        Ok(())
    }

    #[test]
    fn a_save_cut_in_the_middle_is_left_out_whole() -> Result<()> {
        let mut kept = Kept::new()?;
        kept.say(1000, "one")?;
        kept.say(2000, "two")?;
        let log = private_options().write(true).open(kept.log()?)?;
        log.set_len(log.metadata()?.len() - 100)?;

        ensure!(kept.said_at(3000)? == ["one"]);
        Ok(())
    }

    #[test]
    fn what_was_summed_byte_by_byte_is_still_gone_back_to() -> Result<()> {
        let mut kept = Kept::new()?;
        kept.say(1000, "one")?;
        let path = kept.log()?;
        // The same record as it was written before.
        let mut record = fs::read(&path)?;
        let end = record.len() - 8;
        record[..4].copy_from_slice(&OLD_MAGIC);
        let sum = old_sum(&record[..end]).to_le_bytes();
        record[end..].copy_from_slice(&sum);
        fs::write(&path, record)?;

        ensure!(kept.said_at(1000)? == ["one"]);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_full_disk_ends_the_moment_before_what_did_not_fit() -> Result<()> {
        let mut kept = Kept::new()?;
        kept.say(1000, "one")?;
        let full = fs::OpenOptions::new().write(true).open("/dev/full")?;
        kept.keeping.log = Some(Log {
            file: full,
            bytes: 0,
        });
        kept.say(2000, "two")?;

        ensure!(kept.keeping.log.is_none());
        ensure!(kept.said_at(3000)? == ["one"]);
        Ok(())
    }

    #[test]
    fn saves_go_on_being_kept_after_the_log_is_written_back() -> Result<()> {
        let mut kept = Kept::new()?;
        let saves = CHECKPOINT_AT + 200;
        for number in 1..=saves {
            kept.say(1000, &number.to_string())?;
        }

        ensure!(kept.said_at(1000)?.len() == saves);
        Ok(())
    }
}
