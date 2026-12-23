//! The program as its makers pack it for this system: a `.tar.gz`.

use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

use flate2::read::GzDecoder;

/// Hands `take` the file called `name` inside `archive`, wherever it is in it.
pub(crate) fn entry(
    archive: &Path,
    name: &str,
    take: impl FnOnce(&mut dyn Read) -> io::Result<()>,
) -> io::Result<()> {
    let mut archive = tar::Archive::new(GzDecoder::new(File::open(archive)?));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let named = entry.path()?.file_name() == Some(name.as_ref());
        if named && entry.header().entry_type().is_file() {
            return take(&mut entry);
        }
    }
    Err(io::ErrorKind::NotFound.into())
}
