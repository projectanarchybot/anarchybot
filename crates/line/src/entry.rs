//! Signing in to a service of others by the one registration of the service of accounts
//! ("Entrar com"). The home never holds the secret of that registration: it sends the browser out
//! with a state it signed, and asks the service to change the code, renew or take back. What comes
//! back with tokens is sealed to a key the home made for that one answer.

use std::{fmt, io};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
    aead::{self, Aad, LessSafeKey, Nonce, UnboundKey},
    agreement::{self, EphemeralPrivateKey, UnparsedPublicKey, X25519},
    hkdf,
    rand::SystemRandom,
};
use serde::{
    Deserialize, Serialize,
    de::{DeserializeOwned, IgnoredAny},
};

use crate::{
    Identity, Purpose,
    frame::broken,
    ticket::{opened, signed},
};

/// Where the service says what it signs in to.
pub const OFFERS: &str = "/api/entry";
/// Where the service takes what a home asks of a provider.
pub const ASK: &str = "/api/entry/ask";
/// Where a provider sends the browser back to, at the service and then at the home.
pub const RETURN: &str = "/oauth/return";
/// How long a person has from the button to the page of the provider and back, in seconds.
pub const STATE_SECONDS: i64 = 10 * 60;
/// How long what a home asks is good for, in seconds.
pub const ASK_SECONDS: i64 = 2 * 60;
/// The longest a state may be, so that nothing large is decoded.
const LARGEST_STATE: usize = 2 * 1024;
/// A token may be long; nothing else in what is asked is.
const LARGEST_ASK: usize = 32 * 1024;
const SALT: &[u8] = b"anarchy-line entry";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Google,
    Microsoft,
    Github,
    Slack,
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::Google, Self::Microsoft, Self::Github, Self::Slack];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Microsoft => "microsoft",
            Self::Github => "github",
            Self::Slack => "slack",
        }
    }

    /// Whether the code is changed for tokens by the home itself, with no secret, so that the
    /// service never sees the access: only a public client with PKCE allows it.
    #[must_use]
    pub fn is_direct(self) -> bool {
        self == Self::Microsoft
    }
}

/// What the service signs in to now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offers {
    /// The one address registered at every provider.
    pub redirect: String,
    pub providers: Vec<Offer>,
    /// Whether the service makes a bot of Telegram by one touch.
    #[serde(default)]
    pub telegram: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub provider: Provider,
    /// The id of the client, which is public.
    pub client: String,
}

/// What brings a browser back to the home that sent it. Signed by the home, so the service keeps
/// nothing between the two ways.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// The public key of the home.
    pub key: String,
    /// The origin the browser of the person is using for the home.
    pub back: String,
    pub until: i64,
    /// Another for every sign-in.
    pub id: String,
}

impl State {
    #[must_use]
    pub fn sign(&self, identity: &Identity) -> String {
        signed(self, Purpose::Entry, identity)
    }

    /// A state signed by the key it names, still good at `now`. Whether that key is of a home of
    /// an account is for the service to say.
    #[must_use]
    pub fn read(written: &str, now: i64) -> Option<Self> {
        let key = claimed_key(written, LARGEST_STATE)?;
        let state: Self = opened(written, Purpose::Entry, &key, LARGEST_STATE)?;
        let lasts = state.until.saturating_sub(now);
        (state.key == key && (0..=STATE_SECONDS + ASK_SECONDS).contains(&lasts)).then_some(state)
    }
}

/// What a home asks the service to do at a provider.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Grant {
    /// The code the browser brought, with the verifier only the home has.
    Code {
        code: String,
        verifier: String,
    },
    Refresh {
        token: String,
    },
    Revoke {
        token: String,
    },
}

/// Neither a code nor a token is ever written to a log.
impl fmt::Debug for Grant {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Code { .. } => "Code",
            Self::Refresh { .. } => "Refresh",
            Self::Revoke { .. } => "Revoke",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub key: String,
    pub provider: Provider,
    pub grant: Grant,
    /// The key the answer is sealed to.
    pub seal: String,
    pub until: i64,
}

impl Ask {
    #[must_use]
    pub fn sign(&self, identity: &Identity) -> String {
        signed(self, Purpose::Exchange, identity)
    }

