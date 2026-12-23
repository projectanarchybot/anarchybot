//! HTTPS by the program itself, with no proxy in front: a certificate for one name, from an
//! authority or from files of the person, and the two ports that serve it.

mod authority;
mod certificate;
mod listen;

use std::{
    net::IpAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Result, ensure};
use instant_acme::LetsEncrypt;
use rustls::pki_types::DnsName;

pub(crate) use certificate::{Certificates, Problem, Report, current};
pub(crate) use listen::{Ports, bind};

/// How soon a certificate that was not had is asked for again, and files are looked at again.
const RETRY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct Https {
    /// The name people type, and the only one the certificate is for.
    pub name: String,
    pub port: u16,
    /// Only sends to `port`, when it can be had.
    pub plain_port: u16,
    pub certificate: CertificateSource,
    /// The first wait after a certificate is not had; later ones are longer.
    pub retry: Duration,
}

#[derive(Debug, Clone)]
pub enum CertificateSource {
    /// An authority of the ACME protocol.
    Authority {
        directory: String,
        /// The certificate that signs the authority itself, when no known one does.
        root: Option<PathBuf>,
    },
    /// The certificate chain and its key, read again when the files change.
    Files { chain: PathBuf, key: PathBuf },
}

impl Https {
    /// For `name` on the usual ports, with a certificate of Let's Encrypt, or the one of `files`.
    ///
    /// # Errors
    ///
    /// Fails when `name` is not a name like `team.example.com`.
    pub fn new(name: &str, files: Option<(&Path, &Path)>) -> Result<Self> {
        let name = name.trim_end_matches('.').to_ascii_lowercase();
        let named = DnsName::try_from(name.as_str()).is_ok() && name.parse::<IpAddr>().is_err();
        ensure!(named, "{name} is not a name like team.example.com");
        Ok(Self {
            name,
            port: 443,
            plain_port: 80,
            certificate: match files {
                Some((chain, key)) => CertificateSource::Files {
                    chain: chain.to_owned(),
                    key: key.to_owned(),
                },
                None => CertificateSource::Authority {
                    directory: LetsEncrypt::Production.url().to_owned(),
                    root: None,
                },
            },
            retry: RETRY,
        })
    }

    /// The address people reach the server at, as browsers write it.
    pub(crate) fn origin(&self) -> String {
        match self.port {
            443 => format!("https://{}", self.name),
            port => format!("https://{}:{port}", self.name),
        }
    }
}
