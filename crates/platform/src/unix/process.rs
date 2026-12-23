//! A program and everything it starts, ended together: here, a process group.

use std::{
    ffi::OsString,
    fs::File,
    io,
    os::unix::process::CommandExt,
    path::Path,
    process::{ExitStatus, Stdio},
};

use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

/// Killed when dropped.
#[derive(Debug)]
pub struct Tree {
    child: Child,
    /// The process group, until it is killed.
    group: Option<Pid>,
}

impl Tree {
    /// # Errors
    ///
    /// Fails when the program cannot be started.
    pub fn spawn(mut command: Command) -> io::Result<Self> {
        let child = command.process_group(0).kill_on_drop(true).spawn()?;
        let group = child
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .map(Pid::from_raw);
        Ok(Self { child, group })
    }

    /// The pipes that were asked for, once.
    pub fn take_pipes(&mut self) -> Option<(ChildStdin, ChildStdout, ChildStderr)> {
        Some((
            self.child.stdin.take()?,
            self.child.stdout.take()?,
            self.child.stderr.take()?,
        ))
    }

    /// How the program itself ended, if it did.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be asked.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    /// Waits for the program itself, not for what it started.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be waited for.
    pub async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait().await
    }

    /// Kills the program and all it started.
    pub fn kill(&mut self) {
        if let Some(group) = self.group.take() {
            // An error means that nothing of the group is left.
            let _ = killpg(group, Signal::SIGKILL);
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        self.kill();
    }
}

/// A program of the server itself, ended when dropped.
pub type Helper = Child;

/// Starts a helper with pipes to talk to it.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn helper(mut command: Command) -> io::Result<(Helper, ChildStdin, ChildStdout)> {
    let mut child = command.kill_on_drop(true).spawn()?;
    let pipes = child.stdin.take().zip(child.stdout.take());
    let (input, output) = pipes.ok_or_else(|| io::Error::other("a pipe is missing"))?;
    Ok((child, input, output))
}

/// Starts a program that goes on after this one, with nothing typed here reaching it. What it
/// says goes wrong is written to `errors`.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn start_apart(
    program: &Path,
    args: &[OsString],
    errors: File,
) -> io::Result<std::process::Child> {
    std::process::Command::new(program)
        .args(args)
        // Out of the group the terminal signals.
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(errors)
        .spawn()
}

/// Keeps a program from opening a window of its own. There is no such window here.
pub fn without_window(_command: &mut Command) {}

/// What this program starts ends by itself here, when the pipes it reads are closed.
///
/// # Errors
///
/// Never here.
pub fn end_all_with_this() -> io::Result<()> {
    Ok(())
}
