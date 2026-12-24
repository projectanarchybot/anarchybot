//! Web Push as the browsers take it: the message encrypted for one subscription (RFC 8291 over
//! RFC 8188) and the sender proven with a key of its own (RFC 8292). `ring` does the cryptography,
//! and is already here under rustls.
//!
//! The address of a subscription comes from a browser, so it is only taken when it belongs to the
//! push service of one of them. A telephone app is reached through whatever delivers to that phone
//! (`UnifiedPush`), which may be a server of the person's own: such an address is taken only by a
//! public name, and is asked with an [`Http`] that never leads into a private network.

use std::{
    fmt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use http_body_util::Full;
use hyper::{Method, Request, StatusCode, body::Bytes, header};
use ring::{
    aead, agreement, hkdf,
    rand::{SecureRandom, SystemRandom},
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde_json::json;
use tokio::time::timeout;
use zeroize::Zeroizing;

use crate::{Address, Http};

/// The push services of the browsers: whole host names, and the endings of those that have many.
const HOSTS: [&str; 4] = [
    "fcm.googleapis.com",
    "android.googleapis.com",
    "updates.push.services.mozilla.com",
    "web.push.apple.com",
];
const ENDINGS: [&str; 3] = [
    ".push.services.mozilla.com",
    ".push.apple.com",
    ".notify.windows.com",
];

const SEND: Duration = Duration::from_secs(10);
/// How long a proof of the sender holds. The services take up to a day.
const PROOF_SECONDS: u64 = 12 * 60 * 60;
/// Where the service may read about the sender. It has to be there, and says nothing of anyone.
const CONTACT: &str = "https://github.com/projectanarchybot/anarchybot";
const POINT: usize = 65;
const AUTH: usize = 16;
const SALT: usize = 16;
const RECORD: u32 = 4096;
/// What a message may have, so that with everything around it it fits in one record.
const LONGEST_MESSAGE: usize = 3000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("this is not the subscription of a browser")]
pub struct BadSubscription;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("could not encrypt or sign a push message")]
pub struct PushError;

/// What came of sending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Delivered,
    /// The service no longer knows the subscription.
    Gone,
    Failed,
}

/// Where one browser is reached, and the keys only it can read with.
#[derive(Clone)]
pub struct Subscription {
    address: Address,
    public: [u8; POINT],
    auth: [u8; AUTH],
}

impl fmt::Debug for Subscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Subscription(..)")
    }
}

impl Subscription {
    /// `extra` is one more origin taken, for who tests against a service of their own.
    ///
    /// # Errors
    ///
    /// Fails when the address is not of a push service, or the keys are not of a browser.
    pub fn new(
        endpoint: &str,
        public: &str,
        auth: &str,
        extra: Option<&str>,
    ) -> Result<Self, BadSubscription> {
        let address = Address::parse(endpoint).map_err(|_| BadSubscription)?;
        let ours = extra.is_some_and(|origin| {
            endpoint
                .strip_prefix(origin)
                .is_some_and(|rest| rest.starts_with('/'))
        });
        if !ours && !is_push_service(&address) {
            return Err(BadSubscription);
        }
        Self::keyed(address, public, auth)
    }

    /// The subscription of an app, delivered by the service the phone chose. Send to it only with
    /// [`Http::public`]: the name is not known, and only that keeps it out of private networks.
    ///
    /// # Errors
    ///
    /// Fails when the address is not encrypted, on the usual port and by a public-looking name, or
    /// the keys are not of a subscription.
    pub fn of_app(endpoint: &str, public: &str, auth: &str) -> Result<Self, BadSubscription> {
        let address = Address::parse(endpoint).map_err(|_| BadSubscription)?;
        if !is_web_name(&address) {
            return Err(BadSubscription);
        }
        Self::keyed(address, public, auth)
    }

    fn keyed(address: Address, public: &str, auth: &str) -> Result<Self, BadSubscription> {
        let public: [u8; POINT] = decoded(public)?;
        // An uncompressed point.
        if public[0] != 4 {
            return Err(BadSubscription);
        }
        Ok(Self {
            address,
            public,
            auth: decoded(auth)?,
        })
    }
}

/// A key of the browser, which it gives as base64.
fn decoded<const LENGTH: usize>(key: &str) -> Result<[u8; LENGTH], BadSubscription> {
    let bytes = URL_SAFE_NO_PAD.decode(key).map_err(|_| BadSubscription)?;
    bytes.try_into().map_err(|_| BadSubscription)
}

