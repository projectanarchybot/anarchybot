//! Being asked to end.

use std::io;

use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_logoff, ctrl_shutdown};

/// Waits until the program is asked to end: Ctrl+C or Ctrl+Break, the window closed, the person
/// signing out or the computer turning off.
///
/// # Errors
///
/// Fails when they cannot be listened for.
pub async fn stop_asked() -> io::Result<()> {
    let (mut interrupted, mut broken, mut closed) = (ctrl_c()?, ctrl_break()?, ctrl_close()?);
    let (mut signed_out, mut turned_off) = (ctrl_logoff()?, ctrl_shutdown()?);
    tokio::select! {
        _ = interrupted.recv() => {}
        _ = broken.recv() => {}
        _ = closed.recv() => {}
        _ = signed_out.recv() => {}
        _ = turned_off.recv() => {}
    }
    Ok(())
}
