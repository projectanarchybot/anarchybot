//! The file of a certificate, `.pfx` or `.p12`, as the person has it, opened with its password.

use p12_keystore::{KeyStore, Pkcs12ImportPolicy, error::Error};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use x509_parser::prelude::{FromDer, X509Certificate};

use super::Identity;

/// More than any file of one certificate, with those that vouch for it, takes.
pub const LARGEST_FILE: usize = 64 * 1024;

/// Why a file is not one the browser can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    #[error("the file is too big to be a certificate")]
    TooBig,
    #[error("the password does not open this file")]
    WrongPassword,
    #[error("the file holds no key, only a certificate")]
    NoKey,
    #[error("the file is protected in a way that is not read")]
    Protection,
    #[error("this is not a certificate file")]
    Unreadable,
}

/// Whose certificate it is, as its subject says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Person,
    Company,
    Other,
}

/// What the file holds.
#[derive(Debug)]
pub struct Opened {
    pub identity: Identity,
    /// The name it was issued to, without the number that follows it.
    pub name: String,
    pub holder: Holder,
    /// The number of the person or of the company, partly covered.
    pub number: Option<String>,
    /// When it stops being good, in milliseconds.
    pub until: i64,
}

/// # Errors
///
/// Says why the file cannot be used.
pub fn open(file: &[u8], password: &str) -> Result<Opened, FileError> {
    if file.len() > LARGEST_FILE {
        return Err(FileError::TooBig);
    }
    let kept =
        KeyStore::from_pkcs12(file, password, Pkcs12ImportPolicy::Relaxed).map_err(|error| {
            match error {
                // A file with no check of its own is only found to have another password when what
                // it holds does not come apart.
                Error::MacError(_) | Error::UnpadError => FileError::WrongPassword,
                Error::UnsupportedEncryptionScheme | Error::UnsupportedMacAlgorithm => {
                    FileError::Protection
                }
                _ => FileError::Unreadable,
            }
        })?;
    let (_, chain) = kept.private_key_chain().ok_or(FileError::NoKey)?;
    let leaf = chain.certs().first().ok_or(FileError::NoKey)?;
    let (_, read) = X509Certificate::from_der(leaf.as_der()).map_err(|_| FileError::Unreadable)?;
    let said = read
        .subject()
        .iter_common_name()
        .next()
        .and_then(|name| name.as_str().ok())
        .ok_or(FileError::Unreadable)?;
    let (name, holder, number) = holder_of(said);
    let certificates = chain
        .certs()
        .iter()
        .map(|one| CertificateDer::from(one.as_der().to_vec()))
        .collect();
    let key = PrivatePkcs8KeyDer::from(chain.key().as_der().to_vec());
    Ok(Opened {
        identity: Identity {
            chain: certificates,
            key: PrivateKeyDer::Pkcs8(key),
        },
        name: name.to_owned(),
        holder,
        number,
        until: read.validity().not_after.timestamp().saturating_mul(1000),
    })
}

