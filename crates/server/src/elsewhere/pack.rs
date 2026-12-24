//! A backup as one locked file, and back: the database and its attachments in a `.tar.gz`,
//! read and written as they go.

use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter},
    path::{Component, Path, PathBuf},
};

use anarchy_platform::files::create_private_folder;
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
    let mut tar = Builder::new(GzEncoder::new(sealer, Compression::fast()));
    tar.append_path_with_name(database, DATABASE)?;
    // Beside the database, as a backup keeps them: a folder for each conversation.
    let attached = database.with_extension("files");
    for conversation in inside(&attached)? {
        for file in inside(&conversation)? {
            let below = file.strip_prefix(&attached).map_err(io::Error::other)?;
            tar.append_path_with_name(&file, Path::new(ATTACHMENTS).join(below))?;
        }
    }
    let written = tar.into_inner()?.finish()?.finish()?;
    written.into_inner()?.sync_all()?;
    fs::rename(unfinished, into)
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
    let opener = Opener::new(BufReader::new(File::open(locked)?), key)?;
    let mut archive = Archive::new(GzDecoder::new(opener));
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
            Ok(below) if below.components().count() == 2 => Some(attached.join(below)),
            _ if path == Path::new(DATABASE) => Some(database.clone()),
            _ => None,
        };
        let target = target.ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "the copy holds something else")
        })?;
        if let Some(parent) = target.parent() {
            create_private_folder(parent)?;
        }
        io::copy(&mut entry, &mut File::create(target)?)?;
    }
    // Up to the end, so that a copy cut short is not taken for a whole one.
    io::copy(&mut archive.into_inner(), &mut io::sink())?;
    Ok(database)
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
