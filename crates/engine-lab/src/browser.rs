//! One open tab on a real server, as far as measuring needs it.

use anarchy_server::Server;
use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest, http::header},
};

#[derive(Debug)]
pub struct Browser {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl Browser {
    /// Opens the link of the server and connects, as the screen does.
    ///
    /// # Errors
    ///
    /// Fails when the server does not let it in.
    pub async fn open(server: &Server) -> Result<Self> {
        let link = server.link();
        let address = link.trim_start_matches("http://");
        let (host, path) = address.split_once('/').context("a strange link")?;
        let cookie = enter(host, path).await?;

        let mut request = format!("ws://{host}/live").into_client_request()?;
        let headers = request.headers_mut();
        headers.insert(header::COOKIE, cookie.parse()?);
        headers.insert(header::ORIGIN, format!("http://{host}").parse()?);
        let (socket, _) = connect_async(request).await?;
        let mut browser = Self { socket };
        browser.say(&json!({"type": "start", "open": []})).await?;
        Ok(browser)
    }

    /// # Errors
    ///
    /// Fails when the connection fell.
    pub async fn say(&mut self, frame: &Value) -> Result<()> {
        Ok(self.socket.send(Message::text(frame.to_string())).await?)
    }

    /// The next frame of one kind, without looking at the others.
    ///
    /// # Errors
    ///
    /// Fails when the connection fell.
    pub async fn next(&mut self, kind: &str) -> Result<Value> {
        loop {
            let message = self.socket.next().await.context("the server left")??;
            if !message.is_text() {
                continue;
            }
            let frame: Value = serde_json::from_slice(&message.into_data())?;
            if frame["type"] == kind {
                return Ok(frame);
            }
        }
    }
}

/// Follows the link and returns the cookie it gives.
async fn enter(host: &str, path: &str) -> Result<String> {
    let mut stream = TcpStream::connect(host).await?;
    let request = format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await?;
    let (_, cookie) = answer.split_once("set-cookie: ").context("no cookie")?;
    let (cookie, _) = cookie.split_once(';').context("a strange cookie")?;
    Ok(cookie.to_owned())
}
