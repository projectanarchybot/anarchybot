//! Who signed what: the key of a home, and of the service that signs the tickets. Every signature
//! says what it is for, so that one made for a thing never passes for another.

use std::io;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
    digest::{Digest, SHA256, digest},
    rand::SystemRandom,
    signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey},
};

use crate::frame::broken;

#[derive(Debug, Clone, Copy)]
pub enum Purpose {
    /// Of the hello of a home, over what its TLS session exports.
    Hello,
    /// Of the account at the certificate authority.
    Issuer,
    /// Of what brings a visitor to the door of a home.
    Ticket,
    /// Of the person having typed the password of the account again.
    Confirm,
}

impl Purpose {
    fn signed(self, what: &[u8]) -> Vec<u8> {
        let name: &[u8] = match self {
            Self::Hello => b"anarchy-line hello\n",
            Self::Issuer => b"anarchy-line issuer\n",
            Self::Ticket => b"anarchy-line ticket\n",
            Self::Confirm => b"anarchy-line confirm\n",
        };
        [name, what].concat()
    }
}

/// How many bytes of the digest of a key go in its mark: 96 bits, so that no other key is made
/// that has it.
const MARK: usize = 12;

/// The digest of what is written in base64url, the form both keys and secrets travel in.
fn hashed(written: &str) -> Option<Digest> {
    let bytes = URL_SAFE_NO_PAD.decode(written).ok()?;
    Some(digest(&SHA256, &bytes))
}

/// The short mark of a public key, which the link that joins an account carries. Whoever links a
/// code of joining does it only to the key of this mark, so that a bridge cannot put another
/// computer in its place. `None` when `key` is not written as one.
#[must_use]
pub fn mark(key: &str) -> Option<String> {
    Some(URL_SAFE_NO_PAD.encode(hashed(key)?.as_ref().get(..MARK)?))
}

/// What a page shows the site of a secret it keeps: only who holds the secret itself can show it
/// later. `None` when `secret` is not written as bytes.
#[must_use]
pub fn challenge(secret: &str) -> Option<String> {
    Some(URL_SAFE_NO_PAD.encode(hashed(secret)?))
}

pub struct Identity(Ed25519KeyPair);

impl Identity {
    /// A new key, and how it is kept.
    ///
    /// # Errors
    ///
    /// Fails when the system gives no random numbers.
    pub fn make() -> io::Result<(Self, Vec<u8>)> {
        let kept = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| broken("no random numbers"))?;
        Ok((Self::read(kept.as_ref())?, kept.as_ref().to_vec()))
    }

    /// The key as it was kept.
    ///
    /// # Errors
    ///
    /// Fails when `kept` is not such a key.
    pub fn read(kept: &[u8]) -> io::Result<Self> {
        let pair = Ed25519KeyPair::from_pkcs8(kept).map_err(|_| broken("not a key"))?;
        Ok(Self(pair))
    }

    /// The public half, as it is written.
    #[must_use]
    pub fn public(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0.public_key().as_ref())
    }

    #[must_use]
    pub fn sign(&self, purpose: Purpose, what: &[u8]) -> String {
        URL_SAFE_NO_PAD.encode(self.0.sign(&purpose.signed(what)).as_ref())
    }
}

/// Whether `signature` of `what` for `purpose` was made by who holds `key`.
#[must_use]
pub fn verify(key: &str, purpose: Purpose, what: &[u8], signature: &str) -> bool {
    let read = |written: &str| URL_SAFE_NO_PAD.decode(written).ok();
    let (Some(key), Some(signature)) = (read(key), read(signature)) else {
        return false;
    };
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&purpose.signed(what), &signature)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn a_signature_holds_for_its_key_its_words_and_its_purpose() -> Result<()> {
        let (identity, kept) = Identity::make()?;
        let signed = identity.sign(Purpose::Hello, b"session");
        let same = Identity::read(&kept)?.public();

        assert_eq!(same, identity.public());
        assert!(verify(&same, Purpose::Hello, b"session", &signed));
        assert!(!verify(&same, Purpose::Hello, b"another", &signed));
        assert!(!verify(&same, Purpose::Issuer, b"session", &signed));
        let ticket = identity.sign(Purpose::Ticket, b"session");
        assert!(!verify(&same, Purpose::Confirm, b"session", &ticket));
        let another = Identity::make()?.0.public();
        assert!(!verify(&another, Purpose::Hello, b"session", &signed));
        assert!(!verify("not a key", Purpose::Hello, b"session", &signed));
        assert!(Identity::read(b"not a key").is_err());
        Ok(())
    }

    #[test]
    fn a_mark_is_of_its_key_alone_and_written_the_same_way_by_both_sides() -> Result<()> {
        let key = Identity::make()?.0.public();
        let marked = mark(&key).context("no mark")?;

        assert_eq!(marked.len(), 16);
        assert_eq!(mark(&key).as_deref(), Some(marked.as_str()));
        assert_ne!(mark(&Identity::make()?.0.public()), Some(marked));
        assert_eq!(mark("not a key"), None);
        // SHA-256 of thirty-two zero bytes, so that another language can check its own.
        let zeros = "A".repeat(43);
        assert_eq!(mark(&zeros).as_deref(), Some("Zmh6rfhivXdsj8GL"));
        // The same digest whole, of the bytes and not of how they are written.
        assert_eq!(
            challenge(&zeros).as_deref(),
            Some("Zmh6rfhivXdsj8GLjp-OIAiXFIVu4jOzkCpZHQ1fKSU")
        );
        assert_eq!(challenge("not written so"), None);
        Ok(())
    }
}
