//! The lock of a copy that leaves the server: a key of its own, which never goes with the copy,
//! and pieces sealed one by one, so that any size passes with little memory.
//!
//! A locked file is a mark, a salt and pieces. Each piece is sealed with a key made of the key of
//! the person and the salt, under its place in the file and whether it is the last, so that one
//! moved, missing or cut off at the end does not open.

use std::{
    io::{self, Read, Write},
    num::NonZeroU32,
};

use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce, aead::Aead};
use hmac::{Hmac, Mac};
use ring::pbkdf2;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::access;

const MARK: &[u8; 8] = b"ANBCOPY1";
const PIECE: usize = 64 * 1024;
/// What sealing adds to a piece.
const TAG: usize = 16;
const BYTES: usize = 32;
const SALT: usize = 16;
/// How many letters of the key are written together.
const GROUP: usize = 8;

/// The key copies are locked with.
pub(crate) struct CopyKey(Zeroizing<[u8; BYTES]>);

impl CopyKey {
    /// A new one, as the person keeps it.
    pub(crate) fn new_text() -> anyhow::Result<String> {
        let hex = access::random_hex::<BYTES>()?;
        let groups: Vec<&str> = hex
            .as_bytes()
            .chunks(GROUP)
            .filter_map(|group| std::str::from_utf8(group).ok())
            .collect();
        Ok(groups.join("-"))
    }

    /// From how it was written down: dashes and spaces do not count.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let letters: Vec<u8> = text
            .bytes()
            .filter(|byte| !(byte.is_ascii_whitespace() || *byte == b'-'))
            .collect();
        // Checked here: reading a number also takes a sign.
        if letters.len() != BYTES * 2 || !letters.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let mut key = Zeroizing::new([0; BYTES]);
        for (byte, pair) in key.iter_mut().zip(letters.chunks(2)) {
            let pair = std::str::from_utf8(pair).ok()?;
            *byte = u8::from_str_radix(pair, 16).ok()?;
        }
        Some(Self(key))
    }

    /// The one a password gives, after `rounds` of work, which make guessing slow.
    pub(crate) fn from_password(password: &str, salt: &[u8], rounds: NonZeroU32) -> Self {
        let mut key = Zeroizing::new([0; BYTES]);
        let way = pbkdf2::PBKDF2_HMAC_SHA256;
        pbkdf2::derive(way, rounds, salt, password.as_bytes(), key.as_mut_slice());
        Self(key)
    }

    /// What tells this key from another, and says nothing of it.
    pub(crate) fn check(&self) -> io::Result<[u8; BYTES]> {
        self.derived(b"check")
    }

    /// What another server of the account asks with to keep the copies locked with this key, so
    /// that the key is all there is to keep of them.
    pub(crate) fn asking(&self) -> io::Result<Zeroizing<String>> {
        Ok(Zeroizing::new(access::hex(&self.derived(b"take")?)))
    }

    fn derived(&self, what: &[u8]) -> io::Result<[u8; BYTES]> {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(self.0.as_slice()).map_err(io::Error::other)?;
        mac.update(what);
        Ok(mac.finalize().into_bytes().into())
    }

    fn cipher(&self, salt: &[u8]) -> io::Result<ChaCha20Poly1305> {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(self.0.as_slice()).map_err(io::Error::other)?;
        mac.update(salt);
        let key: Zeroizing<[u8; BYTES]> = Zeroizing::new(mac.finalize().into_bytes().into());
        ChaCha20Poly1305::new_from_slice(key.as_slice()).map_err(io::Error::other)
    }
}

fn nonce(number: u64, last: bool) -> Nonce {
    let mut nonce = Nonce::default();
    nonce[..8].copy_from_slice(&number.to_le_bytes());
    nonce[8] = u8::from(last);
    nonce
}

/// Locks what is written into it. [`Sealer::finish`] ends the file.
pub(crate) struct Sealer<W> {
    into: W,
    cipher: ChaCha20Poly1305,
    number: u64,
    waiting: Zeroizing<Vec<u8>>,
}

impl<W: Write> Sealer<W> {
    pub(crate) fn new(mut into: W, key: &CopyKey) -> io::Result<Self> {
        let mut salt = [0; SALT];
        getrandom::fill(&mut salt).map_err(io::Error::other)?;
        into.write_all(MARK)?;
        into.write_all(&salt)?;
        Ok(Self {
            into,
            cipher: key.cipher(&salt)?,
            number: 0,
            waiting: Zeroizing::new(Vec::with_capacity(PIECE)),
        })
    }

