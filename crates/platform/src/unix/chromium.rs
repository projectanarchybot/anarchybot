//! A Chromium driven through a pipe: here, its descriptors 3 and 4.

use std::{ffi::OsString, io, path::Path, process::Stdio};

use tokio::process::{ChildStderr, ChildStdin, ChildStdout, Command};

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
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", PIPES])
        .arg(program)
        .args(args)
        .env_clear()
        .envs(inherited())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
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
