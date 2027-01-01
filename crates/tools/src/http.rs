//! One HTTP client for everything this crate asks of the network: rustls with its own roots,
//! connections kept and reused, and nothing followed by itself, so that a key only ever goes to
//! the address it was given for.

use std::{
    net::IpAddr,
    str::FromStr,
    sync::{Arc, LazyLock},
    time::Duration,
};

use http_body_util::{BodyExt, Full};
use hyper::{
    Method, Request, Response, Uri, body::Bytes, body::Incoming, header, header::HeaderValue,
};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::TokioExecutor,
};
use rustls::{ClientConfig, RootCertStore};
use tokio::time::timeout;

use crate::{
    oauth,
    wall::{Reach, Resolver, is_metadata_ip, is_number, may_fetch, reach},
};

const CONNECT: Duration = Duration::from_secs(5);
/// Connections not used for this long are closed.
const IDLE: Duration = Duration::from_secs(60);
const LONGEST_ADDRESS: usize = 2000;

/// An address that may be asked: `http` or `https`, with a host and nothing about who asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address(Uri);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("this address cannot be used")]
pub struct BadAddress;

impl Address {
    /// # Errors
    ///
    /// Fails when it is not an `http` or `https` address, or carries a user or a password.
    pub fn parse(text: &str) -> Result<Self, BadAddress> {
        if text.len() > LONGEST_ADDRESS {
            return Err(BadAddress);
        }
        let uri = Uri::from_str(text).map_err(|_| BadAddress)?;
        let known = matches!(uri.scheme_str(), Some("http" | "https"));
        let named = uri.authority().is_some_and(|authority| {
            !authority.host().is_empty() && !authority.as_str().contains('@')
        });
        if known && named {
            Ok(Self(uri))
        } else {
            Err(BadAddress)
        }
    }

    #[must_use]
    pub fn is_encrypted(&self) -> bool {
        self.0.scheme_str() == Some("https")
    }

    /// The port, when one is written.
    #[must_use]
    pub fn port(&self) -> Option<u16> {
        self.0.port_u16()
    }

    /// Whether what is sent there cannot be read on the way: encrypted, or never leaving this
    /// machine.
    #[must_use]
    pub fn is_private(&self) -> bool {
        self.is_encrypted() || matches!(self.0.host(), Some("localhost" | "127.0.0.1" | "[::1]"))
    }

    /// Whether a key may be sent there: encrypted, or going no further than this machine or a
    /// private network. A name is judged by what is written, without asking what it stands for.
    #[must_use]
    pub fn may_carry_a_key(&self) -> bool {
        self.is_encrypted() || self.reach() != Reach::World
    }

    /// How far from this machine it is, by what is written.
    #[must_use]
    pub fn reach(&self) -> Reach {
        reach(self.0.host().unwrap_or_default())
    }

    /// Whether it is written as an address of the web at large. A name is judged again by what it
    /// stands for when it is connected to, by [`Http::public`].
    #[must_use]
    pub fn is_of_the_web(&self) -> bool {
        may_fetch(self.0.host().unwrap_or_default(), true)
    }

    /// The host as written, with its brackets when it is an IPv6 address.
    #[must_use]
    pub fn host(&self) -> &str {
        self.0.host().unwrap_or_default()
    }

    /// Whether it is where a cloud tells a machine about itself, secrets included. A name is
    /// judged by what is written; [`Address::resolves_to_metadata`] asks what it stands for.
    #[must_use]
    pub fn is_metadata(&self) -> bool {
        let host = self.0.host().unwrap_or_default();
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        if let Ok(ip) = bare.parse::<IpAddr>() {
            return is_metadata_ip(ip);
        }
        let name = host.trim_end_matches('.').to_ascii_lowercase();
        matches!(name.as_str(), "metadata" | "metadata.google.internal" | "metadata.goog")
            // Written as one number, it may be any of them.
            || is_number(&name)
    }

    /// [`Address::is_metadata`] of every address the name stands for right now.
    pub async fn resolves_to_metadata(&self) -> bool {
        let Some(host) = self.0.host() else {
            return false;
        };
        let port = self.0.port_u16().unwrap_or(443);
        // A name that stands for nothing is found out when it is asked.
        let found = tokio::net::lookup_host((host, port)).await;
        self.is_metadata() || found.is_ok_and(|mut all| all.any(|at| is_metadata_ip(at.ip())))
    }

