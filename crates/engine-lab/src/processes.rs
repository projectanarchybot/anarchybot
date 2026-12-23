//! Whether what was started still runs, which each system tells in its own way.

use std::time::Duration;

use anyhow::{Result, bail};

/// Whether a process still runs. On Unix a zombie only waits to be collected.
#[cfg(unix)]
#[must_use]
pub fn runs(process: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{process}/stat")).unwrap_or_default();
    stat.rsplit_once(')')
        .is_some_and(|(_, rest)| !rest.trim_start().starts_with(['Z', 'X']))
}

#[cfg(windows)]
#[must_use]
pub fn runs(process: u32) -> bool {
    use sysinfo::{Pid, ProcessesToUpdate, System};

    let id = Pid::from_u32(process);
    System::new().is_ok_and(|mut system| {
        system.refresh_processes(ProcessesToUpdate::Some(&[id]), true);
        system.process(id).is_some()
    })
}

/// Waits until none of these processes runs.
///
/// # Errors
///
/// Fails when one of them goes on.
pub async fn until_stopped(processes: &[u32]) -> Result<()> {
    for _ in 0..2000 {
        if !processes.iter().any(|process| runs(*process)) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    bail!("left running: {processes:?}")
}
