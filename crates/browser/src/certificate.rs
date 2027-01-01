//! The certificate of a person, used by the browser for one entry at one site. The key never
//! leaves the memory of the server: the wall answers the browser itself for that one name and is
//! the one that speaks to the site with the certificate, and only for what the tab of the yes asks.
//! Chrome has no way to take a certificate from who drives it, and the ones it has are kept on the
//! disk and offered to every tab.

mod file;
#[cfg(test)]
mod made;

pub use file::{FileError, Holder, LARGEST_FILE, Opened, open};

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_tools::provider;
use base64::{Engine, engine::general_purpose::STANDARD};
use hyper::{Uri, header::HeaderValue};
use rcgen::{CertificateParams, KeyPair, PublicKeyData};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use rustls::{
    ClientConfig, RootCertStore, ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::{Unfilled, pool::Browsers};

/// Which of the requests of a tab the wall speaks to the site with the certificate for. Only the
/// server and the browser see it, and the wall takes it off before anything leaves.
pub(crate) const MARK: &str = "x-anarchy-certificate";
/// How long a yes that nothing used, or an entry under way, is good for.
const FOR: Duration = Duration::from_secs(5 * 60);

/// A certificate and its key, as read from the file of a person.
#[derive(Debug)]
pub struct Identity {
    /// The certificate of the person first, then those that vouch for it.
    pub chain: Vec<CertificateDer<'static>>,
    pub key: PrivateKeyDer<'static>,
}

impl Identity {
    /// The key and then the certificates, to be kept: only ever sealed, and wiped after.
    #[must_use]
    pub fn to_text(&self) -> String {
        let parts =
            std::iter::once(self.key.secret_der()).chain(self.chain.iter().map(AsRef::as_ref));
        let parts: Vec<String> = parts.map(|part| STANDARD.encode(part)).collect();
        Value::from(parts).to_string()
    }

    /// What [`Identity::to_text`] wrote.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let parts: Vec<String> = serde_json::from_str(text).ok()?;
        let mut parts = parts.iter().map(|part| STANDARD.decode(part).ok());
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(parts.next()??));
        let chain = parts
            .map(|part| part.map(CertificateDer::from))
            .collect::<Option<Vec<_>>>()?;
        Some(Self { chain, key })
    }
}

/// The face the wall shows a browser for a name it answers itself: one key for as long as the
/// server runs, which the browser is told to believe and nothing else has.
#[derive(Debug)]
pub(crate) struct Front {
    /// What the browser is told to believe, as its switch asks for it.
    pub(crate) pin: String,
    pub(crate) server: Arc<ServerConfig>,
    /// Whom the sites are believed by.
    roots: Arc<RootCertStore>,
    /// For what is not asked with the certificate.
    pub(crate) plain: Arc<ClientConfig>,
}

impl Front {
    pub(crate) fn new(roots: RootCertStore) -> Option<Self> {
        let key = KeyPair::generate().ok()?;
        let leaf = CertificateParams::new(vec!["anarchy.invalid".to_owned()])
            .ok()?
            .self_signed(&key)
            .ok()?;
        let pin = STANDARD.encode(digest::digest(
            &digest::SHA256,
            &key.subject_public_key_info(),
        ));
        let private = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let mut server = ServerConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()
            .ok()?
            .with_no_client_auth()
            .with_single_cert(vec![leaf.der().clone()], private)
            .ok()?;
        server.alpn_protocols = vec![b"http/1.1".to_vec()];
        let roots = Arc::new(roots);
        let plain = ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()
            .ok()?
            .with_root_certificates(Arc::clone(&roots))
            .with_no_client_auth();
        Some(Self {
            pin,
            server: Arc::new(server),
            roots,
            plain: Arc::new(plain),
        })
    }

