//! The program as its makers pack it for this system: a `.zip`.

use std::{fs::File, io, path::Path};

use zip::ZipArchive;

use super::Take;

/// Hands `take` the file called `name` inside `archive`, wherever it is in it.
pub(crate) fn entry(archive: &Path, name: &str, take: Take<'_>) -> io::Result<()> {
    let mut archive = ZipArchive::new(File::open(archive)?).map_err(io::Error::other)?;
    for at in 0..archive.len() {
        let mut entry = archive.by_index(at).map_err(io::Error::other)?;
        let inside = entry.name().map_err(io::Error::other)?;
        let named = Path::new(&*inside).file_name() == Some(name.as_ref());
        drop(inside);
        if named && entry.is_file() {
            return take(&mut entry);
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};

    use anyhow::{Result, ensure};
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;

    #[test]
    fn only_the_program_is_taken_out_wherever_it_is() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let packed = folder.path().join("a.zip");
        let mut zip = ZipWriter::new(File::create(&packed)?);
        for (name, content) in [("one/LICENSE", "no"), ("one/tool.exe", "yes")] {
            zip.start_file(name, SimpleFileOptions::default())?;
            zip.write_all(content.as_bytes())?;
        }
        zip.finish()?;

        let mut taken = String::new();
        entry(&packed, "tool.exe", &mut |entry| {
            entry.read_to_string(&mut taken).map(drop)
        })?;

        ensure!(taken == "yes");
        ensure!(entry(&packed, "other.exe", &mut |_| Ok(())).is_err());
        Ok(())
    }
}
