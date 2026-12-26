//! The certificate in use, what answers the authority that checks the name, and what went wrong
//! the last time a newer one was looked for.

use std::{
    fmt, fs,
    io::Write,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{Arc, PoisonError, RwLock},
    time::{Duration, SystemTime},
};

use anarchy_platform::files;
use anarchy_tools::provider;
use anyhow::{Context, Result};
use jiff::{civil::DateTime, tz::TimeZone};
use rcgen::{
    CertificateParams, CertificateSigningRequest, CustomExtension, DistinguishedName, KeyPair,
    PKCS_ECDSA_P384_SHA384, PublicKeyData,
};
use rustls::{
    ServerConfig,
    client::verify_server_name,
    pki_types::{CertificateDer, PrivateKeyDer, ServerName, pem::PemObject},
    server::ParsedCertificate,
    sign::{CertifiedKey, SingleCertAndKey},
};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use super::{CertificateSource, Dns, Https, authority, numbers, record};

/// Inside the data folder: in no backup and no export, and only the server reads it.
pub(crate) const FOLDER: &str = "tls";
/// The key and the chain an authority gave, in one file so that they are never apart.
const KEPT: &str = "certificate.pem";
/// The protocol of the check of a name by the certificate itself (RFC 8737).
pub(super) const PROVING: &[u8] = b"acme-tls/1";
const HTTP: &[u8] = b"http/1.1";
const DAY: u64 = 24 * 60 * 60;

/// Why the certificate in use is not being replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Problem {
    /// The authority could not reach port 443 of this computer.
    Port,
    /// The name does not lead here, or the certificate is for another.
    Name,
    Refused,
    /// The authority did not answer.
    Unreachable,
    /// The files given could not be used.
    Files,
}

/// How the certificate is, for whoever watches over the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Report {
    /// Until it ends, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) days: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) problem: Option<Problem>,
}

impl fmt::Display for Report {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.days {
            Some(days) => write!(out, "ends in {days} days")?,
            None => out.write_str("none yet")?,
        }
        let Some(problem) = self.problem else {
            return Ok(());
        };
        let why = match problem {
            Problem::Port => "port 443 could not be reached",
            Problem::Name => "the name does not lead here",
            Problem::Refused => "it was refused",
            Problem::Unreachable => "the authority did not answer",
            Problem::Files => "the files cannot be used",
        };
        write!(out, "; not renewed: {why}")
    }
}

#[derive(Clone)]
struct Serving {
    config: Arc<ServerConfig>,
    starts: SystemTime,
    ends: SystemTime,
}

pub(crate) struct Certificates {
    pub(super) name: String,
    /// The name, when it is an address in numbers.
    pub(super) address: Option<IpAddr>,
    serving: RwLock<Option<Serving>>,
    proving: RwLock<Option<Arc<ServerConfig>>>,
    problem: RwLock<Option<Problem>>,
    /// The account at the authority, once there is one.
    account: RwLock<Option<String>>,
    /// Where every key asked for is written down, when someone watches.
    record: Option<PathBuf>,
    /// When the name is checked by the DNS.
    pub(super) dns: Option<Dns>,
}

