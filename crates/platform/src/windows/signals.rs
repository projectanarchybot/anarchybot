//! Being asked to end: by the console, by the system, or by another run of this program through a
//! pipe named after the data folder. Only the person who started the server, and administrators,
//! may write into that pipe.

use std::{io, path, path::Path, time::Duration};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions},
    signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_logoff, ctrl_shutdown},
    time::{sleep, timeout},
};

/// What is written into the pipe to ask.
const WORD: [u8; 4] = *b"stop";
/// How long one that connected has to say it, and one that asked waits for the end.
const PATIENCE: Duration = Duration::from_secs(5);
const LONGEST_END: Duration = Duration::from_secs(60);
/// Another one is being answered.
const PIPE_BUSY: i32 = 231;
/// The name of a pipe may not be longer than 256.
const LONGEST_NAME: usize = 200;

/// What a server waits on to end.
#[derive(Debug)]
pub struct Stop(NamedPipeServer);

impl Stop {
    /// Listens for who asks the server of `data` to end.
    ///
    /// # Errors
    ///
    /// Fails when the pipe cannot be made, as when a server of the same data is running.
    pub fn listen(data: &Path) -> io::Result<Self> {
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(true)
            .create(pipe_name(data))
            .map(Self)
    }

    /// Waits until the program is asked to end: Ctrl+C or Ctrl+Break, the window closed, the
    /// person signing out, the computer turning off, or `anarchy-bot stop`.
    ///
    /// # Errors
    ///
    /// Fails when they cannot be listened for.
    pub async fn asked(&mut self) -> io::Result<()> {
        let (mut interrupted, mut broken, mut closed) = (ctrl_c()?, ctrl_break()?, ctrl_close()?);
        let (mut signed_out, mut turned_off) = (ctrl_logoff()?, ctrl_shutdown()?);
        tokio::select! {
            _ = interrupted.recv() => {}
            _ = broken.recv() => {}
            _ = closed.recv() => {}
            _ = signed_out.recv() => {}
            _ = turned_off.recv() => {}
            asked = self.word() => asked?,
        }
        Ok(())
    }

    async fn word(&mut self) -> io::Result<()> {
        loop {
            self.0.connect().await?;
            let mut said = [0; WORD.len()];
            let heard = timeout(PATIENCE, self.0.read_exact(&mut said)).await;
            if matches!(heard, Ok(Ok(_))) && said == WORD {
                return Ok(());
            }
            self.0.disconnect()?;
        }
    }

    /// Keeps whoever asked waiting until this program is gone: the system closes the pipe then.
    pub fn keep_until_exit(self) {
        std::mem::forget(self);
    }
}

/// Asks the server of `data` to end and waits until it has. `false` when none is running.
///
/// # Errors
///
/// Fails when it cannot be asked, or does not end.
pub async fn ask_to_stop(data: &Path) -> io::Result<bool> {
    let name = pipe_name(data);
    let mut pipe = loop {
        match ClientOptions::new().open(&name) {
            Ok(pipe) => break pipe,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) if error.raw_os_error() == Some(PIPE_BUSY) => {
                sleep(Duration::from_millis(100)).await;
            }
            Err(error) => return Err(error),
        }
    };
    pipe.write_all(&WORD).await?;
    // The server keeps its end until it is gone: reading ends then, with an error or with nothing.
    let mut rest = Vec::new();
    let _ = timeout(LONGEST_END, pipe.read_to_end(&mut rest))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "the server did not end"))?;
    Ok(true)
}

/// One pipe for each data folder, however it is written.
pub(super) fn pipe_name(data: &Path) -> String {
    let whole = path::absolute(data).unwrap_or_else(|_| data.to_owned());
    let plain: Vec<char> = whole
        .to_string_lossy()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let tail: String = plain[plain.len().saturating_sub(LONGEST_NAME)..]
        .iter()
        .collect();
    format!(r"\\.\pipe\anarchy-bot-{tail}")
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[tokio::test]
    async fn only_the_one_that_says_the_word_ends_it() -> Result<()> {
        let data = tempfile::tempdir()?;
        ensure!(!ask_to_stop(data.path()).await?, "nothing listens");
        let mut stop = Stop::listen(data.path())?;
        ensure!(Stop::listen(data.path()).is_err(), "a second server");
        let name = pipe_name(data.path());

        let asked = tokio::spawn(async move {
            stop.asked().await?;
            drop(stop);
            io::Result::Ok(())
        });
        let mut other = ClientOptions::new().open(&name)?;
        other.write_all(b"else").await?;
        drop(other);
        sleep(Duration::from_millis(100)).await;
        ensure!(!asked.is_finished(), "another word ended it");

        ensure!(ask_to_stop(&data.path().join(".")).await?);
        asked.await??;
        Ok(())
    }
}