    /// The address of something under it, like `models` under `https://example.com/v1`.
    #[must_use]
    pub(crate) fn join(&self, part: &str) -> Option<Uri> {
        let base = self.0.to_string();
        let base = base.split('?').next()?.trim_end_matches('/');
        Uri::from_str(&format!("{base}/{part}")).ok()
    }

    /// What an address found in an answer of this one stands for: whole, from the root or beside
    /// it.
    #[must_use]
    pub fn resolve(&self, found: &str) -> Option<Self> {
        if found.contains("://") {
            return Self::parse(found).ok();
        }
        let resolved = if found.starts_with('/') {
            let authority = self.0.authority()?;
            format!("{}://{authority}{found}", self.0.scheme_str()?)
        } else {
            self.join(found)?.to_string()
        };
        Self::parse(&resolved).ok()
    }

    /// The whole of it, which may carry a secret.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.to_string()
    }

    /// The path and query, which is how a server names what it keeps.
    #[must_use]
    pub fn path(&self) -> &str {
        self.0.path_and_query().map_or("/", |path| path.as_str())
    }

    pub(crate) fn uri(&self) -> Uri {
        self.0.clone()
    }
}

/// What came of asking an address once, as far as it can be told why nothing did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reached {
    Status(u16),
    /// The name leads nowhere.
    NoName,
    /// Nothing listens there.
    Closed,
    Slow,
    /// What it shows to be encrypted with cannot be trusted.
    Certificate,
    Unreachable,
}

/// Which failure an error of the client comes from.
fn cause(error: &(dyn std::error::Error + 'static)) -> Reached {
    let mut next = Some(error);
    while let Some(error) = next {
        if error.is::<rustls::Error>() {
            return Reached::Certificate;
        }
        if let Some(error) = error.downcast_ref::<std::io::Error>() {
            // What TLS refuses comes wrapped in one of these.
            if error
                .get_ref()
                .is_some_and(|inner| inner.is::<rustls::Error>())
            {
                return Reached::Certificate;
            }
            match error.kind() {
                std::io::ErrorKind::ConnectionRefused => return Reached::Closed,
                std::io::ErrorKind::TimedOut => return Reached::Slow,
                _ => {}
            }
        }
        next = error.source();
    }
    Reached::Unreachable
}

/// Cheap to clone: the clones share the connections.
#[derive(Debug, Clone)]
pub struct Http(Client<HttpsConnector<HttpConnector<Resolver>>, Full<Bytes>>);

/// Why nothing came back. No part of what was sent is in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Unanswered {
    #[error("the address did not answer")]
    Unreachable,
    #[error("the answer broke off")]
    BrokenOff,
}

impl Http {
    /// # Errors
    ///
    /// Fails when the system has no way to encrypt.
    pub fn new() -> Result<Self, rustls::Error> {
        Self::resolving(Resolver::Any)
    }

    /// For addresses that came from a document of somebody else: a name that looks like one of the
    /// web never leads into a private network, and no name leads to where the cloud keeps keys.
    ///
    /// # Errors
    ///
    /// Fails when the system has no way to encrypt.
    pub fn guarded() -> Result<Self, rustls::Error> {
        Self::resolving(Resolver::Guarded)
    }

    /// For addresses a person typed on a server reached from the web, and those an app gives to be
    /// told at: names only lead to the web.
    ///
    /// # Errors
    ///
    /// Fails when the system has no way to encrypt.
    pub fn public() -> Result<Self, rustls::Error> {
        Self::resolving(Resolver::Public)
    }

    fn resolving(resolver: Resolver) -> Result<Self, rustls::Error> {
        let mut plain = HttpConnector::new_with_resolver(resolver);
        plain.set_connect_timeout(Some(CONNECT));
        plain.set_nodelay(true);
        plain.enforce_http(false);
        let encrypted = HttpsConnectorBuilder::new()
            .with_provider_and_webpki_roots(provider())?
            .https_or_http()
            .enable_http1()
            .wrap_connector(plain);
        let client = Client::builder(TokioExecutor::new())
            .pool_idle_timeout(IDLE)
            .build(encrypted);
        Ok(Self(client))
    }

