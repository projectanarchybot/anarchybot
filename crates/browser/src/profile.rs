//! Which cookies a use of the browser has, and by which way it goes out. A way of the person's is
//! only ever a tunnel to an address already checked, so that it resolves no name and reaches
//! nothing the wall would not: when it fails, nothing goes out.

use std::{fmt, net::SocketAddr, time::Duration};

use anarchy_tools::web_encryption;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpStream, lookup_host},
    time::timeout,
};
use tokio_rustls::{TlsConnector, rustls::pki_types::ServerName};

use crate::address::{Place, place};

const WITHIN: Duration = Duration::from_secs(15);
/// A proxy that answers with more than this answers something else.
const LONGEST_ANSWER: usize = 8 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    /// Its name among the folders, when it is not the one each bot has for itself.
    pub shared: Option<String>,
    /// The one person it is of, when nobody else may see it.
    pub only: Option<String>,
    pub proxy: Option<Proxy>,
    /// Another computer of the account whose internet it goes out by.
    pub home: Option<HomeWay>,
    /// A certificate may be lent to it, so the wall must be able to answer for a site.
    pub certificate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeWay {
    /// The key the account knows it by.
    pub key: String,
    /// What the person calls it.
    pub name: String,
    /// When it does not answer, goes out by the connection of this server.
    pub or_here: bool,
}

/// Another address to go out by.
#[derive(Clone, PartialEq, Eq)]
pub struct Proxy {
    /// As `http://host:port` or `https://host:port`.
    pub address: String,
    pub user: Option<String>,
    pub password: Option<String>,
    /// Whether it may be on this computer or its network, which only the owner of the
    /// installation chooses.
    pub local: bool,
}

impl fmt::Debug for Proxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Proxy")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

/// What a connection is made of, whatever way it went.
pub trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<S: AsyncRead + AsyncWrite + Unpin + Send> Stream for S {}
pub type Reached = Box<dyn Stream>;

/// Whether it is secured, its host and its port, when the text is the address of a proxy and no
/// more than that.
#[must_use]
pub fn proxy_address(address: &str) -> Option<(bool, &str, u16)> {
    let (secured, rest) = match address.split_once("://")? {
        ("http", rest) => (false, rest),
        ("https", rest) => (true, rest),
        _ => return None,
    };
    let (host, port) = rest.strip_suffix('/').unwrap_or(rest).rsplit_once(':')?;
    let host = host
        .strip_prefix('[')
        .map_or(Some(host), |host| host.strip_suffix(']'))?;
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b".-:".contains(&byte);
    let port = port.parse().ok().filter(|port| *port > 0)?;
    (!host.is_empty() && host.bytes().all(plain)).then_some((secured, host, port))
}

impl Proxy {
    /// Whether its address is one, and stands only for places it may be at.
    pub async fn is_reachable(&self) -> bool {
        let Some((_, host, port)) = proxy_address(&self.address) else {
            return false;
        };
        let found = timeout(WITHIN, lookup_host((host, port))).await;
        let Ok(Ok(mut found)) = found else {
            return false;
        };
        found.all(|one| self.may_be(one))
    }

    /// A connection to `to` through it.
    pub(crate) async fn tunnel(&self, to: SocketAddr) -> Option<Reached> {
        timeout(WITHIN, self.open(to)).await.ok()?
    }

    async fn open(&self, to: SocketAddr) -> Option<Reached> {
        let (secured, host, port) = proxy_address(&self.address)?;
        let mut found = lookup_host((host, port)).await.ok()?;
        let at = found.find(|one| self.may_be(*one))?;
        let stream = TcpStream::connect(at).await.ok()?;
        let mut stream: Reached = if secured {
            let name = ServerName::try_from(host.to_owned()).ok()?;
            let secure = TlsConnector::from(web_encryption()?);
            Box::new(secure.connect(name, stream).await.ok()?)
        } else {
            Box::new(stream)
        };
        let mut asked = format!("CONNECT {to} HTTP/1.1\r\nHost: {to}\r\n");
        if let Some(user) = &self.user {
            let password = self.password.as_deref().unwrap_or_default();
            let proof = STANDARD.encode(format!("{user}:{password}"));
            asked.push_str(&format!("Proxy-Authorization: Basic {proof}\r\n"));
        }
        asked.push_str("\r\n");
        stream.write_all(asked.as_bytes()).await.ok()?;
        // One byte at a time: what comes after the answer is of who asked.
        let mut answer = Vec::new();
        while !answer.ends_with(b"\r\n\r\n") && answer.len() < LONGEST_ANSWER {
            answer.push(stream.read_u8().await.ok()?);
        }
        let status = answer.split(|byte| *byte == b' ').nth(1);
        (status == Some(b"200".as_slice())).then_some(stream)
    }

    /// Never the addresses of cloud machines, and this computer and its network only when the
    /// owner chose it.
    fn may_be(&self, at: SocketAddr) -> bool {
        let ip = at.ip().to_canonical();
        let linked = match ip {
            std::net::IpAddr::V4(ip) => ip.is_link_local(),
            std::net::IpAddr::V6(ip) => ip.is_unicast_link_local(),
        };
        !linked && !ip.is_multicast() && (self.local || place(ip) == Place::Public)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::proxy_address;

    #[test]
    fn only_the_address_of_a_proxy_is_taken_as_one() -> Result<()> {
        ensure!(
            proxy_address("https://out.example.com:8080") == Some((true, "out.example.com", 8080))
        );
        ensure!(proxy_address("http://[2001:db8::1]:3128/") == Some((false, "2001:db8::1", 3128)));
        for other in [
            "out.example.com:8080",
            "socks5://out.example.com:1080",
            "http://out.example.com",
            "http://user:pass@out.example.com:8080",
            "http://out.example.com:8080/path",
            "http://:8080",
            "http://a b:80",
        ] {
            ensure!(proxy_address(other).is_none(), "{other}");
        }
        Ok(())
    }
}
