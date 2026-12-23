//! How our tools reach a tool of the Agent Client Protocol: it starts a program of ours as a
//! server of tools, which carries its lines to us over a socket of this machine.

use std::{
    env, io,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    sync::mpsc,
    time::timeout,
};
use tokio_util::sync::{CancellationToken, DropGuard};
use uuid::Uuid;

use super::{Note, wire::EnvVariable};
use crate::{lines::LineReader, lines::LineWriter, lock};

/// The word that makes our program carry the tools.
pub const BRIDGE_COMMAND: &str = "tools-bridge";
const PORT: &str = "ANARCHY_TOOLS_PORT";
const TOKEN: &str = "ANARCHY_TOOLS_TOKEN";
/// A use of a tool may hold a whole file.
const LINE_LIMIT: usize = 8 * 1024 * 1024;
/// How long a connection has to say who it is.
const TOKEN_WAIT: Duration = Duration::from_secs(10);

/// Waits for the bridge of one conversation, which proves itself with a word only it was given.
#[derive(Debug)]
pub(super) struct Listener {
    port: u16,
    token: String,
    out: Arc<Mutex<Option<LineWriter>>>,
    _stops_with_this: DropGuard,
}

impl Listener {
    pub(super) async fn open(notes: mpsc::Sender<Note>) -> io::Result<Self> {
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = socket.local_addr()?.port();
        let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let out = Arc::new(Mutex::default());
        let stop = CancellationToken::new();
        tokio::spawn(accept(
            socket,
            token.clone(),
            Arc::clone(&out),
            notes,
            stop.clone(),
        ));
        Ok(Self {
            port,
            token,
            out,
            _stops_with_this: stop.drop_guard(),
        })
    }

    /// What the bridge is told in its environment.
    pub(super) fn env(&self) -> Vec<EnvVariable> {
        [(PORT, self.port.to_string()), (TOKEN, self.token.clone())]
            .map(|(name, value)| EnvVariable {
                name: name.to_owned(),
                value,
            })
            .into()
    }

    /// Sends a line to the tool. Returns whether there was someone to take it.
    pub(super) fn send(&self, line: Vec<u8>) -> bool {
        lock(&self.out)
            .as_ref()
            .is_some_and(|out| out.try_send(line))
    }
}

async fn accept(
    socket: TcpListener,
    token: String,
    out: Arc<Mutex<Option<LineWriter>>>,
    notes: mpsc::Sender<Note>,
    stop: CancellationToken,
) {
    let token = Arc::<str>::from(token);
    loop {
        let accepted = tokio::select! {
            () = stop.cancelled() => return,
            accepted = socket.accept() => accepted,
        };
        let Ok((stream, _)) = accepted else {
            continue;
        };
        let (token, out, notes) = (Arc::clone(&token), Arc::clone(&out), notes.clone());
        let stop = stop.clone();
        tokio::spawn(async move {
            tokio::select! {
                () = stop.cancelled() => {}
                () = serve(stream, &token, &out, notes) => {}
            }
        });
    }
}

async fn serve(
    stream: TcpStream,
    token: &str,
    out: &Mutex<Option<LineWriter>>,
    notes: mpsc::Sender<Note>,
) {
    let (read, write) = stream.into_split();
    let mut lines = LineReader::new(read, LINE_LIMIT);
    let first = timeout(TOKEN_WAIT, lines.next_line()).await;
    if !matches!(first, Ok(Ok(Some(line))) if line == token.as_bytes()) {
        return;
    }
    *lock(out) = Some(LineWriter::start(write));
    while let Ok(Some(line)) = lines.next_line().await {
        if notes.send(Note::Tools(line.to_vec())).await.is_err() {
            return;
        }
    }
}

/// The program the tool starts for our tools: carries lines between its pipes and our socket.
///
/// # Errors
///
/// Fails when it was not told where to go, or cannot get there.
pub async fn tools_bridge() -> io::Result<()> {
    let told = |name| env::var(name).map_err(io::Error::other);
    let port: u16 = told(PORT)?.parse().map_err(io::Error::other)?;
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
    stream
        .write_all(format!("{}\n", told(TOKEN)?).as_bytes())
        .await?;
    let (mut from_server, mut to_server) = stream.split();
    let (mut input, mut output) = (tokio::io::stdin(), tokio::io::stdout());
    tokio::select! {
        sent = tokio::io::copy(&mut input, &mut to_server) => sent?,
        received = tokio::io::copy(&mut from_server, &mut output) => received?,
    };
    output.flush().await
}
