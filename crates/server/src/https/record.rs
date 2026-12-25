//! The public keys of every certificate asked for. What the public records show of the name with
//! another key was asked for by someone else.

use std::{collections::HashSet, fs, io::ErrorKind, path::Path};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

use super::certificate::keep;
use crate::access::hex;

/// Inside the folder of the record, one key to a line.
const KEYS: &str = "keys";

/// The digest of a public key as a certificate holds it (SubjectPublicKeyInfo), in hexadecimal,
/// which is how the public records name it.
pub(super) fn digest(public_key: &[u8]) -> String {
    hex(&Sha256::digest(public_key))
}

/// Writes down the key of a certificate, to be there before the certificate is anywhere.
pub(super) fn add(folder: &Path, public_key: &[u8]) -> Result<()> {
    let mut keys = read(folder)?;
    if !keys.insert(digest(public_key)) {
        return Ok(());
    }
    let text: String = keys
        .into_iter()
        .flat_map(|key| [key, "\n".into()])
        .collect();
    keep(folder, KEYS, text.as_bytes()).context("could not write down the key of a certificate")
}

/// The digests of every key written down. None when nothing was yet.
pub(crate) fn read(folder: &Path) -> Result<HashSet<String>> {
    match fs::read_to_string(folder.join(KEYS)) {
        Ok(text) => Ok(text.lines().map(str::to_owned).collect()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(HashSet::new()),
        Err(error) => Err(error).context("could not read the keys of the certificates"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_written_down_stays_and_is_written_once() -> Result<()> {
        let folder = tempfile::tempdir()?;
        assert!(read(folder.path())?.is_empty());

        for key in [&b"one"[..], b"two", b"one"] {
            add(folder.path(), key)?;
        }

        let kept = read(folder.path())?;
        assert_eq!(
            kept,
            HashSet::from([digest(b"one"), digest(b"two")]),
            "{kept:?}"
        );
        let written = fs::read_to_string(folder.path().join(KEYS))?;
        assert_eq!(written.lines().count(), 2);
        Ok(())
    }
}
