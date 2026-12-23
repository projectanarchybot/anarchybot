//! Being asked to end.

use std::{io, path::Path};

use tokio::signal::{
    self,
    unix::{SignalKind, signal},
};

/// What a server waits on to end. Here it is the signals of the system, with nothing to prepare.
#[derive(Debug)]
pub struct Stop;

impl Stop {
    /// # Errors
    ///
    /// Never fails.
    pub fn listen(_data: &Path) -> io::Result<Self> {
        Ok(Self)
    }

    /// Waits until the program is asked to end: `SIGINT` or `SIGTERM`.
    ///
    /// # Errors
    ///
    /// Fails when they cannot be listened for.
    pub async fn asked(&mut self) -> io::Result<()> {
        let mut terminate = signal(SignalKind::terminate())?;
        tokio::select! {
            result = signal::ctrl_c() => result,
            _ = terminate.recv() => Ok(()),
        }
    }

    /// Keeps whoever asked waiting until this program is gone.
    pub fn keep_until_exit(self) {}
}