    /// Asks an address once, to say why it does not answer. Nothing is sent but the request,
    /// nothing is followed, and nothing of the answer is read.
    pub async fn reached(&self, address: &Address, patience: Duration) -> Reached {
        let host = address.host().trim_start_matches('[').trim_end_matches(']');
        let port = address.port().unwrap_or(match address.is_encrypted() {
            true => 443,
            false => 80,
        });
        let named = timeout(patience, tokio::net::lookup_host((host, port))).await;
        if named.is_ok_and(|named| named.is_err()) {
            return Reached::NoName;
        }
        let Ok(request) = Request::builder().uri(address.uri()).body(Full::default()) else {
            return Reached::Unreachable;
        };
        match timeout(patience, self.0.request(request)).await {
            Err(_) => Reached::Slow,
            Ok(Ok(response)) => Reached::Status(response.status().as_u16()),
            Ok(Err(error)) => cause(&error),
        }
    }

    /// The status and at most `limit` bytes of what an address answers, within `patience`.
    /// Nothing is followed. `None` when it did not answer.
    pub async fn look(
        &self,
        address: &Address,
        limit: usize,
        patience: Duration,
    ) -> Option<(u16, Vec<u8>)> {
        self.look_with_key(address, None, limit, patience).await
    }

    /// [`Http::look`], saying who asks with a key.
    pub async fn look_with_key(
        &self,
        address: &Address,
        key: Option<&str>,
        limit: usize,
        patience: Duration,
    ) -> Option<(u16, Vec<u8>)> {
        self.asked(Method::GET, address, key, limit, patience).await
    }

    /// Posts nothing with a key, and gives back what [`Http::look`] does.
    pub async fn post_with_key(
        &self,
        address: &Address,
        key: &str,
        limit: usize,
        patience: Duration,
    ) -> Option<(u16, Vec<u8>)> {
        self.asked(Method::POST, address, Some(key), limit, patience)
            .await
    }

    async fn asked(
        &self,
        method: Method,
        address: &Address,
        key: Option<&str>,
        limit: usize,
        patience: Duration,
    ) -> Option<(u16, Vec<u8>)> {
        let asked = async {
            let mut request = Request::builder().method(method).uri(address.uri());
            if let Some(key) = key {
                let mut value = HeaderValue::from_str(&format!("Bearer {key}")).ok()?;
                value.set_sensitive(true);
                request = request.header(header::AUTHORIZATION, value);
            }
            let request = request.body(Full::default()).ok()?;
            let response = self.send(request).await.ok()?;
            let status = response.status().as_u16();
            let (body, _) = read_body(response.into_body(), limit).await.ok()?;
            Some((status, body))
        };
        timeout(patience, asked).await.ok().flatten()
    }

    /// Posts a form and gives back what is answered as it arrives, when it is a success.
    pub async fn post_form(&self, address: &Address, fields: &[(&str, &str)]) -> Option<Incoming> {
        let request = Request::post(address.uri())
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Full::new(Bytes::from(oauth::form(fields))))
            .ok()?;
        let response = self.send(request).await.ok()?;
        response.status().is_success().then(|| response.into_body())
    }

    /// Posts a message of ours and says whether it was taken: any success, within `patience`.
    /// Nothing of the answer is read, and nothing is followed.
    pub async fn tell(
        &self,
        address: &Address,
        json: Vec<u8>,
        agent: &'static str,
        patience: Duration,
    ) -> bool {
        let Ok(request) = Request::post(address.uri())
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::USER_AGENT, agent)
            .body(Full::new(Bytes::from(json)))
        else {
            return false;
        };
        let answered = timeout(patience, self.send(request)).await;
        answered.is_ok_and(|answered| answered.is_ok_and(|response| response.status().is_success()))
    }

    pub(crate) async fn send(
        &self,
        request: Request<Full<Bytes>>,
    ) -> Result<Response<Incoming>, Unanswered> {
        self.0
            .request(request)
            .await
            .map_err(|_| Unanswered::Unreachable)
    }
}

/// The encryption of every connection this program makes or takes.
#[must_use]
pub fn provider() -> rustls::crypto::CryptoProvider {
    // Deprecated for lacking post-quantum key exchange; the one that has it builds a whole C
    // library, too much for what connectors need today.
    #[expect(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    provider
}

