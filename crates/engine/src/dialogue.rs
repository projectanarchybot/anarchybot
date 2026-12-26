//! A command of a tool that a person takes part in. What it prints is read as it comes, a line not
//! yet ended included, since a question does not end its line, and lines are written to it. None
//! of it is logged.

use std::{future::pending, io, process::ExitStatus};

use anarchy_platform::process::Tree;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::{ChildStderr, ChildStdin, ChildStdout},
    time::{Duration, timeout},
};

use crate::{EngineError, Launch, process::command};

/// Far more than a sign-in says. Only its end is kept beyond this.
const MOST_SAID: usize = 32 * 1024;
const ENDS_WITHIN: Duration = Duration::from_secs(5);

/// A program being talked to, killed with all it started when dropped.
#[derive(Debug)]
pub struct Dialogue {
    tree: Tree,
    stdin: ChildStdin,
    stdout: Option<ChildStdout>,
    stderr: Option<ChildStderr>,
    said: Vec<u8>,
}

impl Dialogue {
    /// # Errors
    ///
    /// Fails when the program cannot be started.
    pub fn start(launch: &Launch, args: &[&str]) -> Result<Self, EngineError> {
        let spawn_error = |source| launch.spawn_error(source);
        let mut command = command(launch, args).map_err(spawn_error)?;
        command.stdin(std::process::Stdio::piped());
        let mut tree = Tree::spawn(command).map_err(spawn_error)?;
        let (stdin, stdout, stderr) = tree
            .take_pipes()
            .ok_or_else(|| spawn_error(io::Error::other("a pipe is missing")))?;
        Ok(Self {
            tree,
            stdin,
            stdout: Some(stdout),
            stderr: Some(stderr),
            said: Vec::new(),
        })
    }

    /// Waits for it to print more. `false` once it closed both its outputs. It loses nothing when
    /// given up halfway.
    pub async fn hear(&mut self) -> bool {
        let (mut out, mut err) = ([0; 1024], [0; 1024]);
        loop {
            if self.stdout.is_none() && self.stderr.is_none() {
                return false;
            }
            let (read, is_out) = tokio::select! {
                read = read_of(&mut self.stdout, &mut out) => (read, true),
                read = read_of(&mut self.stderr, &mut err) => (read, false),
            };
            match read {
                0 if is_out => self.stdout = None,
                0 => self.stderr = None,
                read => {
                    let chunk = if is_out { &out[..read] } else { &err[..read] };
                    self.said.extend_from_slice(chunk);
                    let excess = self.said.len().saturating_sub(MOST_SAID);
                    self.said.drain(..excess);
                    return true;
                }
            }
        }
    }

    /// All it printed so far, as it reads without the colours and moves of a terminal.
    #[must_use]
    pub fn said(&self) -> String {
        plain(&String::from_utf8_lossy(&self.said))
    }

    /// Types a line to it. One that stopped listening is found when it is heard next.
    pub async fn say(&mut self, line: &str) {
        let typed = async {
            self.stdin.write_all(line.as_bytes()).await?;
            self.stdin.write_all(b"\n").await?;
            self.stdin.flush().await
        };
        if let Err(error) = typed.await {
            tracing::debug!(%error, "a program stopped listening");
        }
    }

    /// The code it ended with, after it closed its outputs. None when it did not end by itself.
    pub async fn end(&mut self) -> Option<i32> {
        let ended = timeout(ENDS_WITHIN, self.tree.wait()).await;
        ended.ok()?.ok().as_ref().and_then(ExitStatus::code)
    }
}

/// What was read, 0 at the end or on an error. One that is closed never answers.
async fn read_of(pipe: &mut Option<impl AsyncRead + Unpin>, into: &mut [u8]) -> usize {
    match pipe {
        Some(pipe) => pipe.read(into).await.unwrap_or(0),
        None => pending().await,
    }
}

/// A text without the sequences that colour it or move the cursor.
fn plain(said: &str) -> String {
    let mut text = String::with_capacity(said.len());
    let mut chars = said.chars();
    while let Some(one) = chars.next() {
        match one {
            '\u{1b}' => match chars.next() {
                // A control sequence ends at its first letter or sign past the parameters.
                Some('[') => {
                    let _ = chars.find(|last| ('@'..='~').contains(last));
                }
                // A command to the terminal, as a link, ends at a bell or another escape.
                Some(']') => {
                    let _ = chars.find(|last| matches!(last, '\u{7}' | '\\'));
                }
                _ => {}
            },
            '\r' => {}
            one => text.push(one),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_and_links_of_a_terminal_are_left_out() {
        let said = "\u{1b}[94mhttps://a.example\u{1b}[0m\r\n\u{1b}]8;;https://b.example\u{7}here\u{1b}]8;;\u{7}";

        assert_eq!(plain(said), "https://a.example\nhere");
        // Cut in the middle of a sequence, nothing of it is kept.
        assert_eq!(plain("ab\u{1b}[9"), "ab");
    }
}
