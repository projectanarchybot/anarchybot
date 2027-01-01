//! One open tab on a real server, as far as measuring needs it.

use anarchy_server::Server;
use anyhow::{Context, Result, ensure};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, client_async,
    tungstenite::{Message, client::IntoClientRequest, http::header},
};

use crate::Watching;

/// What lets one more tab of a person in.
#[derive(Debug, Clone)]
pub struct Door {
    host: String,
    cookie: String,
}

impl Door {
    /// Another tab of the same person.
    ///
    /// # Errors
    ///
    /// Fails when the server does not let it in.
    pub async fn open(&self) -> Result<Browser> {
        Browser::live(self.host.clone(), self.cookie.clone()).await
    }
}

#[derive(Debug)]
pub struct Browser {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    host: String,
    cookie: String,
    requests: u64,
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
        Self::live(host.to_owned(), cookie).await
    }

    /// The first tab of somebody else, who enters with an invitation as the page does.
    ///
    /// # Errors
    ///
    /// Fails when the server does not let them in.
    pub async fn invited(&self, token: &str, name: &str) -> Result<Self> {
        let body = json!({"invite": token, "name": name}).to_string();
        let request = format!(
            "POST /session HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\n\
             Content-Type: application/json\r\nContent-Length: {length}\r\n\
             Connection: close\r\n\r\n{body}",
            host = self.host,
            length = body.len(),
        );
        let cookie = cookie_of(&self.host, &request).await?;
        Self::live(self.host.clone(), cookie).await
    }

    /// Another tab of the same person: one left unread for long is closed by the server.
    ///
    /// # Errors
    ///
    /// Fails when the server does not let it in.
    pub async fn again(&self) -> Result<Self> {
        self.door().open().await
    }

    #[must_use]
    pub fn door(&self) -> Door {
        Door {
            host: self.host.clone(),
            cookie: self.cookie.clone(),
        }
    }

    /// Proof only: a tab that says whether it takes parts.
    ///
    /// # Errors
    ///
    /// Fails when the server does not let it in.
    pub async fn starting(server: &Server, parts: bool) -> Result<Self> {
        let link = server.link();
        let address = link.trim_start_matches("http://");
        let (host, path) = address.split_once('/').context("a strange link")?;
        let cookie = enter(host, path).await?;
        let socket = connect(host, host, "live", &cookie).await?;
        let mut browser = Self {
            socket,
            host: host.to_owned(),
            cookie,
            requests: 0,
        };
        browser
            .say(&json!({"type": "start", "open": [], "parts": parts}))
            .await?;
        Ok(browser)
    }

    async fn live(host: String, cookie: String) -> Result<Self> {
        let socket = connect(&host, &host, "live", &cookie).await?;
        let mut browser = Self {
            socket,
            host,
            cookie,
            requests: 0,
        };
        browser.say(&json!({"type": "start", "open": []})).await?;
        Ok(browser)
    }

    /// The socket of the browser the agents have in a conversation.
    ///
    /// # Errors
    ///
    /// Fails when the server does not let it in.
    pub async fn watch(&self, conversation_id: &str) -> Result<Watching> {
        Watching::open(&self.host, &self.host, conversation_id, &self.cookie).await
    }

    /// The same, reached through `via`, such as a line that takes a while.
    ///
    /// # Errors
    ///
    /// Fails when the server does not let it in.
    pub async fn watch_via(&self, via: &str, conversation_id: &str) -> Result<Watching> {
        Watching::open(&self.host, via, conversation_id, &self.cookie).await
    }

    /// Where the server is.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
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
            let frame = self.frame().await?;
            if frame["type"] == kind {
                return Ok(frame);
            }
        }
    }

    /// The next frame, whatever it is.
    ///
    /// # Errors
    ///
    /// Fails when the connection fell.
    pub async fn frame(&mut self) -> Result<Value> {
        loop {
            let message = self.socket.next().await.context("the server left")??;
            if message.is_text() {
                return Ok(serde_json::from_slice(&message.into_data())?);
            }
        }
    }

    /// Sends a command and reads up to its reply, which must not be a refusal.
    ///
    /// # Errors
    ///
    /// Fails when it is refused or the connection fell.
    pub async fn done(&mut self, mut command: Value) -> Result<Value> {
        self.requests += 1;
        command["request"] = self.requests.into();
        self.say(&command).await?;
        loop {
            let frame = self.frame().await?;
            if frame["request"] == self.requests {
                ensure!(frame["error"].is_null(), "refused: {frame}");
                return Ok(frame);
            }
        }
    }
}

/// A socket of the server at `host`, connected to by way of `via`, which is the server itself or
/// something in front of it.
pub(crate) async fn connect(
    host: &str,
    via: &str,
    path: &str,
    cookie: &str,
) -> Result<WebSocketStream<MaybeTlsStream<TcpStream>>> {
    let mut request = format!("ws://{host}/{path}").into_client_request()?;
    let headers = request.headers_mut();
    headers.insert(header::COOKIE, cookie.parse()?);
    headers.insert(header::ORIGIN, format!("http://{host}").parse()?);
    let stream = TcpStream::connect(via).await?;
    Ok(client_async(request, MaybeTlsStream::Plain(stream))
        .await?
        .0)
}

/// Follows the link and returns the cookie it gives.
async fn enter(host: &str, path: &str) -> Result<String> {
    let request = format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    cookie_of(host, &request).await
}

/// Sends a request and returns the cookie of its answer.
async fn cookie_of(host: &str, request: &str) -> Result<String> {
    let mut stream = TcpStream::connect(host).await?;
    stream.write_all(request.as_bytes()).await?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await?;
    let (_, cookie) = answer.split_once("set-cookie: ").context("no cookie")?;
    let (cookie, _) = cookie.split_once(';').context("a strange cookie")?;
    Ok(cookie.to_owned())
}
