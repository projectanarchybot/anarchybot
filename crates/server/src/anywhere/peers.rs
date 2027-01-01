//! The other computers of the account: asked of the service on the line, and reached through the
//! bridge as any visitor is, so that what passes between two of them is closed to it.

use std::{sync::Arc, time::Duration};

use anarchy_line::{Message, Peer, ServerPass};
use anarchy_tools::provider;
use anyhow::{Context, Result, bail, ensure};
use axum::body::Bytes;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::{Request, client::conn::http1};
use hyper_util::rt::TokioIo;
use rustls::{ClientConfig, pki_types::ServerName};
use serde::{Serialize, de::DeserializeOwned};
use tokio::{net::TcpStream, sync::broadcast::error::RecvError, time::timeout};
use tokio_rustls::TlsConnector;

use super::{Anywhere, of_service};
use crate::{https, now};

/// For the service to answer on the line.
const ANSWERS_WITHIN: Duration = Duration::from_secs(15);
/// For one request to another computer, part of a move included.
const PEER_ANSWERS_WITHIN: Duration = Duration::from_secs(120);
/// The most another computer may say back.
const LONGEST_ANSWER: usize = 64 * 1024;
/// Longer than any name of a computer the person gave.
const LONGEST_LABEL: usize = 80;

impl Anywhere {
    /// Whether the service says which other computers are of the account.
    pub(crate) fn lists_peers(&self) -> bool {
        self.state().lists
    }

    /// Says `ask` on the line, and waits for what `read` takes of what comes back.
    async fn ask_service<T>(&self, ask: Message, read: impl Fn(Message) -> Option<T>) -> Result<T> {
        let mut answers = self.answers.subscribe();
        {
            let mut state = self.state();
            ensure!(state.lists, "the service does not list computers now");
            state.outbox.push(ask);
        }
        self.asked.notify_one();
        let heard = async {
            loop {
                match answers.recv().await {
                    Ok(said) => {
                        if let Some(read) = read(said) {
                            return Ok(read);
                        }
                    }
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => bail!("the line is gone"),
                }
            }
        };
        timeout(ANSWERS_WITHIN, heard)
            .await
            .context("the service did not answer")?
    }

    /// The other computers of the account, by what the person calls them.
    pub(crate) async fn peers(&self) -> Result<Vec<Peer>> {
        let list = self
            .ask_service(Message::Servers {}, |said| match said {
                Message::ServersAre { list } => Some(list),
                _ => None,
            })
            .await?;
        let domain = &self.service.as_ref().context("no service")?.domain;
        let own = self.name();
        // What the service says is not taken on trust: only names of its own are ever dialled.
        let mut list: Vec<Peer> = list
            .into_iter()
            .filter(|peer| of_service(&peer.name, domain) && Some(&peer.name) != own.as_ref())
            .filter(|peer| peer.port != 0)
            .map(|mut peer| {
                peer.label.retain(|letter| !letter.is_control());
                peer.label
                    .truncate(peer.label.floor_char_boundary(LONGEST_LABEL));
                peer
            })
            .collect();
        list.sort_by(|a, b| a.label.cmp(&b.label));
        Ok(list)
    }

    /// A pass to come to the computer of `name`.
    async fn introduce(&self, name: &str) -> Result<String> {
        let ask = Message::Introduce {
            to: name.to_owned(),
        };
        let pass = self
            .ask_service(ask, |said| match said {
                Message::Introduced { to, pass } if to == name => Some(pass),
                _ => None,
            })
            .await?;
        pass.context("that computer is not of this account")
    }

    /// A word that puts one new computer in the account, and for how many seconds.
    pub(crate) async fn invite(&self) -> Result<(String, u32)> {
        self.ask_service(Message::Invite {}, |said| match said {
            Message::Invited { word, seconds } => Some((word, seconds)),
            _ => None,
        })
        .await
    }

