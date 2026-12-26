//! A copy taken out by hand and brought back: the `.tar.gz` of a backup, locked with a password
//! when the person wants it.
//!
//! A locked one begins with a mark, a salt, the rounds of work and what tells the key from
//! another, so that a wrong password is told from a changed file. The password is kept nowhere.

use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use serde::Serialize;

use super::{
    pack,
    seal::{CopyKey, Opener, Sealer},
};

const MARK: &[u8; 8] = b"ANBPASS1";
/// How a `.tar.gz` begins.
const GZIP: [u8; 2] = [0x1f, 0x8b];
const SALT: usize = 16;
const CHECK: usize = 32;
/// Rounds of PBKDF2 a new file takes.
const ROUNDS: NonZeroU32 = match NonZeroU32::new(600_000) {
    Some(rounds) => rounds,
    None => NonZeroU32::MIN,
};
/// The most a file may ask for, so that one made to stall does not.
const MOST_ROUNDS: u32 = 5_000_000;

/// Why a file brought does not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Shut {
    NeedsPassword,
    WrongPassword,
    /// Changed, cut short or not whole.
    Damaged,
    NotACopy,
    /// Made by a version newer than this one.
    Newer,
}

/// Writes the copy whose database is `database` into `into`, locked when there is a password.
pub(crate) fn write(database: &Path, password: Option<&str>, into: impl Write) -> io::Result<()> {
    let mut into = BufWriter::new(into);
    let Some(password) = password else {
        return pack::archive(database, into)?.flush();
    };
    let mut salt = [0; SALT];
    getrandom::fill(&mut salt).map_err(io::Error::other)?;
    let key = CopyKey::from_password(password, &salt, ROUNDS);
    into.write_all(MARK)?;
    into.write_all(&salt)?;
    into.write_all(&ROUNDS.get().to_le_bytes())?;
    into.write_all(&key.check()?)?;
    pack::archive(database, Sealer::new(into, &key)?)?
        .finish()?
        .flush()
}

/// Opens the file into `folder`, shaped as a backup, and returns its database, or why it stays
/// shut.
pub(crate) fn open(
    file: &Path,
    password: Option<&str>,
    folder: &Path,
) -> io::Result<Result<PathBuf, Shut>> {
    let mut from = BufReader::new(File::open(file)?);
    let mut mark = [0; MARK.len()];
    if !filled(&mut from, &mut mark)? {
        return Ok(Err(Shut::NotACopy));
    }
    let extracted = if mark.starts_with(&GZIP) {
        pack::extract(mark.as_slice().chain(from), folder)
    } else if mark == *MARK {
        let Some(password) = password else {
            return Ok(Err(Shut::NeedsPassword));
        };
        let mut salt = [0; SALT];
        let mut rounds = [0; 4];
        let mut check = [0; CHECK];
        if !(filled(&mut from, &mut salt)?
            && filled(&mut from, &mut rounds)?
            && filled(&mut from, &mut check)?)
        {
            return Ok(Err(Shut::Damaged));
        }
        let rounds = NonZeroU32::new(u32::from_le_bytes(rounds));
        let Some(rounds) = rounds.filter(|rounds| rounds.get() <= MOST_ROUNDS) else {
            return Ok(Err(Shut::Damaged));
        };
        let key = CopyKey::from_password(password, &salt, rounds);
        if key.check()? != check {
            return Ok(Err(Shut::WrongPassword));
        }
        Opener::new(from, &key).and_then(|opener| pack::extract(opener, folder))
    } else {
        return Ok(Err(Shut::NotACopy));
    };
    match extracted {
        Ok(database) if database.is_file() => Ok(Ok(database)),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::StorageFull | io::ErrorKind::PermissionDenied
            ) =>
        {
            Err(error)
        }
        _ => Ok(Err(Shut::Damaged)),
    }
}

/// Fills `into`, or says the file ends before.
fn filled(from: &mut impl Read, into: &mut [u8]) -> io::Result<bool> {
    match from.read_exact(into) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use anarchy_store::Store;
    use anyhow::{Result, ensure};
    use zeroize::Zeroizing;

    use super::*;
    use crate::DATABASE;

    #[test]
    fn a_locked_copy_opens_with_its_password_only_and_tells_a_change() -> Result<()> {
        let root = tempfile::tempdir()?;
        let database = root.path().join("anarchy-1.db");
        fs::write(&database, b"data")?;
        let file = root.path().join("carried");
        let into = root.path().join("opened");

        write(&database, Some("a word kept"), File::create(&file)?)?;

        ensure!(open(&file, None, &into)? == Err(Shut::NeedsPassword));
        ensure!(open(&file, Some("another"), &into)? == Err(Shut::WrongPassword));
        let opened = open(&file, Some("a word kept"), &into)?;
        ensure!(opened.is_ok_and(|database| fs::read(database).is_ok_and(|data| data == b"data")));

        let mut bytes = fs::read(&file)?;
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        fs::write(&file, &bytes)?;
        ensure!(open(&file, Some("a word kept"), &into)? == Err(Shut::Damaged));
        bytes.truncate(last / 2);
        fs::write(&file, bytes)?;
        ensure!(open(&file, Some("a word kept"), &into)? == Err(Shut::Damaged));
        fs::write(&file, b"something else entirely")?;
        ensure!(open(&file, None, &into)? == Err(Shut::NotACopy));
        Ok(())
    }

    #[test]
    fn an_unlocked_copy_comes_back() -> Result<()> {
        let root = tempfile::tempdir()?;
        let database = root.path().join("anarchy-1.db");
        fs::write(&database, b"data")?;
        let file = root.path().join("carried");

        write(&database, None, File::create(&file)?)?;

        let opened = open(&file, None, &root.path().join("opened"))?;
        ensure!(opened.is_ok_and(|database| fs::read(database).is_ok_and(|data| data == b"data")));
        Ok(())
    }

    #[test]
    fn a_locked_copy_is_restored_with_its_password() -> Result<()> {
        let root = tempfile::tempdir()?;
        let database = root.path().join("anarchy-1.db");
        Store::open(&database)?.close();
        let file = root.path().join("carried");
        write(&database, Some(" a word kept"), File::create(&file)?)?;
        let data = root.path().join("data");
        let put_back = |password: &str| {
            let password = Zeroizing::new(password.to_owned());
            crate::restore_taken_out(&data, None, &file, || Ok(password))
        };

        ensure!(put_back("a word kept").is_err());
        ensure!(!data.join(DATABASE).exists());
        put_back(" a word kept")?;

        ensure!(data.join(DATABASE).is_file());
        ensure!(!data.join("restoring-copy").exists());
        Ok(())
    }
}
