//! Being asked to end.

use std::io;

use tokio::signal::{
    self,
    unix::{SignalKind, signal},
};

/// Waits until the program is asked to end: `SIGINT` or `SIGTERM`.
///
/// # Errors
///
/// Fails when they cannot be listened for.
pub async fn stop_asked() -> io::Result<()> {
    let mut terminate = signal(SignalKind::terminate())?;
    tokio::select! {
        result = signal::ctrl_c() => result,
        _ = terminate.recv() => Ok(()),
    }
}
