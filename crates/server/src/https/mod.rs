//! HTTPS by the program itself, with no proxy in front: a certificate for one name or one address
//! of the internet, from an authority or from files of the person, and the two ports that serve it.

mod authority;
mod certificate;
mod dns;
mod listen;
mod record;

use std::{
    net::IpAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use anarchy_tools::is_public;
use anyhow::{Result, ensure};
use instant_acme::LetsEncrypt;
use rustls::pki_types::DnsName;

pub(crate) use authority::trusted;
pub(crate) use certificate::{Certificates, FOLDER, Report, current, keep};
pub(crate) use dns::{Dns, Step};
pub(crate) use listen::{Ports, Visitors, bind, everywhere};
pub(crate) use record::read as recorded_keys;

/// How soon a certificate that was not had is asked for again, and files are looked at again.
const RETRY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct Https {
    /// The name people type, or the address in numbers, and the only one the certificate is for.
    pub name: String,
    pub port: u16,
    /// Only sends to `port`, when it can be had.
    pub plain_port: u16,
    pub certificate: CertificateSource,
    /// The first wait after a certificate is not had; later ones are longer.
    pub retry: Duration,
    /// Between telling who asks the authority and asking it, for whoever publishes in the DNS
    /// that only that account may.
    pub settle: Duration,
    /// The folder where the public key of every certificate asked for is written down before it
    /// is asked, for whoever watches that no other was made for the name.
    pub record: Option<PathBuf>,
    /// Who puts in the DNS what an authority checks the name by. Without one, the authority
    /// checks it over port 443.
    pub(crate) dns: Option<Dns>,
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
    /// Fails when `name` is not a name like `team.example.com` nor an address like `203.0.113.5`,
    /// and when it is an address no authority gives a certificate for.
    pub fn new(name: &str, files: Option<(&Path, &Path)>) -> Result<Self> {
        let name = name.trim_end_matches('.').to_ascii_lowercase();
        let name = if let Some(address) = numbers(&name) {
            ensure!(
                files.is_some() || is_public(address),
                "{address} is not an address of the internet: nobody gives a certificate for it"
            );
            address.to_string()
        } else {
            let named = DnsName::try_from(name.as_str()).is_ok();
            ensure!(named, "{name} is not like team.example.com or 203.0.113.5");
            name
        };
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
            settle: Duration::ZERO,
            record: None,
            dns: None,
        })
    }

    /// The address people reach the server at, as browsers write it.
    pub(crate) fn origin(&self) -> String {
        let host = match numbers(&self.name) {
            Some(IpAddr::V6(address)) => format!("[{address}]"),
            _ => self.name.clone(),
        };
        format!("https://{}", authority(&host, self.port))
    }
}

/// `host` and `port` as an address has them, where the usual port is left out.
pub(crate) fn authority(host: &str, port: u16) -> String {
    match port {
        443 => host.to_owned(),
        port => format!("{host}:{port}"),
    }
}

/// The address `name` is, when it is one in numbers. One of IPv6 may come between brackets.
fn numbers(name: &str) -> Option<IpAddr> {
    let inside = name
        .strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'));
    let address: IpAddr = inside.unwrap_or(name).parse().ok()?;
    Some(address.to_canonical())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_and_an_address_are_written_as_browsers_do() -> Result<()> {
        for (given, origin) in [
            ("Team.example.com.", "https://team.example.com"),
            ("8.8.8.8", "https://8.8.8.8"),
            ("[2606:4700:0::1111]", "https://[2606:4700::1111]"),
            ("2606:4700::1111", "https://[2606:4700::1111]"),
        ] {
            assert_eq!(Https::new(given, None)?.origin(), origin);
        }
        for refused in [
            "192.168.0.10",
            "127.0.0.1",
            "::1",
            "a team",
            "https://a.b",
            "",
        ] {
            assert!(Https::new(refused, None).is_err(), "{refused}");
        }
        // With a certificate of the person, an address of the house too.
        let files = Some((Path::new("chain.pem"), Path::new("key.pem")));
        assert_eq!(
            Https::new("192.168.0.10", files)?.origin(),
            "https://192.168.0.10"
        );
        Ok(())
    }
}
