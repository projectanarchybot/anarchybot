//! A certificate file made by the test that needs one, of nobody. Shared with the tests of the
//! core, which take this file in by its path.

use anyhow::Result;
use p12_keystore::{Certificate, KeyStore, KeyStoreEntry, PrivateKey, PrivateKeyChain};
use rcgen::{CertificateParams, DnType, KeyPair, date_time_ymd};

pub(crate) const PASSWORD: &str = "a made-up password";

/// A file of the certificate of `name`, good until the start of the year given.
pub(crate) fn file(name: &str, until: i32) -> Result<Vec<u8>> {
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
