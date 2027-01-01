//! A `.zip`.

use std::{
    fs::File,
    io::{self, Read as _},
    path::PathBuf,
};

use zip::ZipArchive;

use super::{Kind, Visit};

const LONGEST_TARGET: u64 = 4096;

pub(super) fn walk(file: File, visit: Visit<'_>) -> io::Result<()> {
    let mut archive = ZipArchive::new(file).map_err(io::Error::other)?;
    for at in 0..archive.len() {
        let mut entry = archive.by_index(at).map_err(io::Error::other)?;
        let path = PathBuf::from(&*entry.name().map_err(io::Error::other)?);
        let kind = if entry.is_dir() {
            Kind::Folder
        } else if entry.is_symlink() {
            // A link of a zip is a file whose content is what it names.
            let mut target = String::new();
            (&mut entry)
                .take(LONGEST_TARGET)
                .read_to_string(&mut target)?;
            Kind::Link(PathBuf::from(target))
        } else if entry.is_file() {
            Kind::File {
                runs: entry.unix_mode().is_some_and(|mode| mode & 0o111 != 0),
            }
        } else {
            Kind::Other
        };
        if visit(&path, kind, &mut entry)?.is_break() {
            break;
        }
    }
    Ok(())
}