/// Encrypted, on the usual port, and by a name only the maker of a browser can give.
fn is_push_service(address: &Address) -> bool {
    let host = address.host().to_ascii_lowercase();
    is_usual_https(address)
        && (HOSTS.contains(&host.as_str()) || ENDINGS.iter().any(|end| host.ends_with(end)))
}

fn is_usual_https(address: &Address) -> bool {
    let uri = address.uri();
    uri.scheme_str() == Some("https") && matches!(uri.port_u16(), None | Some(443))
}

/// A name and not a number: a number is asked without being looked up, past every guard of names.
fn is_web_name(address: &Address) -> bool {
    let host = address.host().trim_end_matches('.').to_ascii_lowercase();
    let last = host.rsplit_once('.').map(|(_, last)| last);
    is_usual_https(address)
        && !host.starts_with('[')
        && !host.ends_with(".local")
        && last.is_some_and(|last| last.starts_with(|first: char| first.is_ascii_alphabetic()))
}

/// The key that proves who sends. Browsers subscribe to its public half.
pub struct VapidKey(EcdsaKeyPair);

impl fmt::Debug for VapidKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VapidKey")
    }
}

impl VapidKey {
    /// A new one, as it is kept.
    ///
    /// # Errors
    ///
    /// Fails when the system gives no randomness.
    pub fn generate() -> Result<Zeroizing<String>, PushError> {
        let document = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &random())
            .map_err(|_| PushError)?;
        Ok(Zeroizing::new(URL_SAFE_NO_PAD.encode(document.as_ref())))
    }

    /// # Errors
    ///
    /// Fails when it is not a key this wrote.
    pub fn read(kept: &str) -> Result<Self, PushError> {
        let bytes = Zeroizing::new(URL_SAFE_NO_PAD.decode(kept).map_err(|_| PushError)?);
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &bytes, &random())
            .map(Self)
            .map_err(|_| PushError)
    }

    /// As browsers take it.
    #[must_use]
    pub fn public_key(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0.public_key().as_ref())
    }

    /// The `Authorization` of a message to a service.
    fn proof(&self, audience: &str, now: u64) -> Result<String, PushError> {
        let part = |value: serde_json::Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let header = part(json!({"typ": "JWT", "alg": "ES256"}));
        let claims = part(json!({"aud": audience, "exp": now + PROOF_SECONDS, "sub": CONTACT}));
        let signed = format!("{header}.{claims}");
        let signature = self
            .0
            .sign(&random(), signed.as_bytes())
            .map_err(|_| PushError)?;
        let signature = URL_SAFE_NO_PAD.encode(signature.as_ref());
        Ok(format!(
            "vapid t={signed}.{signature}, k={}",
            self.public_key()
        ))
    }
}

/// One message to one browser.
#[derive(Debug)]
pub struct PushMessage<'a> {
    pub payload: &'a [u8],
    /// A later message with the same one takes the place of an earlier not yet delivered: up to 32
    /// letters and digits.
    pub topic: &'a str,
    /// How long the service keeps it for a browser that is off.
    pub lasting: Duration,
}

impl Http {
    /// Sends a message to a browser through its push service. Redirects are never followed, and
    /// nothing of the answer is read but its status.
    ///
    /// # Errors
    ///
    /// Fails when the message cannot be encrypted or signed.
    pub async fn push(
        &self,
        key: &VapidKey,
        to: &Subscription,
        message: PushMessage<'_>,
    ) -> Result<Delivery, PushError> {
        let body = encrypt(to, message.payload)?;
        let uri = to.address.uri();
        let audience = format!(
            "{}://{}",
            uri.scheme_str().unwrap_or_default(),
            uri.authority().map_or("", |authority| authority.as_str())
        );
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |passed| passed.as_secs());
        let request = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header(header::AUTHORIZATION, key.proof(&audience, now)?)
            .header(header::CONTENT_ENCODING, "aes128gcm")
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header("TTL", message.lasting.as_secs())
            .header("Urgency", "high")
            .header("Topic", message.topic)
            .body(Full::new(Bytes::from(body)))
            .map_err(|_| PushError)?;
        let answer = timeout(SEND, self.send(request)).await;
        Ok(match answer {
            Ok(Ok(response)) => match response.status() {
                status if status.is_success() => Delivery::Delivered,
                StatusCode::NOT_FOUND | StatusCode::GONE => Delivery::Gone,
                _ => Delivery::Failed,
            },
            Ok(Err(_)) | Err(_) => Delivery::Failed,
        })
    }
}

