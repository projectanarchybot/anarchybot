//! Keeps values encrypted in the database, with a key of their own in the data folder.
//!
//! What this protects: a copy of the database, such as a backup, says nothing without the key
//! file. What it cannot protect on a machine of one's own: an agent that runs commands runs as
//! the same user as the server, so it can read the key file and the database, and the memory and
//! environment of the processes of that user.

use std::{
    fmt::{self, Write as _},
    fs,
    io::{self, Write},
    path::Path,
};

use anarchy_platform::files;
use anarchy_store::Sealed;
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use serde::{Deserialize, Deserializer};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::CoreError;

const KEY_BYTES: usize = 32;
/// Shorter values show nothing: what is left unseen would be too little.
const SHORTEST_WITH_TAIL: usize = 12;
const TAIL: usize = 4;
const RANDOM_BYTES: usize = 32;

/// A value nobody should see. Wiped from memory when dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// A new one for an address or a sign-in, in hexadecimal.
    pub(crate) fn random() -> Result<Self, CoreError> {
        let mut bytes = [0; RANDOM_BYTES];
        getrandom::fill(&mut bytes).map_err(|_| CoreError::Crypto)?;
        Ok(Self::new(hex(&bytes)))
    }

    #[must_use]
    pub fn new(value: String) -> Self {
        Self(Zeroizing::new(value))
    }

    /// The value itself, only for who is going to use it.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// What may be shown to tell it from another: its end, or nothing when it is short.
    #[must_use]
    pub fn tail(&self) -> String {
        let length = self.0.chars().count();
        if length < SHORTEST_WITH_TAIL {
            return String::new();
        }
        self.0.chars().skip(length - TAIL).collect()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::new)
    }
}

/// Seals and opens values. Each one is bound to its id, so that one can never pass for another.
pub struct Vault(XChaCha20Poly1305);

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Vault")
    }
}

impl Vault {
    /// Reads the key at `path`, making it at the first use.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or written, or does not hold a key.
    pub fn open(path: &Path) -> io::Result<Self> {
        let key = match fs::read(path) {
            Ok(key) => Zeroizing::new(key),
            Err(error) if error.kind() == io::ErrorKind::NotFound => new_key(path)?,
            Err(error) => return Err(error),
        };
        XChaCha20Poly1305::new_from_slice(&key)
            .map(Self)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the vault key is damaged"))
    }

    pub(crate) fn seal(&self, id: &str, secret: &Secret) -> Result<Sealed, CoreError> {
        let mut nonce = XNonce::default();
        getrandom::fill(&mut nonce).map_err(|_| CoreError::Crypto)?;
        let value = self
            .0
            .encrypt(&nonce, payload(id, secret.expose().as_bytes()))
            .map_err(|_| CoreError::Crypto)?;
        Ok(Sealed {
            nonce: nonce.to_vec(),
            value,
            tail: secret.tail(),
        })
    }

    pub(crate) fn unseal(&self, id: &str, sealed: &Sealed) -> Result<Secret, CoreError> {
        let nonce = XNonce::try_from(sealed.nonce.as_slice()).map_err(|_| CoreError::Crypto)?;
        let value = self
            .0
            .decrypt(&nonce, payload(id, &sealed.value))
            .map_err(|_| CoreError::Crypto)?;
        String::from_utf8(value)
            .map(Secret::new)
            .map_err(|_| CoreError::Crypto)
    }
}

/// Bytes as hexadecimal, two digits each.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        // Writing to a string cannot fail.
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// What is kept of a token of a link: enough to know it, not to write it again.
pub(crate) fn digest(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

pub(crate) fn from_hex(text: &str) -> Option<Vec<u8>> {
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    let digit = |byte: u8| char::from(byte).to_digit(16);
    pairs
        .iter()
        .map(|[high, low]| u8::try_from(digit(*high)? * 16 + digit(*low)?).ok())
        .collect::<Option<_>>()
        .filter(|_| rest.is_empty())
}

fn payload<'a>(id: &'a str, msg: &'a [u8]) -> Payload<'a, 'a> {
    Payload {
        msg,
        aad: id.as_bytes(),
    }
}

fn new_key(path: &Path) -> io::Result<Zeroizing<Vec<u8>>> {
    let mut key = Zeroizing::new(vec![0; KEY_BYTES]);
    getrandom::fill(&mut key).map_err(io::Error::other)?;
    let mut file = files::private_options()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(&key)?;
    file.sync_all()?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn what_is_sealed_opens_only_with_the_same_key_and_id() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("vault.key");
        let secret = Secret::new("sk-very-secret-value".to_owned());

        let sealed = Vault::open(&path)?.seal("one", &secret)?;
        let again = Vault::open(&path)?;

        assert_eq!(again.unseal("one", &sealed)?, secret);
        assert!(again.unseal("two", &sealed).is_err());
        assert_ne!(again.seal("one", &secret)?.nonce, sealed.nonce);
        let other = Vault::open(&folder.path().join("other.key"))?;
        assert!(other.unseal("one", &sealed).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            let mode = fs::metadata(&path)?.permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        Ok(())
    }

    #[test]
    fn a_damaged_key_is_refused() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("vault.key");
        fs::write(&path, "short")?;

        assert!(Vault::open(&path).is_err());
        Ok(())
    }

    #[test]
    fn a_secret_shows_only_the_end_of_a_long_one() {
        let long = Secret::new("abcdefgh1234".to_owned());
        let short = Secret::new("abcdefg1234".to_owned());

        assert_eq!(long.tail(), "1234");
        assert_eq!(short.tail(), "");
        assert_eq!(format!("{long:?}"), "Secret(..)");
    }
}
