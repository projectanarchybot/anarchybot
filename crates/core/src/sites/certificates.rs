//! The digital certificates a person keeps. The file and its password are read once and thrown
//! away: what stays is the key with its certificates, sealed.

use anarchy_browser::{FileError, Holder, Identity, LARGEST_CERTIFICATE, open_certificate};
use anarchy_store::{AgentId, Certificate, CertificateId, CertificateSecret, PersonId};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;

use crate::{Core, CoreError, Inner, log, notices::Happened, vault::Secret};

/// Why a file was not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CertificateProblem {
    TooBig,
    WrongPassword,
    NoKey,
    Protection,
    Unreadable,
    Expired,
}

impl From<FileError> for CertificateProblem {
    fn from(error: FileError) -> Self {
        match error {
            FileError::TooBig => Self::TooBig,
            FileError::WrongPassword => Self::WrongPassword,
            FileError::NoKey => Self::NoKey,
            FileError::Protection => Self::Protection,
            FileError::Unreadable => Self::Unreadable,
        }
    }
}

/// A certificate as a person saves it.
#[derive(Debug)]
pub struct PutCertificate {
    pub id: CertificateId,
    /// The `.pfx` or `.p12`, in base64. Absent, only who may use the one kept changes.
    pub file: Option<Secret>,
    /// Of the file.
    pub password: Option<Secret>,
    pub agent_ids: Vec<AgentId>,
}

fn certificate_id(id: &CertificateId) -> String {
    format!("certificate:{id}")
}

/// What is taken from a file, ready to be sealed.
struct FromFile {
    name: String,
    holder: &'static str,
    number: String,
    until: i64,
    kept: Secret,
}

fn read(file: &Secret, password: &Secret, now: i64) -> Result<FromFile, CertificateProblem> {
    // Measured before it is taken apart, and again by what opens it.
    if file.expose().len() > LARGEST_CERTIFICATE.div_ceil(3) * 4 {
        return Err(CertificateProblem::TooBig);
    }
    let file = STANDARD
        .decode(file.expose())
        .map_err(|_| CertificateProblem::Unreadable)?;
    let opened = open_certificate(&file, password.expose())?;
    if opened.until <= now {
        return Err(CertificateProblem::Expired);
    }
    Ok(FromFile {
        name: opened.name,
        holder: match opened.holder {
            Holder::Person => "person",
            Holder::Company => "company",
            Holder::Other => "other",
        },
        number: opened.number.unwrap_or_default(),
        until: opened.until,
        kept: Secret::new(opened.identity.to_text()),
    })
}

impl Core {
    /// Keeps a certificate of a person, or changes which bots may ask to use it. Says why a file
    /// was not kept.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be saved.
    pub async fn put_certificate(
        &self,
        person: PersonId,
        put: PutCertificate,
    ) -> Result<Option<CertificateProblem>, CoreError> {
        let PutCertificate {
            id,
            file,
            password,
            agent_ids,
        } = put;
        let mut certificate = Certificate {
            id,
            name: String::new(),
            holder: String::new(),
            number: String::new(),
            until: 0,
            agent_ids,
            used: None,
        };
        let sealed = match file {
            Some(file) => {
                let password = password.unwrap_or_else(|| Secret::new(String::new()));
                let now = crate::now();
                // Opening one takes the processor for a while, as it is meant to.
                let opening = tokio::task::spawn_blocking(move || read(&file, &password, now));
                let read = match opening.await.map_err(|_| CoreError::Crypto)? {
                    Ok(read) => read,
                    Err(problem) => return Ok(Some(problem)),
                };
                certificate.name = read.name;
                certificate.holder = read.holder.to_owned();
                certificate.number = read.number;
                certificate.until = read.until;
                let vault = self.inner.accounts.vault()?;
                Some(vault.seal(&certificate_id(&certificate.id), &read.kept)?)
            }
            None => None,
        };
        let store = &self.inner.store;
        store
            .put_certificate(person, certificate, sealed, crate::now())
            .await?;
        Ok(None)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_certificate(
        &self,
        person: PersonId,
        id: CertificateId,
    ) -> Result<(), CoreError> {
        Ok(self.inner.store.remove_certificate(person, id).await?)
    }
}

impl Inner {
    /// Tells each person of theirs that are near their end, once at 30 days and once at 7.
    pub(crate) async fn warn_certificates(&self) {
        let ending = match self.store.certificates_ending(crate::now()).await {
            Ok(ending) => ending,
            Err(error) => return log("could not look for certificates", &error),
        };
        for one in ending {
            self.notices.happened(Happened::CertificateEnding {
                person: one.owner,
                name: one.name,
                days: one.days,
            });
        }
    }

    /// The key of a certificate kept, opened.
    pub(super) fn identity_of(&self, kept: &CertificateSecret) -> Result<Identity, CoreError> {
        let vault = self.accounts.vault()?;
        let text = vault.unseal(&certificate_id(&kept.id), &kept.sealed)?;
        Identity::from_text(text.expose()).ok_or(CoreError::Crypto)
    }
}
