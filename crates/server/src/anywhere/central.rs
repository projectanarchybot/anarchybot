//! "Entrar com": what this server asks of the service of accounts, at its site, with the key of
//! its computer in the account. What a provider gave comes back sealed to a key made for that one
//! answer, and nothing of it is logged.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_core::{Asking, CentralEntry, now};
use anarchy_line::entry::{
    ASK, ASK_SECONDS, Ask, Grant, OFFERS, Offers, Opener, Provider, STATE_SECONDS, State, Tokens,
};
use anarchy_tools::{OauthError, provider};
use anyhow::{Context, Result};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Method, Request, StatusCode, body::Bytes, client::conn::http1, header};
use hyper_util::rt::TokioIo;
use rustls::{ClientConfig, pki_types::ServerName};
use serde::Deserialize;
use serde_json::json;
use tokio::{net::TcpStream, time::sleep, time::timeout};
use tokio_rustls::TlsConnector;
use tokio_util::sync::CancellationToken;

use super::{Anywhere, Service, line::LOOK_EVERY};
use crate::{App, access, https};

const PATIENCE: Duration = Duration::from_secs(30);
const LARGEST: usize = 64 * 1024;
/// Between two reads of what is offered, while they go well.
const FRESH: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
struct Heard {
    offers: Option<Offers>,
    down: bool,
    at: Option<Instant>,
}

pub(crate) struct Central {
    anywhere: Arc<Anywhere>,
    heard: Mutex<Heard>,
}

impl std::fmt::Debug for Central {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Central(..)")
    }
}

/// One request to the site of the accounts, which answers on the port of the bridge.
async fn call(
    service: &Service,
    port: Option<u16>,
    method: Method,
    path: &str,
    body: Vec<u8>,
) -> Result<(StatusCode, Bytes)> {
    let bridge = service.bridges.iter().find(|one| Some(one.port) == port);
    let bridge = bridge
        .or_else(|| service.bridges.first())
        .context("there is no bridge")?;
    let connection = TcpStream::connect(&bridge.at).await?;
    let mut config = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(https::trusted(service.root.as_deref())?)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let name = ServerName::try_from(service.domain.clone())?;
    let connection = TlsConnector::from(Arc::new(config))
        .connect(name, connection)
        .await?;
    let (mut sender, driving) = http1::handshake(TokioIo::new(connection)).await?;
    // It ends with the answer, or when the sender is dropped.
    tokio::spawn(driving);
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, https::authority(&service.domain, bridge.port))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Full::new(Bytes::from(body)))?;
    let response = sender.send_request(request).await?;
    let status = response.status();
    let body = Limited::new(response.into_body(), LARGEST);
    let body = body.collect().await.ok().context("no whole answer")?;
    Ok((status, body.to_bytes()))
}

impl Central {
    pub(crate) fn new(anywhere: Arc<Anywhere>) -> Arc<Self> {
        Arc::new(Self {
            anywhere,
            heard: Mutex::default(),
        })
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        // Nothing done under this lock can panic halfway.
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        body: Vec<u8>,
    ) -> Option<(StatusCode, Bytes)> {
        let service = self.anywhere.service.as_ref()?;
        let port = self.anywhere.state().port;
        let asked = timeout(PATIENCE, call(service, port, method, path, body)).await;
        match asked {
            Ok(Ok(answer)) => Some(answer),
            Ok(Err(error)) => {
                tracing::warn!(error = %format!("{error:#}"), "the service of accounts is not reached");
                None
            }
            Err(_) => None,
        }
    }

    /// Reads what is offered now.
    async fn read_offers(&self) {
        let answer = self.request(Method::GET, OFFERS, Vec::new()).await;
        let read = answer
            .filter(|(status, _)| *status == StatusCode::OK)
            .and_then(|(_, body)| serde_json::from_slice::<Offers>(&body).ok());
        let mut heard = self.heard();
        heard.at = Some(Instant::now());
        heard.down = read.is_none();
        // What was offered before holds while the service is out.
        if read.is_some() {
            heard.offers = read;
        }
    }

    /// The time at the service, in seconds.
    fn time(&self) -> i64 {
        now() / 1000 + self.anywhere.state().ahead
    }

    async fn asked(&self, provider: Provider, grant: Grant) -> Result<Option<Tokens>, OauthError> {
        #[derive(Deserialize)]
        struct Answer {
            sealed: String,
        }
        self.anywhere.account().ok_or(OauthError::Unreachable)?;
        let identity = self
            .anywhere
            .identity()
            .map_err(|_| OauthError::Unreachable)?;
        let opener = Opener::new().map_err(|_| OauthError::Unreachable)?;
        let ask = Ask {
            key: identity.public(),
            provider,
            grant,
            seal: opener.public().to_owned(),
            until: self.time() + ASK_SECONDS,
        };
        let body = json!({ "asked": ask.sign(&identity) }).to_string();
        let answer = self.request(Method::POST, ASK, body.into_bytes()).await;
        let status = answer.as_ref().map(|(status, _)| *status);
        self.heard().down = status.is_none_or(|status| status.is_server_error());
        match answer {
            Some((StatusCode::OK, body)) => {
                let sealed: Answer =
                    serde_json::from_slice(&body).map_err(|_| OauthError::Unreadable)?;
                let opened = opener.open(&sealed.sealed).ok_or(OauthError::Unreadable)?;
                let tokens = serde_json::from_slice(&opened);
                tokens.map(Some).map_err(|_| OauthError::Unreadable)
            }
            Some((StatusCode::NO_CONTENT, _)) => Ok(None),
            Some((StatusCode::FORBIDDEN, _)) => Err(OauthError::Refused),
            _ => Err(OauthError::Unreachable),
        }
    }
}

impl CentralEntry for Central {
    fn offers(&self) -> Option<Offers> {
        self.anywhere.account()?;
        self.heard().offers.clone()
    }

    fn down(&self) -> bool {
        self.anywhere.account().is_some() && self.heard().down
    }

    fn state(&self, back: &str) -> Option<String> {
        self.anywhere.account()?;
        let identity = self.anywhere.identity().ok()?;
        let state = State {
            key: identity.public(),
            back: back.to_owned(),
            until: self.time() + STATE_SECONDS,
            id: access::random_hex::<16>().ok()?,
        };
        Some(state.sign(&identity))
    }

    fn ask(&self, provider: Provider, grant: Grant) -> Asking<'_> {
        Box::pin(self.asked(provider, grant))
    }
}

/// Keeps what is offered known while this computer is of an account, and tells the screens when it
/// changes, until `stop`.
pub(crate) async fn keep(app: Arc<App>, central: Arc<Central>, stop: CancellationToken) {
    let Some(service) = &central.anywhere.service else {
        return;
    };
    let mut told = (None, false);
    loop {
        let wait = match central.down() {
            true => service.retry,
            false => FRESH,
        };
        let due = central.heard().at.is_none_or(|at| at.elapsed() >= wait);
        if due && central.anywhere.account().is_some() {
            central.read_offers().await;
        }
        let stands = (central.offers(), central.down());
        if stands != told {
            told = stands;
            app.core.entry_changed();
        }
        let waited = stop.run_until_cancelled(sleep(LOOK_EVERY)).await;
        if waited.is_none() {
            return;
        }
    }
}
