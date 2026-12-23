//! The ports listened on by processes working in a folder, as each system tells them.

#[cfg_attr(unix, path = "unix.rs")]
#[cfg_attr(windows, path = "windows.rs")]
mod system;

use std::{process::Stdio, time::Duration};

use anarchy_platform::env::inherited;
use tokio::{process::Command, time::timeout};

pub use system::listening;

/// How long listing what listens may take.
const PATIENCE: Duration = Duration::from_secs(5);

/// What a program that lists what listens writes, with nothing of the server in its variables.
/// `None` when it cannot be run or takes too long.
async fn said_by(mut program: Command) -> Option<Vec<u8>> {
    let listed = program
        .env_clear()
        .envs(inherited())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let listed = timeout(PATIENCE, listed).await.ok()?.ok()?;
    Some(listed.stdout)
}