    /// What was asked, signed by the key it names and still good at `now`.
    #[must_use]
    pub fn read(written: &str, now: i64) -> Option<Self> {
        read_ask(written, Purpose::Exchange, LARGEST_ASK, now)
    }
}

impl Asked for Ask {
    fn claims(&self) -> (&str, i64) {
        (&self.key, self.until)
    }
}

/// Something a home asks of the service: the key it names and the last second it is good.
pub(crate) trait Asked: DeserializeOwned {
    fn claims(&self) -> (&str, i64);
}

/// What was signed for `purpose` by the key it names, and is still good at `now`.
pub(crate) fn read_ask<T: Asked>(
    written: &str,
    purpose: Purpose,
    largest: usize,
    now: i64,
) -> Option<T> {
    let key = claimed_key(written, largest)?;
    let ask: T = opened(written, purpose, &key, largest)?;
    let (named, until) = ask.claims();
    let lasts = until.saturating_sub(now);
    (named == key && (0..=ASK_SECONDS * 2).contains(&lasts)).then_some(ask)
}

/// The tokens a provider gave, as they are sealed back to the home.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
    /// Seconds from now.
    pub expires_in: Option<u64>,
    pub id_token: Option<String>,
}

impl fmt::Debug for Tokens {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Tokens(..)")
    }
}

/// The key a signed thing says it was signed by, before the signature is checked.
fn claimed_key(written: &str, largest: usize) -> Option<String> {
    #[derive(Deserialize)]
    struct Claimed {
        key: String,
        #[serde(flatten)]
        _rest: IgnoredAny,
    }
    if written.len() > largest {
        return None;
    }
    let body = URL_SAFE_NO_PAD.decode(written.split_once('.')?.0).ok()?;
    let claimed: Claimed = serde_json::from_slice(&body).ok()?;
    Some(claimed.key)
}

fn randomness() -> io::Error {
    broken("no random numbers")
}

/// The key of one answer: only who made it opens what is sealed to it.
pub struct Opener {
    private: EphemeralPrivateKey,
    public: String,
}

impl Opener {
    /// # Errors
    ///
    /// Fails when the system gives no random numbers.
    pub fn new() -> io::Result<Self> {
        let private = EphemeralPrivateKey::generate(&X25519, &SystemRandom::new())
            .map_err(|_| randomness())?;
        let public = private.compute_public_key().map_err(|_| randomness())?;
        Ok(Self {
            public: URL_SAFE_NO_PAD.encode(public.as_ref()),
            private,
        })
    }

    #[must_use]
    pub fn public(&self) -> &str {
        &self.public
    }

    /// What was sealed to this key. `None` for anything else.
    #[must_use]
    pub fn open(self, sealed: &str) -> Option<Vec<u8>> {
        let mut bytes = URL_SAFE_NO_PAD.decode(sealed).ok()?;
        let (theirs, _) = bytes.split_at_checked(PUBLIC_KEY)?;
        let theirs = theirs.to_vec();
        let key = shared_key(self.private, &theirs, &self.public)?;
        let text = &mut bytes[PUBLIC_KEY..];
        let opened = key
            .open_in_place(nonce(), Aad::from(self.public.as_bytes()), text)
            .ok()?;
        Some(opened.to_vec())
    }
}

const PUBLIC_KEY: usize = 32;

/// Every key seals one thing only, so that one nonce is never used twice with it.
fn nonce() -> Nonce {
    Nonce::assume_unique_for_key([0; aead::NONCE_LEN])
}

fn shared_key(mine: EphemeralPrivateKey, theirs: &[u8], recipient: &str) -> Option<LessSafeKey> {
    let theirs = UnparsedPublicKey::new(&X25519, theirs);
    let key = agreement::agree_ephemeral(mine, &theirs, |shared| {
        let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, SALT);
        let prk = salt.extract(shared);
        let info = [recipient.as_bytes()];
        let okm = prk.expand(&info, &aead::CHACHA20_POLY1305).ok()?;
        Some(LessSafeKey::new(UnboundKey::from(okm)))
    });
    key.ok().flatten()
}