    /// One yes: this certificate, for what the tab `tab` asks of the site of `address`. `None`
    /// when the address is not of a secure site or the key is not one that signs.
    pub(crate) fn lend(&self, identity: Identity, tab: &str, address: &str) -> Option<Loan> {
        let client = ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()
            .ok()?
            .with_root_certificates(Arc::clone(&self.roots))
            .with_client_auth_cert(identity.chain, identity.key)
            .ok()?;
        let mut mark = [0; 16];
        SystemRandom::new().fill(&mut mark).ok()?;
        Some(Loan {
            authority: authority_of(address)?,
            tab: tab.to_owned(),
            mark: STANDARD.encode(mark),
            client: Arc::new(client),
            entered: AtomicBool::new(false),
            until: Instant::now() + FOR,
        })
    }
}

/// The certificate lent to one tab for one site.
#[derive(Debug)]
pub(crate) struct Loan {
    /// `name:port`, and no other.
    pub(crate) authority: String,
    /// The tab, which is also the id of its main frame.
    pub(crate) tab: String,
    mark: String,
    pub(crate) client: Arc<ClientConfig>,
    /// The tab went to the site, so that leaving it ends the entry.
    entered: AtomicBool,
    until: Instant,
}

/// The `name:port` of a secure address.
pub(crate) fn authority_of(address: &str) -> Option<String> {
    let address: Uri = address.parse().ok()?;
    if !matches!(address.scheme_str(), Some("https" | "wss")) {
        return None;
    }
    let name = address.host()?.trim_end_matches('.').to_ascii_lowercase();
    Some(format!("{name}:{}", address.port_u16().unwrap_or(443)))
}

impl Loan {
    pub(crate) fn is_over(&self) -> bool {
        Instant::now() >= self.until
    }

    /// Whether a request that carries this mark is one the certificate is for.
    pub(crate) fn is_marked(&self, said: &HeaderValue) -> bool {
        !self.is_over() && said == self.mark.as_str()
    }

    /// What a request the tab holds, as `Fetch.requestPaused` tells it, goes on with: its
    /// headers, marked when it is for the site. `None` once the entry is over: the tab left the
    /// site, or it took too long.
    pub(crate) fn headers(&self, paused: &Value) -> Option<Value> {
        if self.is_over() {
            return None;
        }
        let main = paused["resourceType"] == "Document" && paused["frameId"] == self.tab.as_str();
        let url = paused["request"]["url"].as_str().unwrap_or_default();
        let here = authority_of(url).is_some_and(|authority| authority == self.authority);
        if main && here {
            self.entered.store(true, Ordering::Relaxed);
        } else if main && self.entered.load(Ordering::Relaxed) {
            return None;
        }
        // Only the page of the tab itself enters: what another page of it asks of the site before
        // that, as a frame or a script of a stranger would, goes without.
        let marked = here && self.entered.load(Ordering::Relaxed);
        Some(headers_of(paused, marked.then_some(&self.mark)))
    }
}

impl Browsers {
    /// One yes: lends the certificate to the tab the bot works in, for the site of `address`,
    /// until the tab leaves it.
    ///
    /// # Errors
    ///
    /// Fails when the bot shows no page, the person holds it, or the address is not secure.
    pub async fn lend_certificate(
        &self,
        conversation: &str,
        agent: &str,
        identity: Identity,
        address: &str,
    ) -> Result<(), Unfilled> {
        let (_, shown) = self.ready(conversation, agent)?;
        let _busy = shown.running.busy();
        shown.page.lend(identity, address).await
    }
}

/// The headers of a held request without any mark, and with `mark` when there is one.
pub(crate) fn headers_of(paused: &Value, mark: Option<&String>) -> Value {
    let headers = paused["request"]["headers"].as_object();
    let mut kept: Vec<Value> = headers
        .into_iter()
        .flatten()
        .filter(|(name, _)| !name.eq_ignore_ascii_case(MARK))
        .map(|(name, value)| json!({"name": name, "value": value}))
        .collect();
    if let Some(mark) = mark {
        kept.push(json!({"name": MARK, "value": mark}));
    }
    Value::Array(kept)
}
