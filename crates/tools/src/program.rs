//! A server of tools that is a program of the person, spoken to by its input and output, one JSON
//! message a line. It is started with nothing of what the server holds, ended with all it started,
//! and never started again by itself once it fell, hung or said too much.

use std::{path::PathBuf, process::Stdio, time::Duration};

use anarchy_platform::{env, files::create_private_folder, process::Tree, program};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout, Command},
    sync::Mutex,
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use crate::{
    McpError, McpTool, Scrubber, ToolReply,
    mcp::{LARGEST, Pages, USE, greeting, scrubbed_reply},
};

/// The most a program may say before answering one request, its own messages included.
const MOST_SAID: usize = 2 * LARGEST;

/// How long a program has: the first time it may have to be fetched.
#[derive(Debug, Clone, Copy)]
pub struct Waits {
    pub start: Duration,
    pub call: Duration,
}

impl Default for Waits {
    fn default() -> Self {
        Self {
            start: Duration::from_secs(60),
            call: USE,
        }
    }
}

enum State {
    Unstarted,
    Running(Box<Running>),
    /// It ended, hung or said too much. Only a new one is started, when the person turns it on.
    Fell,
}

/// One program and what is kept to speak with it.
pub struct ProgramServer {
    words: Vec<String>,
    /// An empty folder of its own, where it begins.
    folder: PathBuf,
    waits: Waits,
    state: Mutex<State>,
    stop: CancellationToken,
}

impl std::fmt::Debug for ProgramServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProgramServer(..)")
    }
}

impl ProgramServer {
    /// `words` are the program and what it is given. No shell reads them.
    #[must_use]
    pub fn new(words: Vec<String>, folder: PathBuf, waits: Waits) -> Self {
        Self {
            words,
            folder,
            waits,
            state: Mutex::new(State::Unstarted),
            stop: CancellationToken::new(),
        }
    }

    /// Every tool, up to a limit, starting it the first time.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be started, ended, takes too long or cannot be understood.
    pub async fn tools(&self) -> Result<Vec<McpTool>, McpError> {
        let nothing = Scrubber::new([]);
        let mut pages = Pages::default();
        while let Some(params) = pages.wanted() {
            let result = self.request("tools/list", &params).await?;
            pages.take(result, &nothing)?;
        }
        Ok(pages.into_tools())
    }

    /// Uses a tool.
    ///
    /// # Errors
    ///
    /// Fails as [`ProgramServer::tools`].
    pub async fn call(&self, tool: &str, arguments: &Value) -> Result<ToolReply, McpError> {
        let params = json!({"name": tool, "arguments": arguments});
        let result = self.request("tools/call", &params).await?;
        Ok(scrubbed_reply(&Scrubber::new([]), &result))
    }

    /// Ends it and all it started, for good.
    pub async fn stop(&self) {
        self.stop.cancel();
        *self.state.lock().await = State::Fell;
    }

    async fn request(&self, method: &str, params: &Value) -> Result<Value, McpError> {
        let mut state = self.state.lock().await;
        if self.stop.is_cancelled() {
            return Err(McpError::Offline);
        }
        if matches!(*state, State::Unstarted) {
            let started = self.until_stopped(self.waits.start, self.start()).await;
            *state = started.map_or(State::Fell, |one| State::Running(Box::new(one)));
        }
        let State::Running(running) = &mut *state else {
            return Err(McpError::Offline);
        };
        let answered = self
            .until_stopped(self.waits.call, running.exchange(method, params))
            .await;
        match answered {
            // What it refuses is an answer: it goes on.
            Some(answer) => answer.ok_or(McpError::Unreadable),
            None => {
                // Dropped, which ends it.
                *state = State::Fell;
                Err(McpError::Offline)
            }
        }
    }

    /// `None` when `work` came to nothing, took longer than `wait`, or all was ended.
    async fn until_stopped<T>(
        &self,
        wait: Duration,
        work: impl Future<Output = Option<T>>,
    ) -> Option<T> {
        tokio::select! {
            done = timeout(wait, work) => done.ok().flatten(),
            () = self.stop.cancelled() => None,
        }
    }

    /// Starts it and greets it.
    async fn start(&self) -> Option<Running> {
        create_private_folder(&self.folder).ok()?;
        let (first, rest) = self.words.split_first()?;
        let (found, before) = program::resolve(first.as_ref()).ok()?;
        let mut command = Command::new(found);
        command
            .args(before)
            .args(rest)
            .env_clear()
            .envs(env::of_a_program())
            .current_dir(&self.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut tree = Tree::spawn(command)
            .inspect_err(|error| tracing::warn!(%error, "a program of tools did not start"))
            .ok()?;
        let (input, output, mut errors) = tree.take_pipes()?;
        // Never kept: it may say anything.
        tokio::spawn(async move {
            let _ = tokio::io::copy(&mut errors, &mut tokio::io::sink()).await;
        });
        let mut running = Running {
            _tree: tree,
            input,
            output: BufReader::new(output),
            line: Vec::new(),
            sent: 0,
            torn: false,
        };
        running.exchange("initialize", &greeting()).await??;
        let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        running.write(&ready).await?;
        Some(running)
    }
}

/// A program that was started.
struct Running {
    /// Ends it when dropped.
    _tree: Tree,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    /// What was read of a line that is not whole yet.
    line: Vec<u8>,
    sent: u64,
    /// A message was given up halfway, so nothing more can be said.
    torn: bool,
}

impl Running {
    async fn write(&mut self, message: &Value) -> Option<()> {
        if self.torn {
            return None;
        }
        let mut line = serde_json::to_vec(message).ok()?;
        line.push(b'\n');
        self.torn = true;
        self.input.write_all(&line).await.ok()?;
        self.input.flush().await.ok()?;
        self.torn = false;
        Some(())
    }

    /// The next whole line, of no more than what is left of `room`.
    async fn line(&mut self, room: &mut usize) -> Option<Vec<u8>> {
        loop {
            let chunk = self.output.fill_buf().await.ok()?;
            if chunk.is_empty() {
                return None;
            }
            let end = chunk.iter().position(|&byte| byte == b'\n');
            let taken = end.map_or(chunk.len(), |at| at + 1);
            *room = room.checked_sub(taken)?;
            self.line.extend_from_slice(&chunk[..taken]);
            self.output.consume(taken);
            if end.is_some() {
                return Some(std::mem::take(&mut self.line));
            }
        }
    }

    /// Asks and waits for the answer. `None` when it cannot be spoken with any more, and inside
    /// it `None` when it answered that it would not.
    async fn exchange(&mut self, method: &str, params: &Value) -> Option<Option<Value>> {
        self.sent += 1;
        let id = self.sent;
        let asked = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.write(&asked).await?;
        let mut room = MOST_SAID;
        loop {
            let line = self.line(&mut room).await?;
            // Some print their own words among the messages.
            let Ok(mut message) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            let theirs = message.get("method").and_then(Value::as_str);
            match (theirs, message.get("id")) {
                // It asks for something: it was given nothing but what it brought.
                (Some(method), Some(its)) => {
                    let answer = match method {
                        "ping" => json!({"jsonrpc": "2.0", "id": its, "result": {}}),
                        _ => json!({"jsonrpc": "2.0", "id": its,
                            "error": {"code": -32601, "message": "not available"}}),
                    };
                    self.write(&answer).await?;
                }
                (None, Some(its)) if its.as_u64() == Some(id) => {
                    return Some(message.get_mut("result").map(Value::take));
                }
                _ => {}
            }
        }
    }
}
