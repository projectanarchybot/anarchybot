//! The password of a link to who has no account, kept only as what PBKDF2 makes of it.

use std::num::NonZeroU32;

use ring::pbkdf2;

use crate::{
    CoreError,
    vault::{Secret, from_hex, hex},
};

const LONGEST_PASSWORD: usize = 200;
/// Slow enough to make guessing dear, quick enough for who knows it.
const ROUNDS: NonZeroU32 = NonZeroU32::MIN.saturating_add(199_999);
const HASH: pbkdf2::Algorithm = pbkdf2::PBKDF2_HMAC_SHA256;
const HASH_BYTES: usize = 32;

/// The salt and hash of a password, as they are kept. An empty one is no password.
pub(crate) async fn sealed(password: Secret) -> Result<(String, Option<String>), CoreError> {
    if password.expose().is_empty() {
        return Ok((String::new(), None));
    }
    if password.expose().len() > LONGEST_PASSWORD {
        return Err(CoreError::Invalid("the password is too long"));
    }
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(|_| CoreError::Crypto)?;
    let hash = tokio::task::spawn_blocking(move || {
        let mut hash = [0; HASH_BYTES];
        let typed = password.expose().as_bytes();
        pbkdf2::derive(HASH, ROUNDS, &salt, typed, &mut hash);
        hex(&hash)
    });
    let hash = hash.await.map_err(|_| CoreError::Crypto)?;
    Ok((hex(&salt), Some(hash)))
}

/// What the password typed at a link is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Typed {
    Right,
    /// The link has one, and none was given.
    Missing,
    Wrong,
}

/// Looks at what was typed against what is kept. A link with no password takes anything.
pub(crate) async fn typed(
    password: Option<Secret>,
    salt: &str,
    hash: Option<&str>,
) -> Result<Typed, CoreError> {
    let Some(hash) = hash else {
        return Ok(Typed::Right);
    };
    let Some(password) = password.filter(|typed| !typed.expose().is_empty()) else {
        return Ok(Typed::Missing);
    };
    let salt = from_hex(salt).ok_or(CoreError::Crypto)?;
    let hash = from_hex(hash).ok_or(CoreError::Crypto)?;
    let right = tokio::task::spawn_blocking(move || {
        let typed = password.expose().as_bytes();
        pbkdf2::verify(HASH, ROUNDS, &salt, typed, &hash).is_ok()
    });
    Ok(if right.await.map_err(|_| CoreError::Crypto)? {
        Typed::Right
    } else {
        Typed::Wrong
    })
}