fn random() -> SystemRandom {
    SystemRandom::new()
}

/// The body of a message, with a key pair made for it alone.
fn encrypt(to: &Subscription, payload: &[u8]) -> Result<Vec<u8>, PushError> {
    if payload.len() > LONGEST_MESSAGE {
        return Err(PushError);
    }
    let rng = random();
    let private = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng)
        .map_err(|_| PushError)?;
    let public = private.compute_public_key().map_err(|_| PushError)?;
    let mut salt = [0; SALT];
    rng.fill(&mut salt).map_err(|_| PushError)?;
    let theirs = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, to.public);
    agreement::agree_ephemeral(private, &theirs, |shared| {
        seal(
            shared,
            public.as_ref(),
            &to.public,
            &to.auth,
            &salt,
            payload,
        )
    })
    .map_err(|_| PushError)?
}

/// The key and nonce of the one record, from what both sides know.
fn keys(
    shared: &[u8],
    sender: &[u8],
    receiver: &[u8],
    auth: &[u8],
    salt: &[u8],
) -> Result<([u8; 16], [u8; 12]), PushError> {
    let mut material = [0; 32];
    derive(
        auth,
        shared,
        &[b"WebPush: info\0", receiver, sender],
        &mut material,
    )?;
    let (mut key, mut nonce) = ([0; 16], [0; 12]);
    derive(
        salt,
        &material,
        &[b"Content-Encoding: aes128gcm\0"],
        &mut key,
    )?;
    derive(salt, &material, &[b"Content-Encoding: nonce\0"], &mut nonce)?;
    Ok((key, nonce))
}

/// HKDF with SHA-256.
fn derive(salt: &[u8], input: &[u8], info: &[&[u8]], out: &mut [u8]) -> Result<(), PushError> {
    struct Length(usize);
    impl hkdf::KeyType for Length {
        fn len(&self) -> usize {
            self.0
        }
    }
    let pseudorandom = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(input);
    pseudorandom
        .expand(info, Length(out.len()))
        .and_then(|expanded| expanded.fill(out))
        .map_err(|_| PushError)
}

