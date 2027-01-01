//! A Chromium driven through a pipe: here, its descriptors 3 and 4.

use std::{ffi::OsString, io, path::Path, process::Stdio};

use tokio::process::{ChildStdin, ChildStdout, Command};

use super::process::Tree;
use crate::{Driven, env::inherited};

/// Only a shell can give a program those descriptors. The program and its options go as
/// arguments, never as text of the shell.
const PIPES: &str = r#"exec "$0" "$@" 3<&0 4>&1 </dev/null >/dev/null"#;

/// A Chromium that was started, with both ends of its pipe.
pub type Started = Driven<ChildStdin, ChildStdout>;

/// Starts Chromium with `args`, which ask it to be driven through a pipe.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn spawn(program: &Path, args: &[OsString]) -> io::Result<Started> {
    let mut command = shell(program, args);
    command.env_clear().envs(inherited());
    driven(command)
}

/// The same for one the person looks at, which is theirs and gets all they have: their screen,
/// their language, their sound.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn spawn_seen(program: &Path, args: &[OsString]) -> io::Result<Started> {
    driven(shell(program, args))
}

fn shell(program: &Path, args: &[OsString]) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", PIPES])
        .arg(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn driven(command: Command) -> io::Result<Started> {
    let mut tree = Tree::spawn(command)?;
    let (input, output, errors) = tree
        .take_pipes()
        .ok_or_else(|| io::Error::other("a pipe is missing"))?;
    Ok(Driven {
        tree,
        input,
        output,
        errors,
    })
}