/// The encryption of a connection to a server, whose certificate is checked against the roots of
/// the web. `None` when it cannot be set up.
#[must_use]
pub fn web_encryption() -> Option<Arc<ClientConfig>> {
    static ENCRYPTION: LazyLock<Option<Arc<ClientConfig>>> = LazyLock::new(|| {
        let roots = RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        let config = ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()
            .ok()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Some(Arc::new(config))
    });
    ENCRYPTION.clone()
}

/// Reads at most `limit` bytes of a body. The flag says whether there was more.
pub(crate) async fn read_body(
    mut body: Incoming,
    limit: usize,
) -> Result<(Vec<u8>, bool), Unanswered> {
    let mut read = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| Unanswered::BrokenOff)?;
        if let Some(data) = frame.data_ref() {
            let room = limit - read.len();
            if data.len() > room {
                read.extend_from_slice(&data[..room]);
                return Ok((read, true));
            }
            read.extend_from_slice(data);
        }
    }
    Ok((read, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_web_addresses_without_a_password() {
        for good in [
            "https://example.com/mcp",
            "http://127.0.0.1:9/x?y=1",
            "http://[::1]/",
        ] {
            assert!(Address::parse(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "example.com",
            "/path",
            "ftp://example.com",
            "file:///etc/passwd",
            "https://ana:senha@example.com",
            "https://ana@example.com",
            "https://exa mple.com",
        ] {
            assert_eq!(Address::parse(bad), Err(BadAddress), "{bad}");
        }
    }

    #[test]
    fn a_key_goes_in_the_open_only_to_this_machine_or_a_private_network() -> Result<(), BadAddress>
    {
        for (address, carries) in [
            ("https://example.com", true),
            ("http://localhost:1/", true),
            ("http://127.0.0.1/", true),
            ("http://[::1]:8/", true),
            ("http://10.1.2.3/", true),
            ("http://172.16.0.1/", true),
            ("http://172.31.255.255/", true),
            ("http://192.168.0.2/", true),
            ("http://[fd00::1]/", true),
            ("http://[fe80::1]/", true),
            ("http://[::ffff:10.0.0.1]/", true),
            ("http://printer.local/", true),
            ("http://NAS.Local:80/", true),
            ("http://connector:3000/", true),
            ("http://example.com/", false),
            ("http://8.8.8.8/", false),
            ("http://172.32.0.1/", false),
            ("http://169.254.1.1/", false),
            ("http://[2001:db8::1]/", false),
            ("http://[::ffff:8.8.8.8]/", false),
            ("http://134744072/", false),
            ("http://0x08080808/", false),
            ("http://020000000000/", false),
            ("http://10.0.0.1.example.com/", false),
            ("http://local.example.com/", false),
        ] {
            assert_eq!(
                Address::parse(address)?.may_carry_a_key(),
                carries,
                "{address}"
            );
        }
        Ok(())
    }

    #[test]
    fn where_a_cloud_tells_of_the_machine_is_known() -> Result<(), BadAddress> {
        for (address, metadata) in [
            ("http://169.254.169.254/latest", true),
            ("https://169.254.170.2/", true),
            ("http://[::ffff:169.254.169.254]/", true),
            ("http://[fd00:ec2::254]/", true),
            ("http://100.100.100.200/", true),
            ("http://metadata.google.internal/", true),
            ("http://Metadata/", true),
            ("http://2852039166/", true),
            ("http://127.0.0.1/", false),
            ("http://192.168.0.2/", false),
            ("https://example.com/", false),
        ] {
            assert_eq!(
                Address::parse(address)?.is_metadata(),
                metadata,
                "{address}"
            );
        }
        assert_eq!(
            Address::parse("http://localhost:1/v1/")?
                .join("models")
                .map(|uri| uri.to_string()),
            Some("http://localhost:1/v1/models".to_owned())
        );
        Ok(())
    }

    #[test]
    fn only_encrypted_or_local_is_private() -> Result<(), BadAddress> {
        for (address, private) in [
            ("https://example.com", true),
            ("http://localhost:1/", true),
            ("http://127.0.0.1/", true),
            ("http://[::1]:8/", true),
            ("http://example.com", false),
            ("http://127.0.0.1.example.com", false),
            ("http://192.168.0.2", false),
        ] {
            assert_eq!(Address::parse(address)?.is_private(), private, "{address}");
        }
        Ok(())
    }
}