/// The header of the coding and the encrypted record, the last and only one.
fn seal(
    shared: &[u8],
    sender: &[u8],
    receiver: &[u8],
    auth: &[u8],
    salt: &[u8],
    payload: &[u8],
) -> Result<Vec<u8>, PushError> {
    let (key, nonce) = keys(shared, sender, receiver, auth, salt)?;
    let key = aead::UnboundKey::new(&aead::AES_128_GCM, &key).map_err(|_| PushError)?;
    // The delimiter that says it is the last record.
    let mut record = [payload, &[2]].concat();
    aead::LessSafeKey::new(key)
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::empty(),
            &mut record,
        )
        .map_err(|_| PushError)?;
    let length = u8::try_from(sender.len()).map_err(|_| PushError)?;
    Ok([salt, &RECORD.to_be_bytes(), &[length], sender, &record].concat())
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, anyhow};
    use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};

    use super::*;

    fn bytes(text: &str) -> Result<Vec<u8>> {
        Ok(URL_SAFE_NO_PAD.decode(text)?)
    }

    /// The example of section 5 and appendix A of RFC 8291. `ring` takes no private key for the
    /// agreement, so it starts from the secret the two keys agree on.
    #[test]
    fn encrypts_the_example_of_the_standard() -> Result<()> {
        let sender = bytes(
            "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8",
        )?;
        let receiver = bytes(
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        )?;

        let body = seal(
            &bytes("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs")?,
            &sender,
            &receiver,
            &bytes("BTBZMqHH6r4Tts7J_aSIgg")?,
            &bytes("DGv6ra1nlYgDCS1FRnbzlw")?,
            b"When I grow up, I want to be a watermelon",
        )?;

        let expected = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27ml\
            mlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPT\
            pK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";
        assert_eq!(URL_SAFE_NO_PAD.encode(body), expected);
        Ok(())
    }

    #[test]
    fn only_the_browser_it_is_for_can_read_it() -> Result<()> {
        let unreadable = |_| anyhow!("the cryptography failed");
        let rng = random();
        let private = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng)
            .map_err(unreadable)?;
        let public = private.compute_public_key().map_err(unreadable)?;
        let auth = [7; AUTH];
        let to = Subscription::new(
            "https://fcm.googleapis.com/fcm/send/abc",
            &URL_SAFE_NO_PAD.encode(public.as_ref()),
            &URL_SAFE_NO_PAD.encode(auth),
            None,
        )?;

        let body = encrypt(&to, b"ola")?;

        let (salt, rest) = body.split_at(SALT);
        let (sender, record) = rest[5..].split_at(POINT);
        let theirs = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, sender);
        let (key, nonce) = agreement::agree_ephemeral(private, &theirs, |shared| {
            keys(shared, sender, public.as_ref(), &auth, salt)
        })
        .map_err(unreadable)??;
        let key = aead::UnboundKey::new(&aead::AES_128_GCM, &key).map_err(unreadable)?;
        let mut record = record.to_vec();
        let plain = aead::LessSafeKey::new(key)
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::empty(),
                &mut record,
            )
            .map_err(unreadable)?;
        assert_eq!(plain, b"ola\x02");
        assert!(encrypt(&to, &[0; LONGEST_MESSAGE + 1]).is_err());
        Ok(())
    }

    #[test]
    fn the_proof_of_the_sender_verifies_with_its_public_key() -> Result<()> {
        let kept = VapidKey::generate()?;
        let key = VapidKey::read(&kept)?;

        let proof = key.proof("https://fcm.googleapis.com", 1000)?;

        let (token, public) = proof
            .strip_prefix("vapid t=")
            .and_then(|rest| rest.split_once(", k="))
            .context("not a proof")?;
        assert_eq!(public, key.public_key());
        assert_eq!(VapidKey::read(&kept)?.public_key(), public);
        let (signed, signature) = token.rsplit_once('.').context("not signed")?;
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, bytes(public)?)
            .verify(signed.as_bytes(), &bytes(signature)?)
            .map_err(|_| anyhow!("the signature does not verify"))?;
        let claims = signed.split_once('.').context("no claims")?.1;
        let claims: serde_json::Value = serde_json::from_slice(&bytes(claims)?)?;
        assert_eq!(claims["aud"], "https://fcm.googleapis.com");
        assert_eq!(claims["exp"], 1000 + PROOF_SECONDS);
        Ok(())
    }

    #[test]
    fn takes_only_the_addresses_of_the_push_services_of_browsers() {
        let key = |length| URL_SAFE_NO_PAD.encode(vec![4; length]);
        let (public, auth) = (key(POINT), key(AUTH));
        let taken =
            |endpoint: &str, extra| Subscription::new(endpoint, &public, &auth, extra).is_ok();
        for good in [
            "https://fcm.googleapis.com/fcm/send/abc",
            "https://updates.push.services.mozilla.com/wpush/v2/abc",
            "https://web.push.apple.com/abc",
            "https://wns2-par02p.notify.windows.com/w/?token=abc",
            "https://FCM.googleapis.com:443/x",
        ] {
            assert!(taken(good, None), "{good}");
        }
        for bad in [
            "http://fcm.googleapis.com/x",
            "https://fcm.googleapis.com:8443/x",
            "https://fcm.googleapis.com.example.com/x",
            "https://evilfcm.googleapis.com/x",
            "https://notify.windows.com/x",
            "https://example.com/fcm.googleapis.com",
            "https://user@fcm.googleapis.com/x",
            "https://127.0.0.1/x",
            "https://localhost/x",
            "https://169.254.169.254/latest",
            "http://127.0.0.1:9/x",
        ] {
            assert!(!taken(bad, None), "{bad}");
        }
        for good in ["https://ntfy.sh/up123", "https://push.example.com:443/x"] {
            assert!(Subscription::of_app(good, &public, &auth).is_ok(), "{good}");
        }
        for bad in [
            "http://ntfy.sh/up123",
            "https://ntfy.sh:8443/x",
            "https://127.0.0.1/x",
            "https://[::1]/x",
            "https://2130706433/x",
            "https://0x7f.0x1/x",
            "https://localhost/x",
            "https://casa.local/x",
            "https://user@ntfy.sh/x",
        ] {
            assert!(Subscription::of_app(bad, &public, &auth).is_err(), "{bad}");
        }
        let fake = Some("http://127.0.0.1:9");
        assert!(taken("http://127.0.0.1:9/x", fake));
        assert!(!taken("http://127.0.0.1:99/x", fake));
        assert!(!taken("http://127.0.0.1:9.example.com/x", fake));
        for (public, auth) in [(key(33), auth.clone()), (public.clone(), key(4))] {
            let endpoint = "https://web.push.apple.com/x";
            assert!(Subscription::new(endpoint, &public, &auth, None).is_err());
        }
    }
}