/// Those of the ICP-Brasil are issued to `NAME:number`, of eleven digits for a person and
/// fourteen characters for a company.
fn holder_of(said: &str) -> (&str, Holder, Option<String>) {
    let Some((name, number)) = said.rsplit_once(':') else {
        return (said, Holder::Other, None);
    };
    let plain = number.is_ascii();
    match number.len() {
        11 if plain && number.bytes().all(|byte| byte.is_ascii_digit()) => {
            let covered = format!("***.{}.{}-**", &number[3..6], &number[6..9]);
            (name, Holder::Person, Some(covered))
        }
        14 if plain && number.bytes().all(|byte| byte.is_ascii_alphanumeric()) => {
            let covered = format!(
                "**.{}.{}/{}-**",
                &number[2..5],
                &number[5..8],
                &number[8..12]
            );
            (name, Holder::Company, Some(covered))
        }
        _ => (said, Holder::Other, None),
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};
    use p12_keystore::{Certificate, KeyStore, KeyStoreEntry, PrivateKey, PrivateKeyChain};
    use rcgen::{CertificateParams, DnType, KeyPair, date_time_ymd};

    use super::{FileError, Holder, LARGEST_FILE, open};

    const PASSWORD: &str = "a made-up password";

    /// A file of a certificate made here, of nobody.
    fn file(name: &str, until: i32) -> Result<Vec<u8>> {
        let key = KeyPair::generate()?;
        let mut params = CertificateParams::new(Vec::new())?;
        params.distinguished_name.push(DnType::CommonName, name);
        params.not_after = date_time_ymd(until, 1, 1);
        let certificate = params.self_signed(&key)?;
        let chain = PrivateKeyChain::new(
            vec![1],
            PrivateKey::from_der(&key.serialize_der())?,
            [Certificate::from_der(certificate.der())?],
        );
        let mut kept = KeyStore::new();
        kept.add_entry("one", KeyStoreEntry::PrivateKeyChain(chain));
        Ok(kept.writer(PASSWORD).write()?)
    }

    #[test]
    fn a_person_and_a_company_are_told_with_their_number_partly_covered() -> Result<()> {
        let person = open(&file("MARINA EXEMPLO:00000000000", 2090)?, PASSWORD)?;
        ensure!(person.name == "MARINA EXEMPLO" && person.holder == Holder::Person);
        ensure!(person.number.as_deref() == Some("***.000.000-**"));
        ensure!(person.until > 3_000_000_000_000, "{}", person.until);
        let company = open(&file("CASA EXEMPLO LTDA:00000000000000", 2090)?, PASSWORD)?;
        ensure!(company.holder == Holder::Company);
        ensure!(company.number.as_deref() == Some("**.000.000/0000-**"));
        Ok(())
    }

    #[test]
    fn what_is_kept_comes_back_as_it_was() -> Result<()> {
        let opened = open(&file("MARINA EXEMPLO:00000000000", 2090)?, PASSWORD)?;
        let text = opened.identity.to_text();
        let back = crate::Identity::from_text(&text).context("not read back")?;
        ensure!(back.chain == opened.identity.chain);
        ensure!(back.key.secret_der() == opened.identity.key.secret_der());
        Ok(())
    }

    #[test]
    fn one_that_is_over_still_opens_and_says_when_it_was() -> Result<()> {
        let old = open(&file("MARINA EXEMPLO:00000000000", 2020)?, PASSWORD)?;
        ensure!(old.until < 1_600_000_000_000, "{}", old.until);
        Ok(())
    }

    #[test]
    fn what_cannot_be_used_is_told_apart() -> Result<()> {
        let good = file("MARINA EXEMPLO:00000000000", 2090)?;
        let why = |file: &[u8], password: &str| open(file, password).err();
        ensure!(why(&good, "another") == Some(FileError::WrongPassword));
        ensure!(why(b"not a certificate", PASSWORD) == Some(FileError::Unreadable));
        ensure!(why(&vec![0; LARGEST_FILE + 1], PASSWORD) == Some(FileError::TooBig));
        let mut public = KeyStore::new();
        let key = KeyPair::generate()?;
        let certificate = CertificateParams::new(Vec::new())?.self_signed(&key)?;
        public.add_entry(
            "one",
            KeyStoreEntry::Certificate(Certificate::from_der(certificate.der())?),
        );
        let public = public.writer(PASSWORD).write()?;
        ensure!(why(&public, PASSWORD) == Some(FileError::NoKey));
        Ok(())
    }

    /// Those the authorities here still give: the key in three DES and the certificates in the
    /// old RC2, checked with SHA-1. Made by the program of OpenSSL, not by what reads them.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_old_kind_and_the_new_of_openssl_are_read_with_an_rsa_key() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let openssl = |args: &[&str]| -> Result<()> {
            let done = std::process::Command::new("openssl")
                .args(args)
                .current_dir(folder.path())
                .output()
                .context("these tests need openssl")?;
            ensure!(
                done.status.success(),
                "{}",
                String::from_utf8_lossy(&done.stderr)
            );
            Ok(())
        };
        openssl(&[
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "30",
            "-keyout",
            "key.pem",
            "-out",
            "one.pem",
            "-subj",
            "/CN=MARINA EXEMPLO:00000000000",
        ])?;
        let export = |name: &str, more: &[&str]| -> Result<Vec<u8>> {
            let mut args = vec![
                "pkcs12",
                "-export",
                "-inkey",
                "key.pem",
                "-in",
                "one.pem",
                "-out",
                name,
                "-passout",
                "pass:a made-up password",
            ];
            args.extend(more);
            openssl(&args)?;
            Ok(std::fs::read(folder.path().join(name))?)
        };
        let old = export("old.pfx", &["-legacy"])?;
        let new = export("new.pfx", &[])?;
        for file in [old, new] {
            let opened = open(&file, PASSWORD)?;
            ensure!(opened.holder == Holder::Person);
            // What the wall does with it: a key that cannot sign is refused here.
            ensure!(
                super::super::Front::new(rustls::RootCertStore::empty())
                    .context("no face")?
                    .lend(opened.identity, "tab", "https://site.example")
                    .is_some()
            );
        }
        Ok(())
    }
}
