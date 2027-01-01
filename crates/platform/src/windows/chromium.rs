//! A Chromium driven through a pipe: here, two handles it inherits and is told the numbers of.

use std::{
    ffi::OsString,
    fs::File,
    io,
    os::windows::io::{AsRawHandle, OwnedHandle},
    path::Path,
    process::Stdio,
};

use tokio::process::Command;

use super::process::Tree;
use crate::{Driven, env::inherited};

/// The end of a pipe the server keeps, as a copy no program inherits: an end held by a child
/// would keep the pipe open after the other side is gone.
fn kept(end: impl Into<OwnedHandle>) -> io::Result<tokio::fs::File> {
    let inherited_by_children: OwnedHandle = end.into();
    let copy = inherited_by_children.try_clone()?;
    Ok(File::from(copy).into())
}

/// A Chromium that was started, with both ends of its pipe.
pub type Started = Driven<tokio::fs::File, tokio::fs::File>;

/// Starts Chromium with `args`, which ask it to be driven through a pipe.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn spawn(program: &Path, args: &[OsString]) -> io::Result<Started> {
    let mut command = Command::new(program);
    command.env_clear().envs(inherited());
    driven(command, args)
}

/// The same for one the person looks at, which is theirs and gets all they have.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn spawn_seen(program: &Path, args: &[OsString]) -> io::Result<Started> {
    driven(Command::new(program), args)
}

fn driven(mut command: Command, args: &[OsString]) -> io::Result<Started> {
    let (to_browser, browser_reads) = interprocess::unnamed_pipe::pipe()?;
    let (browser_writes, from_browser) = interprocess::unnamed_pipe::pipe()?;
    let (input, output) = (kept(to_browser)?, kept(from_browser)?);
    let (browser_reads, browser_writes) = (
        OwnedHandle::from(browser_reads),
        OwnedHandle::from(browser_writes),
    );
    command
        .args(args)
        .arg(format!(
            "--remote-debugging-io-pipes={},{}",
            browser_reads.as_raw_handle().addr(),
            browser_writes.as_raw_handle().addr()
        ))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut tree = Tree::spawn(command)?;
    let errors = tree
        .take_errors()
        .ok_or_else(|| io::Error::other("a pipe is missing"))?;
    Ok(Driven {
        tree,
        input,
        output,
        errors,
    })
}