/// What is read or written under these locks is whole at every moment.
fn read<T: Clone>(lock: &RwLock<T>) -> T {
    lock.read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn write<T>(lock: &RwLock<T>, value: T) {
    *lock.write().unwrap_or_else(PoisonError::into_inner) = value;
}

impl Certificates {
    /// Whether a greeting for `asked` is for us. An address is never named in one (RFC 6066),
    /// except by the authority, which names it backwards (RFC 8738).
    pub(super) fn answers(&self, asked: Option<&str>, proving: bool) -> bool {
        let named = |name: &str| asked.is_some_and(|asked| asked.eq_ignore_ascii_case(name));
        match self.address {
            None => named(&self.name),
            Some(address) if proving => named(&backwards(address)),
            Some(_) => asked.is_none(),
        }
    }

    pub(crate) fn account(&self) -> Option<String> {
        read(&self.account)
    }

    pub(super) fn held_by(&self, account: &str) {
        write(&self.account, Some(account.to_owned()));
    }

    /// A new key for a certificate of the name, written down before the certificate is asked
    /// for, and the request that asks for it.
    pub(super) fn asking(&self) -> Result<(KeyPair, CertificateSigningRequest)> {
        let mut params = CertificateParams::new([self.name.clone()])?;
        params.distinguished_name = DistinguishedName::new();
        let key = KeyPair::generate_for(&PKCS_ECDSA_P384_SHA384)?;
        if let Some(folder) = &self.record {
            record::add(folder, &key.subject_public_key_info())?;
        }
        let request = params.serialize_request(&key)?;
        Ok((key, request))
    }

    pub(super) fn serving(&self) -> Option<Arc<ServerConfig>> {
        read(&self.serving).map(|serving| serving.config)
    }

    pub(super) fn proving(&self) -> Option<Arc<ServerConfig>> {
        read(&self.proving)
    }

    /// Makes what shows the authority that whoever asked for the name answers at it.
    pub(super) fn prove(&self, digest: &[u8]) -> Result<()> {
        let mut params = CertificateParams::new([self.name.clone()])?;
        params.custom_extensions = vec![CustomExtension::new_acme_identifier(digest)];
        let key = KeyPair::generate()?;
        let certificate = params.self_signed(&key)?;
        let key = PrivateKeyDer::try_from(key.serialize_der()).map_err(anyhow::Error::msg)?;
        // Put together unchecked: the check of `from_der` refuses the critical extension of ACME.
        let key = provider().key_provider.load_private_key(key)?;
        let shown = CertifiedKey::new(vec![certificate.der().clone()], key);
        let config = configured(shown, PROVING)?;
        write(&self.proving, Some(Arc::new(config)));
        Ok(())
    }

    pub(super) fn proven(&self) {
        write(&self.proving, None);
        if let Some(dns) = &self.dns {
            dns.over();
        }
    }

    /// Serves this one from now on. `pem` holds the chain, and `key` its key.
    pub(super) fn install(&self, pem: &[u8], key: &[u8]) -> Result<()> {
        let chain: Vec<_> = CertificateDer::pem_slice_iter(pem)
            .collect::<Result<_, _>>()
            .context("not a certificate")?;
        let first = chain.first().context("not a certificate")?;
        let (starts, ends) = validity(first).context("a certificate with no dates")?;
        let named = self.covers(first);
        let key = PrivateKeyDer::from_pem_slice(key).context("not a key")?;
        let config = CertifiedKey::from_der(chain, key, &provider())
            .and_then(|shown| configured(shown, HTTP))
            .context("the key is not of the certificate")?;
        let config = Arc::new(config);
        write(
            &self.serving,
            Some(Serving {
                config,
                starts,
                ends,
            }),
        );
        write(&self.problem, (!named).then_some(Problem::Name));
        if !named {
            tracing::warn!(name = self.name, "the certificate is for another name");
        }
        Ok(())
    }

    fn covers(&self, certificate: &CertificateDer<'_>) -> bool {
        let name = ServerName::try_from(self.name.as_str());
        let parsed = ParsedCertificate::try_from(certificate);
        matches!((name, parsed), (Ok(name), Ok(parsed)) if verify_server_name(&parsed, &name).is_ok())
    }

    pub(super) fn failed(&self, problem: Problem) {
        write(&self.problem, Some(problem));
    }

    /// How long until a newer one is due, long before the end: two thirds of its life. `None`
    /// when it is due now, or there is none.
    pub(super) fn renews_in(&self) -> Option<Duration> {
        let serving = read(&self.serving)?;
        let life = serving.ends.duration_since(serving.starts).ok()?;
        let due = serving.starts.checked_add(life / 3 * 2)?;
        due.duration_since(SystemTime::now()).ok()
    }

    pub(crate) fn report(&self) -> Report {
        let left = |serving: Serving| {
            let left = serving.ends.duration_since(SystemTime::now());
            left.map_or(0, |left| left.as_secs() / DAY)
        };
        Report {
            days: read(&self.serving).map(left),
            problem: read(&self.problem),
        }
    }
}

/// The certificate for the name of `https`, kept current until `stop`, with what is kept of it in
/// `folder`.
///
/// # Errors
///
/// Fails when the files given cannot be used.
pub(crate) fn current(
    https: &Https,
    folder: PathBuf,
    stop: CancellationToken,
) -> Result<(Arc<Certificates>, impl Future<Output = ()> + Send + use<>)> {
    let certificates = Arc::new(Certificates {
        name: https.name.clone(),
        address: numbers(&https.name),
        serving: RwLock::default(),
        proving: RwLock::default(),
        problem: RwLock::default(),
        account: RwLock::default(),
        record: https.record.clone(),
        dns: https.dns.clone(),
    });
    let authority = match &https.certificate {
        CertificateSource::Files { chain, key } => {
            load(&certificates, chain, key)?;
            None
        }
        CertificateSource::Authority { directory, root } => {
            files::create_private_folder(&folder)
                .context("could not keep a folder for the certificate")?;
            let kept = folder.join(KEPT);
            // One for another name, from a start with another, is not served: a new one is due.
            if let Ok(pem) = fs::read(&kept)
                && first_of(&pem).is_some_and(|first| certificates.covers(&first))
                && let Err(error) = certificates.install(&pem, &pem)
            {
                tracing::warn!(%error, "the certificate kept cannot be used");
            }
            if let Some(account) = authority::kept_account(&folder) {
                certificates.held_by(&account);
            }
            Some(authority::Authority::new(
                directory,
                root.as_deref(),
                folder,
            )?)
        }
    };
    let keeping = {
        let (certificates, source) = (Arc::clone(&certificates), https.certificate.clone());
        let (retry, settle) = (https.retry, https.settle);
        async move {
            let work = async {
                match (authority, source) {
                    (Some(authority), _) => authority.keep(&certificates, retry, settle).await,
                    (None, CertificateSource::Files { chain, key }) => {
                        follow(&certificates, &chain, &key, retry).await;
                    }
                    (None, CertificateSource::Authority { .. }) => {}
                }
            };
            stop.run_until_cancelled(work).await;
        }
    };
    Ok((certificates, keeping))
}

/// The name of an address in the tree of addresses.
fn backwards(address: IpAddr) -> String {
    match address {
        IpAddr::V4(address) => {
            let [first, second, third, last] = address.octets();
            format!("{last}.{third}.{second}.{first}.in-addr.arpa")
        }
        IpAddr::V6(address) => {
            let halves = address.octets().into_iter().rev();
            let halves = halves.flat_map(|byte| [byte & 0xf, byte >> 4]);
            let digits = halves.filter_map(|half| char::from_digit(u32::from(half), 16));
            let mut name: String = digits.flat_map(|digit| [digit, '.']).collect();
            name.push_str("ip6.arpa");
            name
        }
    }
}

fn first_of(pem: &[u8]) -> Option<CertificateDer<'static>> {
    CertificateDer::pem_slice_iter(pem).next()?.ok()
}

