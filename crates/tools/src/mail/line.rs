//! A connection to a server that speaks by lines: opened through the wall, encrypted, and
//! bounded in size and time.

use std::{sync::Arc, sync::LazyLock, time::Duration};

use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::{TcpStream, lookup_host},
    time::timeout,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore, pki_types::ServerName},
};

use super::{Endpoint, MailError};
use crate::{
    http::provider,
    wall::{Reach, Resolver, may_fetch, reach},
};

/// For one line or piece.
const PATIENCE: Duration = Duration::from_secs(20);
const CONNECT: Duration = Duration::from_secs(10);
const LONGEST_LINE: u64 = 64 * 1024;

/// The certificate of every server is checked against the roots of the web.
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

pub(super) trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

/// A connection, and how it may go on.
pub(super) struct Lines {
    stream: BufReader<Box<dyn Stream>>,
    host: String,
    /// Encrypted, or going no further than this machine.
    pub(super) encrypted: bool,
    pub(super) may_stay_plain: bool,
}

/// Only a server of this machine, by name and by address, is spoken to in the open.
fn may_stay_plain(host: &str, loopback: bool) -> bool {
    reach(host) == Reach::Machine && loopback
}

fn bare(host: &str) -> &str {
    host.trim_start_matches('[').trim_end_matches(']')
}

impl Lines {
    /// Connects, encrypted from the start on the ports that are so. With `public_only`, for a
    /// server reached from the web, nothing but the web is reached.
    pub(super) async fn connect(at: &Endpoint, public_only: bool) -> Result<Self, MailError> {
        if !may_fetch(&at.host, public_only) {
            return Err(MailError::Forbidden);
        }
        let wall = if public_only {
            Resolver::Public
        } else {
            Resolver::Guarded
        };
        let found = timeout(CONNECT, lookup_host((bare(&at.host), at.port))).await;
        let found: Vec<_> = found
            .map_err(|_| MailError::Unreachable)?
            .map_err(|_| MailError::Unreachable)?
            .collect();
        // One that may not is enough: which of them is used is not ours to choose.
        if !found.iter().all(|one| wall.may(&at.host, one.ip())) {
            return Err(MailError::Forbidden);
        }
        let connected = async {
            for address in found {
                if let Ok(stream) = TcpStream::connect(address).await {
                    return Some((stream, address));
                }
            }
            None
        };
        let (stream, address) = timeout(CONNECT, connected)
            .await
            .ok()
            .flatten()
            .ok_or(MailError::Unreachable)?;
        // Short commands that wait for their answer.
        let _ = stream.set_nodelay(true);
        let lines = Self {
            stream: BufReader::new(Box::new(stream)),
            host: at.host.clone(),
            encrypted: false,
            may_stay_plain: may_stay_plain(&at.host, address.ip().is_loopback()),
        };
        if at.is_encrypted_from_the_start() {
            lines.encrypt().await
        } else {
            Ok(lines)
        }
    }

    /// Turns the connection into an encrypted one, before anything else is said.
    pub(super) async fn encrypt(self) -> Result<Self, MailError> {
        // What came before the encryption would be read as if it had come within it.
        if !self.stream.buffer().is_empty() {
            return Err(MailError::Insecure);
        }
        let config = ENCRYPTION.clone().ok_or(MailError::Insecure)?;
        let name =
            ServerName::try_from(bare(&self.host).to_owned()).map_err(|_| MailError::Forbidden)?;
        let handshake = TlsConnector::from(config).connect(name, self.stream.into_inner());
        let stream = timeout(PATIENCE, handshake)
            .await
            .map_err(|_| MailError::Unreachable)?
            .map_err(|_| MailError::Insecure)?;
        Ok(Self {
            stream: BufReader::new(Box::new(stream)),
            encrypted: true,
            ..self
        })
    }

    /// Fails unless what is said next cannot be read on the way. To be asked before a password.
    pub(super) fn private(&self) -> Result<(), MailError> {
        if self.encrypted || self.may_stay_plain {
            Ok(())
        } else {
            Err(MailError::Insecure)
        }
    }

    /// The next line, without its end.
    pub(super) async fn line(&mut self) -> Result<String, MailError> {
        let mut line = Vec::new();
        let mut limited = (&mut self.stream).take(LONGEST_LINE);
        let read = timeout(PATIENCE, limited.read_until(b'\n', &mut line)).await;
        read.map_err(|_| MailError::Unreachable)?
            .map_err(|_| MailError::Unreachable)?;
        if line.pop() != Some(b'\n') {
            return Err(MailError::Unreadable);
        }
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        Ok(String::from_utf8_lossy(&line).into_owned())
    }

    /// The next `length` bytes.
    pub(super) async fn exact(&mut self, length: usize) -> Result<Vec<u8>, MailError> {
        let mut read = vec![0; length];
        timeout(PATIENCE, self.stream.read_exact(&mut read))
            .await
            .map_err(|_| MailError::Unreachable)?
            .map_err(|_| MailError::Unreachable)?;
        Ok(read)
    }

    pub(super) async fn send(&mut self, bytes: &[u8]) -> Result<(), MailError> {
        let sent = async {
            self.stream.write_all(bytes).await?;
            self.stream.flush().await
        };
        timeout(PATIENCE, sent)
            .await
            .map_err(|_| MailError::Unreachable)?
            .map_err(|_| MailError::Unreachable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_server_of_this_machine_is_spoken_to_in_the_open() {
        assert!(may_stay_plain("127.0.0.1", true));
        assert!(may_stay_plain("localhost", true));
        for (host, loopback) in [
            ("imap.example.com", false),
            // A name of the web that stands for this machine is not trusted for it.
            ("imap.example.com", true),
            ("192.168.1.5", false),
            ("nas.local", false),
            ("localhost", false),
        ] {
            assert!(!may_stay_plain(host, loopback), "{host} {loopback}");
        }
    }
}
