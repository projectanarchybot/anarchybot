//! The certificate from an authority of the ACME protocol (RFC 8555), which checks the name over
//! the port that serves HTTPS itself (TLS-ALPN-01, RFC 8737), or by a record of the DNS (DNS-01)
//! when someone can write it.

use std::{
    fs,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
    time::Duration,
};

use anarchy_tools::provider;
use anyhow::{Context, Result, anyhow};
use hyper::{Request, body::Bytes};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::TokioExecutor,
};
use instant_acme::{
    Account, AccountCredentials, AuthorizationStatus, BodyWrapper, BytesResponse, ChallengeType,
    Error, HttpClient, Identifier, NewAccount, NewOrder, Order, OrderStatus, RetryPolicy,
};
use rustls::{
    ClientConfig, RootCertStore,
    pki_types::{CertificateDer, pem::PemObject},
};
use serde::Deserialize;
use tokio::time::{sleep, timeout};

use super::certificate::{self, Certificates, Problem};

/// What tells the authority who asks, kept beside the certificate.
const ACCOUNT: &str = "account.json";
/// One whole try, however slow the authority is.
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// For the authority to check the name, and for the certificate to be made.
const CHECKING: Duration = Duration::from_secs(90);
/// What Let's Encrypt calls its certificates of six days, the only ones it gives for an address.
const SHORT: &str = "shortlived";
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);
/// The waits after each failure, in first waits; the last one stays. The authorities hold whoever
/// fails to a few tries an hour.
const STEPS: [u32; 4] = [1, 5, 15, 60];

type Web = Client<HttpsConnector<HttpConnector>, BodyWrapper<Bytes>>;

/// The client the authority is asked with, over the same encryption as everything that leaves.
struct Asking(Web);

impl HttpClient for Asking {
    fn request(
        &self,
        request: Request<BodyWrapper<Bytes>>,
    ) -> Pin<Box<dyn Future<Output = Result<BytesResponse, Error>> + Send>> {
        let answered = self.0.request(request);
        Box::pin(async move {
            let answer = answered.await;
            answer
                .map(BytesResponse::from)
                .map_err(|error| Error::Other(Box::new(error)))
        })
    }
}

struct Failure {
    problem: Problem,
    why: anyhow::Error,
    /// The authority no longer knows who asks: the next try begins again.
    forgotten: bool,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let kind = match &error {
            Error::Api(refusal) => refusal.r#type.as_deref(),
            _ => None,
        };
        let kind = kind.and_then(|kind| kind.rsplit(':').next());
        let problem = match (&error, kind) {
            (_, Some("connection" | "tls")) => Problem::Port,
            (_, Some("dns" | "unauthorized")) => Problem::Name,
            (Error::Other(_) | Error::Timeout(_), _) => Problem::Unreachable,
            _ => Problem::Refused,
        };
        Self {
            forgotten: kind == Some("accountDoesNotExist"),
            problem,
            why: error.into(),
        }
    }
}

impl From<anyhow::Error> for Failure {
    fn from(why: anyhow::Error) -> Self {
        Self {
            problem: Problem::Refused,
            why,
            forgotten: false,
        }
    }
}

pub(super) struct Authority {
    directory: String,
    web: Web,
    folder: PathBuf,
}

impl Authority {
    pub(super) fn new(directory: &str, root: Option<&Path>, folder: PathBuf) -> Result<Self> {
        Ok(Self {
            directory: directory.to_owned(),
            web: web(root)?,
            folder,
        })
    }

    /// Asks for a certificate long before the one in use ends, which stays when that fails.
    pub(super) async fn keep(
        &self,
        certificates: &Certificates,
        first: Duration,
        settle: Duration,
    ) {
        let mut failures = 0;
        loop {
            let wait = match certificates.renews_in() {
                Some(left) => left,
                None => match self.renew(certificates, settle).await {
                    Ok(()) => {
                        failures = 0;
                        tracing::info!(name = certificates.name, "the certificate is in use");
                        certificates.renews_in().unwrap_or(LONGEST_WAIT)
                    }
                    Err(failure) => {
                        certificates.failed(failure.problem);
                        if failure.forgotten {
                            let _ = fs::remove_file(self.folder.join(ACCOUNT));
                        }
                        let wait = first.saturating_mul(STEPS[failures.min(STEPS.len() - 1)]);
                        failures += 1;
                        tracing::warn!(
                            error = %format!("{:#}", failure.why),
                            certificate = %certificates.report(),
                            "no certificate was had, to be asked again in {wait:?}"
                        );
                        wait
                    }
                },
            };
            sleep(wait.min(LONGEST_WAIT)).await;
        }
    }

    async fn renew(&self, certificates: &Certificates, settle: Duration) -> Result<(), Failure> {
        let ordered = timeout(PATIENCE, self.order(certificates, settle)).await;
        certificates.proven();
        let (key, chain) = ordered.map_err(|_| Failure {
            problem: Problem::Unreachable,
            why: anyhow!("the authority took too long"),
            forgotten: false,
        })??;
        certificates.install(chain.as_bytes(), key.as_bytes())?;
        certificate::keep_certificate(&self.folder, &key, &chain)
            .context("could not keep the certificate")?;
        Ok(())
    }

