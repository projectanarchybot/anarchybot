//! A line a chat service keeps open to say what happens: a WebSocket, encrypted and held to the
//! wall like everything else this crate asks of the network. Only a server of this machine, which
//! is what a test is, is spoken to in the open.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    time::timeout,
};
use tokio_rustls::{TlsConnector, rustls::pki_types::ServerName};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

use crate::{
    Address,
    chat::ChatError,
    http::web_encryption,
    wall::{Reach, dial},
};

const PATIENCE: Duration = Duration::from_secs(10);
/// The most one thing said over the line may weigh.
const LARGEST: usize = 1024 * 1024;

trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

pub(crate) struct Socket(WebSocketStream<Box<dyn Stream>>);

impl Socket {
    /// Opens the line at `address`, which a service gave: `wss`, or `ws` on this machine.
    pub(crate) async fn open(address: &str, public_only: bool) -> Result<Self, ChatError> {
        let (encrypted, web) = match address.split_once("://") {
            Some(("wss", rest)) => (true, format!("https://{rest}")),
            Some(("ws", rest)) => (false, format!("http://{rest}")),
            _ => return Err(ChatError::Failed),
        };
        let at = Address::parse(&web).map_err(|_| ChatError::Failed)?;
        if !encrypted && at.reach() != Reach::Machine {
            return Err(ChatError::Failed);
        }
        let port = at.port().unwrap_or(if encrypted { 443 } else { 80 });
        let (stream, _) = dial(at.host(), port, public_only)
            .await
            .map_err(|_| ChatError::Unreachable)?;
        let stream: Box<dyn Stream> = if encrypted {
            let config = web_encryption().ok_or(ChatError::Failed)?;
            let bare = at.host().trim_start_matches('[').trim_end_matches(']');
            let name = ServerName::try_from(bare.to_owned()).map_err(|_| ChatError::Failed)?;
            let handshake = TlsConnector::from(config).connect(name, stream);
            let stream = timeout(PATIENCE, handshake).await;
            Box::new(
                stream
                    .map_err(|_| ChatError::Unreachable)?
                    .map_err(|_| ChatError::Unreachable)?,
            )
        } else {
            Box::new(stream)
        };
        let limits = WebSocketConfig::default()
            .max_message_size(Some(LARGEST))
            .max_frame_size(Some(LARGEST));
        let opened = client_async_with_config(address, stream, Some(limits));
        let (socket, _) = timeout(PATIENCE, opened)
            .await
            .map_err(|_| ChatError::Unreachable)?
            .map_err(|_| ChatError::Unreachable)?;
        Ok(Self(socket))
    }

    /// The next text the other side says. Fails when the line is closed or broken.
    pub(crate) async fn next(&mut self) -> Result<String, ChatError> {
        loop {
            match self.0.next().await {
                Some(Ok(Message::Text(text))) => return Ok(text.as_str().to_owned()),
                // A ping is answered as the line is read.
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Binary(_))) => {}
                _ => return Err(ChatError::Unreachable),
            }
        }
    }

    pub(crate) async fn say(&mut self, text: String) -> Result<(), ChatError> {
        timeout(PATIENCE, self.0.send(Message::text(text)))
            .await
            .map_err(|_| ChatError::Unreachable)?
            .map_err(|_| ChatError::Unreachable)
    }
}
