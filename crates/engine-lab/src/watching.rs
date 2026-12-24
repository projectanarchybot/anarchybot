//! The socket of the browser of a conversation, as the screen holds it, and a site of the project
//! for the browser to open.

use std::{path::Path, process::Stdio, time::Duration};

use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::TcpStream,
    process::{Child, Command},
    time::timeout,
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, tungstenite::Message};

use crate::browser::connect;

/// A browser takes a while to start on a busy machine.
const PATIENCE: Duration = Duration::from_secs(30);

/// What came from the socket.
#[derive(Debug)]
pub enum Came {
    /// A JPEG of the page.
    Picture(Vec<u8>),
    Told(Value),
}

#[derive(Debug)]
pub struct Watching {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl Watching {
    /// The socket of the browser of a conversation, for who holds a cookie of the server.
    ///
    /// # Errors
    ///
    /// Fails when the server does not let it in.
    pub async fn open(host: &str, via: &str, conversation_id: &str, cookie: &str) -> Result<Self> {
        let path = format!("browser/{conversation_id}");
        let socket = connect(host, via, &path, cookie).await?;
        Ok(Self { socket })
    }

    /// # Errors
    ///
    /// Fails when the connection fell.
    pub async fn say(&mut self, command: Value) -> Result<()> {
        Ok(self.socket.send(Message::text(command.to_string())).await?)
    }

    /// What comes next. A picture is said to be shown at once, so that the next one may come.
    ///
    /// # Errors
    ///
    /// Fails when the connection fell, or nothing comes.
    pub async fn next(&mut self) -> Result<Came> {
        loop {
            let message = timeout(PATIENCE, self.socket.next())
                .await
                .context("nothing came")?
                .context("the server left")??;
            match message {
                Message::Binary(jpeg) => {
                    self.say(json!({"type": "shown"})).await?;
                    return Ok(Came::Picture(jpeg.into()));
                }
                Message::Text(text) => return Ok(Came::Told(serde_json::from_str(&text)?)),
                _ => {}
            }
        }
    }

    /// The next thing said that is as expected. Other news coming meanwhile does not make the
    /// wait any longer.
    ///
    /// # Errors
    ///
    /// Fails when the connection fell, or it does not come.
    pub async fn until(&mut self, matches: impl Fn(&Value) -> bool) -> Result<Value> {
        let mut last = Value::Null;
        let came = timeout(PATIENCE, async {
            loop {
                if let Came::Told(told) = self.next().await? {
                    if matches(&told) {
                        return anyhow::Ok(told);
                    }
                    last = told;
                }
            }
        })
        .await;
        came.with_context(|| format!("it did not come; last said: {last}"))?
    }

    /// The next thing of this kind it says.
    ///
    /// # Errors
    ///
    /// Fails when the connection fell, or it does not come.
    pub async fn told(&mut self, kind: &str) -> Result<Value> {
        let said = self.until(|said| said["type"] == kind).await;
        said.with_context(|| format!("waiting for {kind:?}"))
    }

    /// The next state that is as expected.
    ///
    /// # Errors
    ///
    /// Fails when the connection fell, or it does not come.
    pub async fn state(&mut self, matches: impl Fn(&Value) -> bool) -> Result<Value> {
        self.until(|told| told["type"] == "state" && matches(told))
            .await
    }

    /// The next picture.
    ///
    /// # Errors
    ///
    /// Fails when the connection fell, or none comes.
    pub async fn picture(&mut self) -> Result<Vec<u8>> {
        loop {
            if let Came::Picture(jpeg) = self.next().await? {
                return Ok(jpeg);
            }
        }
    }
}

/// Serves the files of a folder from a process working in it, which makes it an app of the
/// project there. Ends when dropped.
///
/// # Errors
///
/// Fails when Python does.
pub async fn serve_folder(folder: &Path) -> Result<(Child, String)> {
    let arguments = ["-m", "http.server", "0", "--bind", "127.0.0.1"];
    served_from(folder, &arguments).await
}

/// Hands on to `port` of this machine whatever reaches a process working in `folder`, so that a
/// site the test serves is an app of the project there. Ends when dropped.
///
/// # Errors
///
/// Fails when Python does.
pub async fn forward_from(folder: &Path, port: &str) -> Result<(Child, String)> {
    served_from(folder, &["-c", FORWARD, port]).await
}

/// Says where it listens as `http.server` does, between parentheses.
const FORWARD: &str = r#"
import socket, socketserver, sys, threading

def pipe(here, there):
    try:
        while data := here.recv(65536):
            there.sendall(data)
    except OSError:
        pass
    try:
        there.shutdown(socket.SHUT_WR)
    except OSError:
        pass

class One(socketserver.BaseRequestHandler):
    def handle(self):
        with socket.create_connection(("127.0.0.1", int(sys.argv[1]))) as there:
            back = threading.Thread(target=pipe, args=(there, self.request))
            back.start()
            pipe(self.request, there)
            back.join()

class Server(socketserver.ThreadingTCPServer):
    daemon_threads = True

server = Server(("127.0.0.1", 0), One)
print("(http://127.0.0.1:%d/)" % server.server_address[1])
server.serve_forever()
"#;

async fn served_from(folder: &Path, arguments: &[&str]) -> Result<(Child, String)> {
    // Windows has it by the shorter name alone.
    let python = if cfg!(windows) { "python" } else { "python3" };
    let mut server = Command::new(python)
        .arg("-u")
        .args(arguments)
        .current_dir(folder)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut said = BufReader::new(server.stdout.take().context("no output")?).lines();
    let line = timeout(PATIENCE, said.next_line()).await??;
    let line = line.context("it said nothing")?;
    let (_, url) = line.split_once('(').context("no address")?;
    let (url, _) = url.split_once(')').context("no address")?;
    Ok((server, url.to_owned()))
}