fn load(certificates: &Certificates, chain: &Path, key: &Path) -> Result<()> {
    let read =
        |file: &Path| fs::read(file).with_context(|| format!("could not read {}", file.display()));
    certificates.install(&read(chain)?, &read(key)?)
}

/// Reads the files of the person again when they change.
async fn follow(certificates: &Certificates, chain: &Path, key: &Path, every: Duration) {
    let changed = |file: &Path| files::changed_at(&fs::metadata(file).ok()?);
    let mut seen = (changed(chain), changed(key));
    loop {
        tokio::time::sleep(every).await;
        let now = (changed(chain), changed(key));
        if now == seen {
            continue;
        }
        seen = now;
        match load(certificates, chain, key) {
            Ok(()) => tracing::info!("the new certificate is in use"),
            // Halfway through being replaced, the next look finds the rest.
            Err(error) => {
                tracing::warn!(error = %format!("{error:#}"), "the certificate was not replaced");
                certificates.failed(Problem::Files);
            }
        }
    }
}

/// Writes a file of `folder` only the server reads, in place of the old one at once.
pub(crate) fn keep(folder: &Path, name: &str, contents: &[u8]) -> Result<()> {
    let kept = folder.join(name);
    let new: PathBuf = folder.join(format!("{name}.new"));
    let mut file = files::private_options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&new)?;
    file.write_all(contents)?;
    file.sync_all()?;
    fs::rename(new, &kept)?;
    files::sync_folder_of(&kept)?;
    Ok(())
}

/// Keeps what an authority gave, to serve after the next start too.
pub(super) fn keep_certificate(folder: &Path, key: &str, chain: &str) -> Result<()> {
    keep(folder, KEPT, format!("{key}{chain}").as_bytes())
}

/// TLS 1.2 and 1.3, speaking `protocol`.
fn configured(shown: CertifiedKey, protocol: &[u8]) -> Result<ServerConfig, rustls::Error> {
    let mut config = ServerConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(SingleCertAndKey::from(shown)));
    config.alpn_protocols = vec![protocol.to_vec()];
    Ok(config)
}