/// Seals `plain` to the key a home gave. `None` when that is not a key.
#[must_use]
pub fn seal(recipient: &str, plain: &[u8]) -> Option<String> {
    let theirs = URL_SAFE_NO_PAD.decode(recipient).ok()?;
    let mine = EphemeralPrivateKey::generate(&X25519, &SystemRandom::new()).ok()?;
    let public = mine.compute_public_key().ok()?;
    let key = shared_key(mine, &theirs, recipient)?;
    let mut text = plain.to_vec();
    key.seal_in_place_append_tag(nonce(), Aad::from(recipient.as_bytes()), &mut text)
        .ok()?;
    let mut sealed = public.as_ref().to_vec();
    sealed.append(&mut text);
    Some(URL_SAFE_NO_PAD.encode(sealed))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn state(key: &str) -> State {
        State {
            key: key.to_owned(),
            back: "https://casa.example.org:4443".to_owned(),
            until: NOW + STATE_SECONDS,
            id: "1".to_owned(),
        }
    }

    /// Catches a state that another key, a late return or an edited address gets through.
    #[test]
    fn a_state_holds_only_as_its_home_signed_it_and_while_it_lasts() -> Result<()> {
        let (home, _) = Identity::make()?;
        let written = state(&home.public()).sign(&home);

        assert_eq!(State::read(&written, NOW), Some(state(&home.public())));
        assert_eq!(State::read(&written, NOW + STATE_SECONDS + 1), None);
        assert_eq!(State::read(&written, NOW - 24 * 60 * 60), None);
        // Signed by another key than the one it names.
        let (another, _) = Identity::make()?;
        let forged = state(&home.public()).sign(&another);
        assert_eq!(State::read(&forged, NOW), None);
        let (body, signature) = written.split_once('.').context("no signature")?;
        let mut edited =
            serde_json::from_slice::<serde_json::Value>(&URL_SAFE_NO_PAD.decode(body)?)?;
        edited["back"] = "https://evil.example".into();
        let edited = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&edited)?);
        assert_eq!(State::read(&format!("{edited}.{signature}"), NOW), None);
        for nothing in ["", ".", "a.b"] {
            assert_eq!(State::read(nothing, NOW), None);
        }
        Ok(())
    }

    /// Catches one thing signed by a home passing for another, and a code or token in a log.
    #[test]
    fn what_is_asked_never_passes_for_a_state_nor_shows_its_secret() -> Result<()> {
        let (home, _) = Identity::make()?;
        let ask = Ask {
            key: home.public(),
            provider: Provider::Google,
            grant: Grant::Refresh {
                token: "very-secret".to_owned(),
            },
            seal: "k".to_owned(),
            until: NOW + ASK_SECONDS,
        };
        let written = ask.sign(&home);

        assert_eq!(Ask::read(&written, NOW), Some(ask.clone()));
        assert_eq!(Ask::read(&written, NOW + ASK_SECONDS + 1), None);
        assert_eq!(State::read(&written, NOW), None);
        let shown = format!("{ask:?}");
        assert!(!shown.contains("very-secret"), "{shown}");
        let tokens = Tokens {
            access: "very-secret".to_owned(),
            ..Tokens::default()
        };
        assert!(!format!("{tokens:?}").contains("very-secret"));
        Ok(())
    }

    /// Catches an answer that opens for another key, or changed on the way.
    #[test]
    fn what_is_sealed_opens_only_for_the_key_it_was_sealed_to() -> Result<()> {
        let opener = Opener::new()?;
        let sealed = seal(opener.public(), b"tokens").context("not sealed")?;
        assert!(!sealed.contains("dG9rZW5z"), "{sealed}");
        assert_eq!(Opener::new()?.open(&sealed), None);
        let mut changed = URL_SAFE_NO_PAD.decode(&sealed)?;
        *changed.last_mut().context("empty")? ^= 1;
        assert_eq!(opener.open(&URL_SAFE_NO_PAD.encode(changed)), None);

        let opener = Opener::new()?;
        let sealed = seal(opener.public(), b"tokens").context("not sealed")?;
        assert_eq!(opener.open(&sealed), Some(b"tokens".to_vec()));
        assert_eq!(seal("not a key", b"x"), None);
        assert_eq!(Opener::new()?.open("AAAA"), None);
        Ok(())
    }

    #[test]
    fn only_microsoft_is_entered_with_no_secret() {
        let direct: Vec<_> = Provider::ALL
            .into_iter()
            .filter(|one| one.is_direct())
            .collect();
        assert_eq!(direct, [Provider::Microsoft]);
    }
}
