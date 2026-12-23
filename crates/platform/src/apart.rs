//! A program that goes on after the one that started it.

use std::{
    ffi::OsString,
    fs::File,
    io,
    path::Path,
    process::{Child, Command, Stdio},
};

use crate::system::process::apart;

/// Starts a program that goes on after this one, with nothing typed here reaching it. What it
/// says goes wrong is written to `errors`.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn start_apart(program: &Path, args: &[OsString], errors: File) -> io::Result<Child> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(errors);
    apart(&mut command);
    command.spawn()
}
