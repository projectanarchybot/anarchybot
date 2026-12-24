//! A `.zip` a person sends: what is in it, and one file of it read. Nothing is unpacked beside
//! other files, and what is declared of sizes is believed only up to the bounds.

use std::{
    fs::File,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
};

use zip::{ZipArchive, read::ZipFile};

use super::inside;

/// Entries an archive may have to be opened at all.
const MOST_FILES: usize = 2_000;
/// Bytes all of it may take once opened.
const MOST_OPENED: u64 = 200 * 1024 * 1024;
/// Bytes one file of it may take to be read: what a file sent by itself may weigh.
pub const LARGEST_ENTRY: u64 = 25 * 1024 * 1024;
/// A file past this many bytes is refused when it grew more than [`MOST_RATIO`] times.
const RATIO_FROM: u64 = 1024 * 1024;
const MOST_RATIO: u64 = 200;
/// Archives inside an archive are only listed.
const ARCHIVES: [&str; 6] = ["zip", "rar", "7z", "tar", "gz", "tgz"];

/// Why an archive, or a file of it, is not opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("the archive has too many files")]
    TooMany,
    #[error("opened, the archive would be too large")]
    TooLarge,
    #[error("the archive grows far too much when opened, as a bomb does")]
    Bomb,
    #[error("the file is locked by a password")]
    Locked,
    #[error("an archive inside another is only listed")]
    Archive,
    #[error("a link or a name that leads elsewhere is not opened")]
    Elsewhere,
}

impl From<Refusal> for io::Error {
    fn from(refusal: Refusal) -> Self {
        Self::new(io::ErrorKind::InvalidData, refusal)
    }
}

/// What an entry is to whoever reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    /// Locked by a password.
    Locked,
    /// An archive inside this one.
    Archive,
    /// A link, or a name that would be outside the archive.
    Elsewhere,
}

/// One file of an archive, as it is listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// As it is written in the archive.
    pub name: String,
    /// As it says it takes once opened.
    pub bytes: u64,
    pub kind: EntryKind,
}

type Opened = ZipArchive<BufReader<File>>;

fn open(archive: &Path) -> io::Result<Opened> {
    let file = BufReader::new(File::open(archive)?);
    let opened = ZipArchive::new(file).map_err(io::Error::other)?;
    if opened.len() > MOST_FILES {
        return Err(Refusal::TooMany.into());
    }
    Ok(opened)
}

/// The kind of an entry, from what is said of it without opening it.
fn kind_of<R: Read>(entry: &ZipFile<'_, R>, name: &str) -> EntryKind {
    let path = PathBuf::from(name);
    if entry.is_symlink() || inside(&path).is_err() {
        EntryKind::Elsewhere
    } else if entry.encrypted() {
        EntryKind::Locked
    } else if path.extension().is_some_and(|extension| {
        ARCHIVES
            .iter()
            .any(|one| extension.eq_ignore_ascii_case(one))
    }) {
        EntryKind::Archive
    } else {
        EntryKind::File
    }
}

/// The files of a `.zip`, in the order it holds them. Folders are not files.
///
/// # Errors
///
/// Fails when the archive cannot be read, or is past a bound, which a [`Refusal`] inside says.
pub fn contents(archive: &Path) -> io::Result<Vec<Entry>> {
    Ok(listed(&mut open(archive)?)?
        .into_iter()
        .map(|(_, entry)| entry)
        .collect())
}

/// Each file with its place in the archive, which has passed the bounds of the whole.
fn listed(opened: &mut Opened) -> io::Result<Vec<(usize, Entry)>> {
    let mut entries = Vec::with_capacity(opened.len());
    let mut total: u64 = 0;
    for at in 0..opened.len() {
        let entry = opened.by_index_raw(at).map_err(io::Error::other)?;
        if entry.is_dir() {
            continue;
        }
        let bytes = entry.size();
        total = total.saturating_add(bytes);
        if total > MOST_OPENED {
            return Err(Refusal::TooLarge.into());
        }
        if bytes > RATIO_FROM && bytes / MOST_RATIO > entry.compressed_size() {
            return Err(Refusal::Bomb.into());
        }
        let name = String::from(entry.name().map_err(io::Error::other)?);
        let kind = kind_of(&entry, &name);
        entries.push((at, Entry { name, bytes, kind }));
    }
    Ok(entries)
}

/// The bytes of one file of a `.zip`, by its name as [`contents`] gives it.
///
/// # Errors
///
/// Fails when there is no such file, it may not be read, or it is past a bound.
pub fn read(archive: &Path, name: &str) -> io::Result<Vec<u8>> {
    let mut opened = open(archive)?;
    let found = listed(&mut opened)?;
    let (at, entry) = found
        .into_iter()
        .find(|(_, entry)| entry.name == name)
        .ok_or(io::ErrorKind::NotFound)?;
    match entry.kind {
        EntryKind::Locked => return Err(Refusal::Locked.into()),
        EntryKind::Archive => return Err(Refusal::Archive.into()),
        EntryKind::Elsewhere => return Err(Refusal::Elsewhere.into()),
        EntryKind::File => {}
    }
    if entry.bytes > LARGEST_ENTRY {
        return Err(Refusal::TooLarge.into());
    }
    let file = opened.by_index(at).map_err(io::Error::other)?;
    let mut bytes = Vec::new();
    // What it says of its size may be a lie: no more than what it said is taken.
    file.take(entry.bytes + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > entry.bytes {
        return Err(Refusal::Bomb.into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