/// The tags of DER used in a certificate.
const SEQUENCE: u8 = 0x30;
const VERSION: u8 = 0xa0;
const UTC_TIME: u8 = 0x17;
const GENERALIZED_TIME: u8 = 0x18;

/// When a certificate starts and ends. Only its dates are read here: reading the rest is the work
/// of the TLS library, which does not tell them.
fn validity(certificate: &[u8]) -> Option<(SystemTime, SystemTime)> {
    let (_, certificate, _) = der(certificate).filter(|(tag, ..)| *tag == SEQUENCE)?;
    let (_, mut body, _) = der(certificate).filter(|(tag, ..)| *tag == SEQUENCE)?;
    let (tag, _, after) = der(body)?;
    if tag == VERSION {
        body = after;
    }
    // The serial number, the way it is signed and who signed it.
    for _ in 0..3 {
        body = der(body)?.2;
    }
    let (_, validity, _) = der(body).filter(|(tag, ..)| *tag == SEQUENCE)?;
    let (starts_as, starts, rest) = der(validity)?;
    let (ends_as, ends, _) = der(rest)?;
    Some((time(starts_as, starts)?, time(ends_as, ends)?))
}

/// The tag and the contents of the first value, and what follows it.
fn der(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let [tag, first, rest @ ..] = input else {
        return None;
    };
    let (length, rest) = if *first < 0x80 {
        (usize::from(*first), rest)
    } else {
        let bytes = usize::from(*first & 0x7f);
        if !(1..=3).contains(&bytes) {
            return None;
        }
        let (length, rest) = rest.split_at_checked(bytes)?;
        let length = length
            .iter()
            .fold(0, |all, byte| all << 8 | usize::from(*byte));
        (length, rest)
    };
    let (contents, after) = rest.split_at_checked(length)?;
    Some((*tag, contents, after))
}

fn time(tag: u8, written: &[u8]) -> Option<SystemTime> {
    let written = std::str::from_utf8(written).ok()?;
    let century = match tag {
        // Two digits of the year: from 50 on, of the last century.
        UTC_TIME if written.get(..2)? < "50" => "20",
        UTC_TIME => "19",
        GENERALIZED_TIME => "",
        _ => return None,
    };
    let whole = format!("{century}{written}");
    let time = DateTime::strptime("%Y%m%d%H%M%SZ", whole).ok()?;
    TimeZone::UTC.to_timestamp(time).ok()?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use anyhow::Context;
    use rcgen::date_time_ymd;

    use super::*;

    #[test]
    fn an_address_is_named_backwards() -> Result<()> {
        assert_eq!(
            backwards("203.0.113.5".parse()?),
            "5.113.0.203.in-addr.arpa"
        );
        assert_eq!(
            backwards("2001:db8::1".parse()?),
            format!("1.{}8.b.d.0.1.0.0.2.ip6.arpa", "0.".repeat(23))
        );
        Ok(())
    }

    /// What the authority is asked and what the public records show name the key alike.
    #[test]
    fn a_key_is_named_the_same_from_the_pair_and_from_its_certificate() -> Result<()> {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P384_SHA384)?;
        let params = CertificateParams::new(["team.example.com".to_owned()])?;
        let certificate = params.self_signed(&key)?;

        let parsed = ParsedCertificate::try_from(certificate.der())?;

        assert_eq!(
            record::digest(&parsed.subject_public_key_info()),
            record::digest(&key.subject_public_key_info())
        );
        Ok(())
    }

    #[test]
    fn the_dates_of_a_certificate_are_read() -> Result<()> {
        // One year is written with two digits, the other with four.
        let mut params = CertificateParams::new(["team.example.com".to_owned()])?;
        params.not_before = date_time_ymd(2026, 3, 1);
        params.not_after = date_time_ymd(2051, 3, 1);
        let certificate = params.self_signed(&KeyPair::generate()?)?;

        let (starts, ends) = validity(certificate.der()).context("no dates")?;

        let seconds = |time: SystemTime| time.duration_since(SystemTime::UNIX_EPOCH);
        assert_eq!(seconds(starts)?.as_secs(), 1_772_323_200);
        assert_eq!(seconds(ends)?.as_secs(), 2_561_241_600);
        assert_eq!(validity(&certificate.der()[..40]), None);
        Ok(())
    }
}