    fn piece(&mut self, last: bool) -> io::Result<()> {
        let sealed = self
            .cipher
            .encrypt(&nonce(self.number, last), self.waiting.as_slice())
            .map_err(|_| io::Error::other("could not lock the copy"))?;
        let length = u32::try_from(sealed.len()).map_err(io::Error::other)?;
        self.into.write_all(&[u8::from(last)])?;
        self.into.write_all(&length.to_le_bytes())?;
        self.into.write_all(&sealed)?;
        self.number += 1;
        self.waiting.clear();
        Ok(())
    }

    pub(crate) fn finish(mut self) -> io::Result<W> {
        self.piece(true)?;
        self.into.flush()?;
        Ok(self.into)
    }
}

impl<W: Write> Write for Sealer<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // Only once more comes, so that the last piece is told as such.
        if self.waiting.len() == PIECE {
            self.piece(false)?;
        }
        let taken = bytes.len().min(PIECE - self.waiting.len());
        self.waiting.extend_from_slice(&bytes[..taken]);
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.into.flush()
    }
}

/// Reads what a [`Sealer`] wrote.
pub(crate) struct Opener<R> {
    from: R,
    cipher: ChaCha20Poly1305,
    number: u64,
    open: Zeroizing<Vec<u8>>,
    given: usize,
    ended: bool,
}

/// What a file that was changed, cut or locked with another key is.
fn shut() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the key does not open this copy, or it is damaged",
    )
}

impl<R: Read> Opener<R> {
    pub(crate) fn new(mut from: R, key: &CopyKey) -> io::Result<Self> {
        let mut start = [0; MARK.len() + SALT];
        from.read_exact(&mut start)?;
        let salt = start.strip_prefix(MARK).ok_or_else(shut)?;
        Ok(Self {
            cipher: key.cipher(salt)?,
            from,
            number: 0,
            open: Zeroizing::new(Vec::new()),
            given: 0,
            ended: false,
        })
    }

    fn piece(&mut self) -> io::Result<()> {
        let mut head = [0; 5];
        self.from.read_exact(&mut head)?;
        let last = head[0] == 1;
        let length = u32::from_le_bytes([head[1], head[2], head[3], head[4]]);
        let length = usize::try_from(length).map_err(io::Error::other)?;
        if length > PIECE + TAG {
            return Err(shut());
        }
        let mut sealed = vec![0; length];
        self.from.read_exact(&mut sealed)?;
        let open = self.cipher.decrypt(&nonce(self.number, last), &sealed[..]);
        self.open = Zeroizing::new(open.map_err(|_| shut())?);
        self.given = 0;
        self.number += 1;
        self.ended = last;
        Ok(())
    }
}

impl<R: Read> Read for Opener<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        while self.given == self.open.len() {
            if self.ended {
                return Ok(0);
            }
            self.piece()?;
        }
        let taken = into.len().min(self.open.len() - self.given);
        into[..taken].copy_from_slice(&self.open[self.given..self.given + taken]);
        self.given += taken;
        Ok(taken)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context as _;

    use super::*;

    fn lock(plain: &[u8], key: &CopyKey) -> io::Result<Vec<u8>> {
        let mut sealer = Sealer::new(Vec::new(), key)?;
        sealer.write_all(plain)?;
        sealer.finish()
    }

    fn open(locked: &[u8], key: &CopyKey) -> io::Result<Vec<u8>> {
        let mut plain = Vec::new();
        Opener::new(locked, key)?.read_to_end(&mut plain)?;
        Ok(plain)
    }

    #[test]
    fn opens_only_whole_and_with_its_own_key() -> anyhow::Result<()> {
        let written = CopyKey::new_text()?;
        let key = CopyKey::read(&written).context("its own text")?;
        let typed = written.replace('-', " ").to_uppercase();
        assert!(CopyKey::read(&typed).is_some());
        assert!(CopyKey::read(&"+f".repeat(BYTES)).is_none());
        for length in [0, 10, PIECE, PIECE * 2 + 5] {
            let plain: Vec<u8> = (0..=u8::MAX).cycle().take(length).collect();
            let locked = lock(&plain, &key)?;
            assert_eq!(open(&locked, &key)?, plain);
            assert!(open(&locked[..locked.len() - 1], &key).is_err());
            let mut changed = locked.clone();
            if let Some(byte) = changed.last_mut() {
                *byte ^= 1;
            }
            assert!(open(&changed, &key).is_err());
            let other = CopyKey::read(&CopyKey::new_text()?).context("another")?;
            assert!(open(&locked, &other).is_err());
        }
        Ok(())
    }
}
