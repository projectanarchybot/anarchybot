//! A backup as one locked file, and back: the database and its attachments in a `.tar.gz`,
//! read and written as they go.

use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Component, Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use anarchy_platform::files::create_private_folder;
use anarchy_store::{BIN_FILES, files_under};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use tar::{Archive, Builder, EntryType};

use super::seal::{CopyKey, Opener, Sealer};

/// What the database of a copy is called inside it.
const DATABASE: &str = "anarchy.db";
/// What the folder of the attachments is called inside it.
const ATTACHMENTS: &str = "files";

/// Writes the backup whose database is `database` into `into`, locked with `key`.
pub(super) fn pack(database: &Path, key: &CopyKey, into: &Path) -> io::Result<()> {
    // A name of its own: a send left halfway may still be writing one.
    let unfinished = into.with_extension(uuid::Uuid::new_v4().simple().to_string());
    let sealer = Sealer::new(BufWriter::new(File::create(&unfinished)?), key)?;
    let written = archive(database, sealer)?.finish()?;
    written.into_inner()?.sync_all()?;
    fs::rename(unfinished, into)
}

/// Writes the backup whose database is `database` as a `.tar.gz`, and returns where to, which is
/// not finished by it.
pub(super) fn archive<W: Write>(database: &Path, into: W) -> io::Result<W> {
    let mut tar = Builder::new(GzEncoder::new(into, Compression::fast()));
    tar.append_path_with_name(database, DATABASE)?;
    // Beside the database, as a backup keeps them: a folder for each conversation.
    let attached = database.with_extension("files");
    for file in files_under(&attached)? {
        tar.append_path_with_name(attached.join(&file), Path::new(ATTACHMENTS).join(&file))?;
    }
    tar.into_inner()?.finish()
}

/// What a folder holds, which is nothing when there is none.
pub(super) fn inside(folder: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read_dir(folder) {
        Ok(entries) => entries.map(|entry| Ok(entry?.path())).collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Opens a locked copy into `folder`, shaped as a backup, and returns its database.
pub(super) fn unpack(locked: &Path, key: &CopyKey, folder: &Path) -> io::Result<PathBuf> {
    extract(
        Opener::new(BufReader::new(File::open(locked)?), key)?,
        folder,
    )
}

/// Puts into `folder`, shaped as a backup, what [`archive`] wrote, and returns its database, last
/// written when it was copied.
pub(super) fn extract(from: impl Read, folder: &Path) -> io::Result<PathBuf> {
    let mut archive = Archive::new(GzDecoder::new(from));
    create_private_folder(folder)?;
    let database = folder.join(DATABASE);
    let attached = database.with_extension("files");
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        // Nothing but plain files at the places a backup has them.
        let plain = entry.header().entry_type() == EntryType::Regular
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_)));
        let target = match path.strip_prefix(ATTACHMENTS) {
            _ if !plain => None,
            Ok(below) if backed_up(below) => Some(attached.join(below)),
            _ if path == Path::new(DATABASE) => Some(database.clone()),
            _ => None,
        };
        let target = target.ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "the copy holds something else")
        })?;
        if let Some(parent) = target.parent() {
            create_private_folder(parent)?;
        }
        let made = UNIX_EPOCH + Duration::from_secs(entry.header().mtime()?);
        let mut file = File::create(target)?;
        io::copy(&mut entry, &mut file)?;
        file.set_modified(made)?;
    }
    // Up to the end, so that a copy cut short is not taken for a whole one.
    io::copy(&mut archive.into_inner(), &mut io::sink())?;
    Ok(database)
}

/// Whether a backup has a file at this place: in a folder of a conversation, or in the same of
/// the bin.
fn backed_up(below: &Path) -> bool {
    let below = below.strip_prefix(BIN_FILES).unwrap_or(below);
    below.components().count() == 2
}

#[cfg(test)]
mod tests {
    use anyhow::Context as _;

    use super::*;

    #[test]
    fn comes_back_as_it_went() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        let database = root.path().join("anarchy-1.db");
        fs::write(&database, b"data")?;
        let conversation = root.path().join("anarchy-1.files").join("c");
        fs::create_dir_all(&conversation)?;
        fs::write(conversation.join("a.txt"), b"attached")?;
        let key = CopyKey::read(&CopyKey::new_text()?).context("a key")?;
        let locked = root.path().join("locked");

        pack(&database, &key, &locked)?;
        let back = unpack(&locked, &key, &root.path().join("back"))?;

        assert_eq!(fs::read(&back)?, b"data");
        let attached = back.with_extension("files").join("c").join("a.txt");
        assert_eq!(fs::read(attached)?, b"attached");
        Ok(())
    }
}
