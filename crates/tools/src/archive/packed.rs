//! A `.tar.gz`.

use std::{fs::File, io};

use flate2::read::GzDecoder;
use tar::EntryType;

use super::{Kind, Visit};

pub(super) fn walk(file: File, visit: Visit<'_>) -> io::Result<()> {
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let header = entry.header();
        let kind = match header.entry_type() {
            EntryType::Regular | EntryType::Continuous => Kind::File {
                runs: header.mode()? & 0o111 != 0,
            },
            EntryType::Directory => Kind::Folder,
            EntryType::Symlink => match entry.link_name()? {
                Some(target) => Kind::Link(target.into_owned()),
                None => Kind::Other,
            },
            EntryType::XGlobalHeader => Kind::Note,
            _ => Kind::Other,
        };
        let path = entry.path()?.into_owned();
        if visit(&path, kind, &mut entry)?.is_break() {
            break;
        }
    }
    Ok(())
}
