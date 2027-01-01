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
    /// Of what a home asks to have put in the record of its name.
    Certify,
    /// Of what brings a visitor to the door of a home.
    Ticket,
    /// Of the person having typed the password of the account again.
    Confirm,
    /// Of the state that takes a browser out to sign in to a service and says where it comes back.
    Entry,
    /// Of what a home asks the service to do at a service it signed in to.
    Exchange,
    /// Of what a home asks about the bot of Telegram being made for it.
    Bot,
    /// Of the homes of an account, as the service lists them.
    Homes,
    /// Of a home that asks to go out by another, over what their TLS session exports.
    Way,
    /// Of the home that lets it, over the same.
    Lend,
    /// Of what lets one home of an account come to another of it.
    Pass,
    /// Of the home that brings a pass being the one it was given to.
    Bearer,
    /// Of the home that answers a pass being the one it is to.
    Keeper,
}

impl Purpose {
    fn signed(self, what: &[u8]) -> Vec<u8> {
        let name: &[u8] = match self {
            Self::Hello => b"anarchy-line hello\n",
            Self::Issuer => b"anarchy-line issuer\n",
            Self::Certify => b"anarchy-line certify\n",
            Self::Ticket => b"anarchy-line ticket\n",
            Self::Confirm => b"anarchy-line confirm\n",
            Self::Entry => b"anarchy-line entry\n",
            Self::Exchange => b"anarchy-line exchange\n",
            Self::Bot => b"anarchy-line bot\n",
            Self::Homes => b"anarchy-line homes\n",
            Self::Way => b"anarchy-line way\n",
            Self::Lend => b"anarchy-line lend\n",
            Self::Pass => b"anarchy-line pass\n",
            Self::Bearer => b"anarchy-line bearer\n",
            Self::Keeper => b"anarchy-line keeper\n",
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

    /// The proof that this home asks for `value` in the record of its `name`.
    #[must_use]
    pub fn sign_certify(&self, name: &str, value: &str) -> String {
        self.sign(Purpose::Certify, &certified(name, value))
    }
}

/// What the proof of a `certify` is over. Neither a name nor a value has a line end.
fn certified(name: &str, value: &str) -> Vec<u8> {
    format!("{name}\n{value}").into_bytes()
}

/// Whether who holds `key` asked for `value` in the record of `name`. `name` is the one of that
/// key, never one said by who carries the asking.
#[must_use]
pub fn verify_certify(key: &str, name: &str, value: &str, proof: &str) -> bool {
    verify(key, Purpose::Certify, &certified(name, value), proof)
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
    fn a_proof_of_certify_is_of_one_home_one_name_and_one_value() -> Result<()> {
        // The key of thirty-two zero bytes, so that another language can check its own.
        let identity = Ed25519KeyPair::from_seed_unchecked(&[0; 32])
            .map(Identity)
            .ok()
            .context("no key")?;
        let (key, name, value) = (identity.public(), "q4x7.example.org", "A".repeat(43));

        let proof = identity.sign_certify(name, &value);

        assert_eq!(key, "O2onvM62pC1io6jQKm8Nc2UyFXcd4kOmOsBIoYtZ2ik");
        assert_eq!(
            proof,
            "srN-9ZrmgLe4i5qigiDbqxKOWNfRIDvKs10QQEmW1pMwEVSVEtYDAZjFPb2_bEnum5Td0638_0up7AdhZQsEAw"
        );
        assert!(verify_certify(&key, name, &value, &proof));
        assert!(!verify_certify(&key, "other.example.org", &value, &proof));
        assert!(!verify_certify(&key, name, &"B".repeat(43), &proof));
        let another = Identity::make()?.0.public();
        assert!(!verify_certify(&another, name, &value, &proof));
        // Nothing signed for another end passes for it, nor it for another.
        let what = certified(name, &value);
        let issued = identity.sign(Purpose::Issuer, &what);
        assert!(!verify_certify(&key, name, &value, &issued));
        assert!(!verify(&key, Purpose::Issuer, &what, &proof));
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
