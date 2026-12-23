//! What a tool asks of us instead of doing itself: files of the folder and commands. Each is
//! done only after the same yes as what our own engines ask.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
};

use anarchy_platform::{process::Tree, program};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::mpsc,
};
use tokio_util::sync::{CancellationToken, DropGuard};

use super::{
    Note,
    wire::{CreateTerminal, ReadFile},
};
use crate::{Launch, lock, process};

/// More of a file than this is not handed over as text.
const LARGEST_FILE: u64 = 8 * 1024 * 1024;
/// What is kept of what a command says, unless the tool wants less.
const MOST_OUTPUT: usize = 1024 * 1024;

pub(super) async fn read(asked: ReadFile) -> Result<Value, String> {
    let size = tokio::fs::metadata(&asked.path)
        .await
        .map_err(|error| error.to_string())?
        .len();
    if size > LARGEST_FILE {
        return Err("the file is too large".to_owned());
    }
    let text = tokio::fs::read_to_string(&asked.path)
        .await
        .map_err(|error| error.to_string())?;
    let content = match (asked.line, asked.limit) {
        (None, None) => text,
        (line, limit) => text
            .split_inclusive('\n')
            .skip(line.unwrap_or(1).saturating_sub(1))
            .take(limit.unwrap_or(usize::MAX))
            .collect(),
    };
    Ok(json!({"content": content}))
}

pub(super) async fn write(path: &str, content: &str) -> Result<Value, String> {
    if let Some(folder) = Path::new(path).parent() {
        tokio::fs::create_dir_all(folder)
            .await
            .map_err(|error| error.to_string())?;
    }
    tokio::fs::write(path, content)
        .await
        .map_err(|error| error.to_string())?;
    Ok(json!({}))
}

/// The line a command is judged by, which says all that runs. What a plain line cannot say is
/// written in quotes, and the person is then asked.
pub(super) fn line(asked: &CreateTerminal) -> String {
    let quoted = |word: &String| {
        if !word.is_empty() && !word.contains([' ', '\'', '"', '\\']) {
            word.clone()
        } else {
            format!("'{}'", word.replace('\'', r"'\''"))
        }
    };
    if asked.args.is_empty() {
        asked.command.clone()
    } else {
        std::iter::once(&asked.command)
            .chain(&asked.args)
            .map(quoted)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The commands running for one conversation, ended with it.
#[derive(Debug, Default)]
pub(super) struct Terminals {
    open: HashMap<String, Terminal>,
    started: u64,
}

#[derive(Debug)]
struct Terminal {
    said: Arc<Mutex<Said>>,
    stop: CancellationToken,
    _ends_with_this: DropGuard,
}

#[derive(Debug, Default)]
struct Said {
    output: Vec<u8>,
    truncated: bool,
    /// How it ended: the code, absent when it was killed.
    ended: Option<Option<i32>>,
}

impl Terminals {
    /// Starts a command in the environment of the tool.
    pub(super) fn create(
        &mut self,
        tool: &Launch,
        asked: CreateTerminal,
        notes: mpsc::Sender<Note>,
    ) -> Result<String, String> {
        let mut launch = tool.clone();
        if let Some(cwd) = &asked.cwd {
            launch.cwd = PathBuf::from(cwd);
        }
        for variable in &asked.env {
            launch
                .env
                .push((variable.name.clone().into(), variable.value.clone().into()));
        }
        let mut args = asked.args;
        if args.is_empty() {
            let (shell, flags): (PathBuf, &[&str]) = if cfg!(windows) {
                (program::default_shell(), &["-NoProfile", "-Command"])
            } else {
                ("sh".into(), &["-c"])
            };
            launch.program = shell;
            args = flags.iter().map(|&flag| flag.to_owned()).collect();
            args.push(asked.command);
        } else {
            launch.program = asked.command.into();
        }
        let mut command = process::command(&launch, &args).map_err(|error| error.to_string())?;
        command.stdin(Stdio::piped());
        let tree = Tree::spawn(command).map_err(|error| error.to_string())?;

        self.started += 1;
        let id = format!("term-{}", self.started);
        let said = Arc::new(Mutex::new(Said::default()));
        let stop = CancellationToken::new();
        let limit = asked
            .output_byte_limit
            .map_or(MOST_OUTPUT, |limit| limit.min(MOST_OUTPUT));
        tokio::spawn(run(
            tree,
            Arc::clone(&said),
            limit,
            stop.clone(),
            (id.clone(), notes),
        ));
        let terminal = Terminal {
            said,
            stop: stop.clone(),
            _ends_with_this: stop.drop_guard(),
        };
        self.open.insert(id.clone(), terminal);
        Ok(id)
    }

    /// What it said until now, and how it ended if it did.
    pub(super) fn output(&self, id: &str) -> Option<Value> {
        let said = lock(&self.open.get(id)?.said);
        let start = said
            .output
            .iter()
            .position(|byte| byte & 0xC0 != 0x80)
            .unwrap_or(said.output.len());
        let mut output = json!({
            "output": String::from_utf8_lossy(&said.output[start..]),
            "truncated": said.truncated,
        });
        if let Some(code) = said.ended {
            output["exitStatus"] = exit_status(code);
        }
        Some(output)
    }

    /// How it ended: `None` while it runs, `Some(None)` when there is no such terminal.
    pub(super) fn ended(&self, id: &str) -> Option<Option<Value>> {
        match self.open.get(id) {
            Some(terminal) => lock(&terminal.said)
                .ended
                .map(|code| Some(exit_status(code))),
            None => Some(None),
        }
    }

    pub(super) fn kill(&self, id: &str) {
        if let Some(terminal) = self.open.get(id) {
            terminal.stop.cancel();
        }
    }

    pub(super) fn release(&mut self, id: &str) {
        self.open.remove(id);
    }

    pub(super) fn has(&self, id: &str) -> bool {
        self.open.contains_key(id)
    }
}

fn exit_status(code: Option<i32>) -> Value {
    let signal = code.is_none().then_some("killed");
    json!({"exitCode": code, "signal": signal})
}

/// Gathers what a command says until it ends or is stopped.
async fn run(
    mut tree: Tree,
    said: Arc<Mutex<Said>>,
    limit: usize,
    stop: CancellationToken,
    told: (String, mpsc::Sender<Note>),
) {
    let pipes = tree.take_pipes();
    let gather = async {
        // Its input is closed: there is nobody to type.
        if let Some((_, stdout, stderr)) = pipes {
            tokio::join!(collect(stdout, &said, limit), collect(stderr, &said, limit));
        }
        tree.wait().await
    };
    let status = tokio::select! {
        status = gather => status,
        () = stop.cancelled() => {
            tree.kill();
            tree.wait().await
        }
    };
    tree.kill();
    lock(&said).ended = Some(status.ok().and_then(|status| status.code()));
    let (id, notes) = told;
    // Gone with the conversation when nobody listens.
    let _ = notes.send(Note::Exited(id)).await;
}

/// Keeps the end of what comes through a pipe.
async fn collect(mut pipe: impl AsyncRead + Unpin, said: &Mutex<Said>, limit: usize) {
    let mut chunk = [0; 4096];
    while let Ok(read @ 1..) = pipe.read(&mut chunk).await {
        let mut said = lock(said);
        said.output.extend_from_slice(&chunk[..read]);
        let excess = said.output.len().saturating_sub(limit);
        said.output.drain(..excess);
        said.truncated |= excess > 0;
    }
}