    /// The key and the chain of a new certificate for the name, and no other.
    async fn order(
        &self,
        certificates: &Certificates,
        settle: Duration,
    ) -> Result<(String, String), Failure> {
        let account = self.account().await?;
        certificates.held_by(account.id());
        sleep(settle).await;
        let (name, short) = match certificates.address {
            // An authority with no such kind is asked for what it gives.
            Some(address) => (
                Identifier::Ip(address),
                account.profiles().any(|one| one.name == SHORT),
            ),
            None => (Identifier::Dns(certificates.name.clone()), false),
        };
        let names = [name];
        let mut asked = NewOrder::new(&names);
        if short {
            asked = asked.profile(SHORT);
        }
        let mut order = account.new_order(&asked).await?;
        prove(&mut order, certificates).await?;
        let patient = RetryPolicy::new().timeout(CHECKING);
        if order.poll_ready(&patient).await? != OrderStatus::Ready {
            return Err(refusal(&mut order).await);
        }
        let (key, request) = certificates.asking()?;
        order.finalize_csr(request.der()).await?;
        let chain = order.poll_certificate(&patient).await?;
        Ok((key.serialize_pem(), chain))
    }

    async fn account(&self) -> Result<Account, Failure> {
        let builder = Account::builder_with_http(Box::new(Asking(self.web.clone())));
        let kept = fs::read(self.folder.join(ACCOUNT)).ok();
        if let Some(credentials) =
            kept.and_then(|text| serde_json::from_slice::<AccountCredentials>(&text).ok())
        {
            return Ok(builder.from_credentials(credentials).await?);
        }
        // Asking for a certificate is agreeing to the terms of the authority, as the README says.
        let new = NewAccount {
            contact: &[],
            terms_of_service_agreed: true,
            only_return_existing: false,
        };
        let (account, credentials) = builder.create(&new, self.directory.clone(), None).await?;
        let text = serde_json::to_vec(&credentials).context("could not write the account")?;
        certificate::keep(&self.folder, ACCOUNT, &text).context("could not keep the account")?;
        Ok(account)
    }
}

/// The address of the account kept in `folder`, which the authority calls it by.
pub(super) fn kept_account(folder: &Path) -> Option<String> {
    #[derive(Deserialize)]
    struct Kept {
        id: String,
    }
    let text = fs::read(folder.join(ACCOUNT)).ok()?;
    Some(serde_json::from_slice::<Kept>(&text).ok()?.id)
}

/// Answers the check of each name the authority has not checked yet.
async fn prove(order: &mut Order, certificates: &Certificates) -> Result<(), Failure> {
    let mut authorizations = order.authorizations();
    while let Some(authorization) = authorizations.next().await {
        let mut authorization = authorization?;
        if authorization.status == AuthorizationStatus::Valid {
            continue;
        }
        let mut challenge = match &certificates.dns {
            Some(dns) => {
                let challenge = authorization
                    .challenge(ChallengeType::Dns01)
                    .context("the authority does not check names by the DNS")?;
                dns.publish(challenge.key_authorization().dns_value()).await;
                challenge
            }
            None => {
                let challenge = authorization
                    .challenge(ChallengeType::TlsAlpn01)
                    .context("the authority does not check names over HTTPS")?;
                certificates.prove(challenge.key_authorization().digest().as_ref())?;
                challenge
            }
        };
        challenge.set_ready().await?;
    }
    Ok(())
}

/// Why the authority did not accept the answer.
async fn refusal(order: &mut Order) -> Failure {
    let mut authorizations = order.authorizations();
    while let Some(Ok(mut authorization)) = authorizations.next().await {
        let Ok(state) = authorization.refresh().await else {
            break;
        };
        if let Some(found) = state.challenges.iter().find_map(|one| one.error.as_ref()) {
            return Error::Api(found.clone()).into();
        }
    }
    Error::Str("the authority did not accept the answer").into()
}

/// The known authorities, and `root` when given.
pub(crate) fn trusted(root: Option<&Path>) -> Result<RootCertStore> {
    let mut roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    if let Some(root) = root {
        for certificate in CertificateDer::pem_file_iter(root).context("not a certificate")? {
            roots.add(certificate.context("not a certificate")?)?;
        }
    }
    Ok(roots)
}

fn web(root: Option<&Path>) -> Result<Web> {
    let encryption = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(trusted(root)?)
        .with_no_client_auth();
    let connector = HttpsConnectorBuilder::new()
        .with_tls_config(encryption)
        .https_only()
        .enable_http1()
        .build();
    Ok(Client::builder(TokioExecutor::new()).build(connector))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lets_encrypt_says_of_a_check_is_told_apart() -> Result<()> {
        for (kind, problem) in [
            ("connection", Problem::Port),
            ("tls", Problem::Port),
            ("dns", Problem::Name),
            ("unauthorized", Problem::Name),
            ("rateLimited", Problem::Refused),
        ] {
            let said = format!(r#"{{"type":"urn:ietf:params:acme:error:{kind}"}}"#);
            let failure = Failure::from(Error::Api(serde_json::from_str(&said)?));
            assert_eq!(failure.problem, problem, "{kind}");
        }
        Ok(())
    }
}
