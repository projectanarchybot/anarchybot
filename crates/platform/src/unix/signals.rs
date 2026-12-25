//! Being asked to end: by the signals of the system, which another run of this program sends to
//! the server whose number is kept in the data folder.

use std::{
    fs::{self, File, OpenOptions},
    future::pending,
    io::{self, Write},
    path::Path,
    process,
    time::Duration,
};

use nix::{
    sys::signal::{Signal, kill},
    unistd::Pid,
};
use tokio::{
    signal::{
        self,
        unix::{SignalKind, signal},
    },
    time::sleep,
};

use super::files;

/// Holds the number of the server of a data folder, locked while it runs.
const RUNNING: &str = "server.pid";
/// How often it is looked whether the server is gone, and how many times.
const LOOK_EVERY: Duration = Duration::from_millis(100);
const LOOKS: u32 = 600;

/// What a server waits on to end.
#[derive(Debug)]
pub struct Stop(File);

impl Stop {
    /// Keeps where to reach the server of `data`.
    ///
    /// # Errors
    ///
    /// Fails when nothing can be written there.
    pub fn listen(data: &Path) -> io::Result<Self> {
        files::create_private_folder(data)?;
        let mut file = files::private_options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(data.join(RUNNING))?;
        // Held by another server of the same data, this one is refused when it opens the data.
        if file.try_lock().is_ok() {
            file.set_len(0)?;
            write!(file, "{}", process::id())?;
        }
        Ok(Self(file))
    }

    /// Waits until the program is asked to end: `SIGINT`, `SIGTERM` or, unless it was started to
    /// outlive it, the terminal it runs in being closed.
    ///
    /// # Errors
    ///
    /// Fails when they cannot be listened for.
    pub async fn asked(&mut self) -> io::Result<()> {
        let mut terminate = signal(SignalKind::terminate())?;
        let mut hung_up = match outlives_terminal() {
            true => None,
            false => Some(signal(SignalKind::hangup())?),
        };
        let closed = async {
            match &mut hung_up {
                Some(hung_up) => hung_up.recv().await,
                None => pending().await,
            }
        };
        tokio::select! {
            result = signal::ctrl_c() => result,
            _ = terminate.recv() => Ok(()),
            _ = closed => Ok(()),
        }
    }

    /// Keeps whoever asked waiting until this program is gone: the system frees the lock then.
    pub fn keep_until_exit(self) {
        std::mem::forget(self.0);
    }
}

/// Whether this program was started to go on without its terminal, as `nohup` does: listening for
/// the signal would undo that.
#[cfg(target_os = "linux")]
fn outlives_terminal() -> bool {
    fs::read_to_string("/proc/self/status").map_or(true, |status| ignores_hangup(&status))
}

/// The same where the system does not say: the signal is left to do what it would.
#[cfg(not(target_os = "linux"))]
fn outlives_terminal() -> bool {
    true
}

/// Reads the signals a process ignores, of which this is the first bit.
#[cfg(target_os = "linux")]
fn ignores_hangup(status: &str) -> bool {
    status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .and_then(|set| u64::from_str_radix(set.trim(), 16).ok())
        .is_none_or(|set| set & 1 == 1)
}

/// Asks the server of `data` to end and waits until it has. `false` when none is running.
///
/// # Errors
///
/// Fails when it cannot be asked, or does not end.
pub async fn ask_to_stop(data: &Path) -> io::Result<bool> {
    let kept = data.join(RUNNING);
    let file = match OpenOptions::new().write(true).open(&kept) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    let mut asked = false;
    for _ in 0..LOOKS {
        // Free when no server holds it: what is written there is of one that is gone.
        if file.try_lock().is_ok() {
            return Ok(asked);
        }
        // Empty for the moment between the lock and the writing.
        if !asked && let Ok(number) = fs::read_to_string(&kept)?.parse() {
            kill(Pid::from_raw(number), Signal::SIGTERM)?;
            asked = true;
        }
        sleep(LOOK_EVERY).await;
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "the server did not end",
    ))
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[tokio::test]
    async fn only_a_running_server_is_asked_to_end() -> Result<()> {
        let data = tempfile::tempdir()?;
        ensure!(!ask_to_stop(data.path()).await?, "nothing was started");
        drop(Stop::listen(data.path())?);

        ensure!(!ask_to_stop(data.path()).await?, "the server is gone");
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn closing_the_terminal_asks_it_to_end() -> Result<()> {
        if outlives_terminal() {
            return Ok(());
        }
        let data = tempfile::tempdir()?;
        let mut stop = Stop::listen(data.path())?;
        let close = async {
            sleep(LOOK_EVERY).await;
            kill(Pid::this(), Signal::SIGHUP)?;
            pending::<Result<()>>().await
        };
        tokio::select! {
            // First, so that it listens before the terminal closes.
            biased;
            asked = stop.asked() => asked?,
            closed = close => closed?,
            () = sleep(Duration::from_secs(10)) => anyhow::bail!("it was not told"),
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn one_started_to_outlive_its_terminal_is_told_apart() {
        assert!(ignores_hangup("Name:\tx\nSigIgn:\t0000000000001001\n"));
        assert!(!ignores_hangup("Name:\tx\nSigIgn:\t0000000000001000\n"));
        assert!(ignores_hangup("Name:\tx\n"));
    }
}
