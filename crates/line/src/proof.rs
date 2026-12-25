//! Who signed what: the key of a home, and of the service that signs the tickets. Every signature
//! says what it is for, so that one made for a thing never passes for another.

use std::io;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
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
    Ticket,
}

impl Purpose {
    fn signed(self, what: &[u8]) -> Vec<u8> {
        let name: &[u8] = match self {
            Self::Hello => b"anarchy-line hello\n",
            Self::Issuer => b"anarchy-line issuer\n",
            Self::Ticket => b"anarchy-line ticket\n",
        };
        [name, what].concat()
    }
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
    use anyhow::Result;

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
        let another = Identity::make()?.0.public();
        assert!(!verify(&another, Purpose::Hello, b"session", &signed));
        assert!(!verify("not a key", Purpose::Hello, b"session", &signed));
        assert!(Identity::read(b"not a key").is_err());
        Ok(())
    }
}
