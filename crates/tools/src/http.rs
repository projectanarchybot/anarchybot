//! One HTTP client for everything this crate asks of the network: rustls with its own roots,
//! connections kept and reused, and nothing followed by itself, so that a key only ever goes to
//! the address it was given for.

use std::{str::FromStr, time::Duration};

use http_body_util::{BodyExt, Full};
use hyper::{Request, Response, Uri, body::Bytes, body::Incoming};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::TokioExecutor,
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

    /// Whether what is sent there cannot be read on the way: encrypted, or never leaving this
    /// machine.
    #[must_use]
    pub fn is_private(&self) -> bool {
        self.0.scheme_str() == Some("https")
            || matches!(self.0.host(), Some("localhost" | "127.0.0.1" | "[::1]"))
    }

    pub(crate) fn uri(&self) -> Uri {
        self.0.clone()
    }
}

/// Cheap to clone: the clones share the connections.
#[derive(Debug, Clone)]
pub struct Http(Client<HttpsConnector<HttpConnector>, Full<Bytes>>);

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
        let mut plain = HttpConnector::new();
        plain.set_connect_timeout(Some(CONNECT));
        plain.set_nodelay(true);
        plain.enforce_http(false);
        // Deprecated for lacking post-quantum key exchange; the one that has it builds a whole C
        // library, too much for what connectors need today.
        #[expect(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let encrypted = HttpsConnectorBuilder::new()
            .with_provider_and_webpki_roots(provider)?
            .https_or_http()
            .enable_http1()
            .wrap_connector(plain);
        let client = Client::builder(TokioExecutor::new())
            .pool_idle_timeout(IDLE)
            .build(encrypted);
        Ok(Self(client))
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