    /// A pass to `peer` and the proof that this computer is the one it was given to, as the other
    /// asks them together.
    pub(crate) async fn pass_to(&self, peer: &Peer) -> Result<Brought> {
        let pass = self.introduce(&peer.name).await?;
        let proof = ServerPass::bear(&pass, &self.identity()?);
        Ok(Brought { pass, proof })
    }

    /// The pass another computer of the account brought, when it is good for this one now and
    /// whoever brought it holds the key it names. None while this computer takes nobody the
    /// service vouches for.
    pub(crate) fn brought(&self, brought: &Brought) -> Option<ServerPass> {
        if !self.state().sure {
            return None;
        }
        let (key, home, now) = self.signed_for()?;
        let pass = ServerPass::read(&brought.pass, &key, &home, now)?;
        pass.borne(&brought.pass, &brought.proof).then_some(pass)
    }

    /// A connection to `peer` through the bridge, which passes it on as that of any visitor.
    pub(crate) async fn dial(&self, peer: &Peer) -> Result<Dialled> {
        let service = self.service.as_ref().context("no service")?;
        let port = self.state().port;
        let bridge = service
            .bridges
            .iter()
            .find(|bridge| Some(bridge.port) == port)
            .or_else(|| service.bridges.first())
            .context("there is no bridge")?;
        let connection = TcpStream::connect(&bridge.at).await?;
        connection.set_nodelay(true)?;
        let config = ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(https::trusted(service.root.as_deref())?)
            .with_no_client_auth();
        let name = ServerName::try_from(peer.name.clone())?;
        let connection = TlsConnector::from(Arc::new(config))
            .connect(name, connection)
            .await?;
        let (sender, driving) = http1::handshake(TokioIo::new(connection)).await?;
        // Ends when the sender is dropped.
        tokio::spawn(driving);
        Ok(Dialled {
            sender,
            host: https::authority(&peer.name, peer.port),
        })
    }

    /// The time in seconds at the service, which passes are made by.
    pub(crate) fn service_time(&self) -> i64 {
        now() / 1000 + self.state().ahead
    }
}

/// A pass and the proof of who brings it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Brought {
    pub(crate) pass: String,
    pub(crate) proof: String,
}

/// One connection to another computer of the account.
pub(crate) struct Dialled {
    sender: http1::SendRequest<Full<Bytes>>,
    host: String,
}

impl Dialled {
    async fn ask<T: DeserializeOwned>(
        &mut self,
        method: &str,
        path: &str,
        bearer: Option<&str>,
        body: Bytes,
    ) -> Result<(u16, Option<T>)> {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", &self.host)
            .header("content-type", "application/json");
        if let Some(bearer) = bearer {
            request = request.header("authorization", format!("Bearer {bearer}"));
        }
        let request = request.body(Full::new(body))?;
        let asked = async {
            self.sender.ready().await?;
            let response = self.sender.send_request(request).await?;
            let status = response.status().as_u16();
            let body = Limited::new(response.into_body(), LONGEST_ANSWER)
                .collect()
                .await
                .map_err(|_| anyhow::anyhow!("the answer broke off"))?
                .to_bytes();
            let read = (200..300)
                .contains(&status)
                .then(|| serde_json::from_slice(&body))
                .transpose()?;
            Ok((status, read))
        };
        timeout(PEER_ANSWERS_WITHIN, asked)
            .await
            .context("the other computer did not answer")?
    }

    pub(crate) async fn post<T: DeserializeOwned>(
        &mut self,
        path: &str,
        bearer: Option<&str>,
        body: &impl Serialize,
    ) -> Result<(u16, Option<T>)> {
        let body = Bytes::from(serde_json::to_vec(body)?);
        self.ask("POST", path, bearer, body).await
    }

    pub(crate) async fn put<T: DeserializeOwned>(
        &mut self,
        path: &str,
        bearer: &str,
        bytes: Bytes,
    ) -> Result<(u16, Option<T>)> {
        self.ask("PUT", path, Some(bearer), bytes).await
    }
}
