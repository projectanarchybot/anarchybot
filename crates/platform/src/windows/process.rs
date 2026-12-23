//! A program and everything it starts, ended together: here, a Job Object that kills what is in
//! it when closed. The program is in the job before it runs, so nothing it starts escapes.

use std::{
    ffi::OsString,
    fs::File,
    io,
    os::windows::process::CommandExt,
    path::Path,
    process::{ExitStatus, Stdio},
};

use process_wrap::tokio::{ChildWrapper, CommandWrap, CreationFlags, JobObject, KillOnDrop};
use tokio::process::{ChildStderr, ChildStdin, ChildStdout, Command};
use win32job::{ExtendedLimitInfo, Job};

/// A console of its own that nobody sees: what is typed into the window of the server, Ctrl+C
/// included, does not reach it.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Ctrl+Break of this console does not reach it.
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Killed when dropped.
#[derive(Debug)]
pub struct Tree {
    child: Box<dyn ChildWrapper>,
}

impl Tree {
    /// # Errors
    ///
    /// Fails when the program cannot be started or put in a job.
    pub fn spawn(command: Command) -> io::Result<Self> {
        let child = CommandWrap::from(command)
            .wrap(CreationFlags(CREATE_NO_WINDOW))
            .wrap(KillOnDrop)
            .wrap(JobObject)
            .spawn()?;
        Ok(Self { child })
    }

    /// The pipes that were asked for, once.
    pub fn take_pipes(&mut self) -> Option<(ChildStdin, ChildStdout, ChildStderr)> {
        Some((
            self.child.stdin().take()?,
            self.child.stdout().take()?,
            self.child.stderr().take()?,
        ))
    }

    /// What it says went wrong, once, of one that has no other pipe.
    pub fn take_errors(&mut self) -> Option<ChildStderr> {
        self.child.stderr().take()
    }

    /// How the program itself ended, if it did.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be asked.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.inner_mut().try_wait()
    }

    /// Waits for the program itself, not for what it started.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be waited for.
    pub async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.inner_mut().wait().await
    }

    /// Kills the program and all it started.
    pub fn kill(&mut self) {
        // An error means that nothing of the job is left.
        let _ = self.child.start_kill();
    }
}

/// A program of the server itself, ended when dropped with all it started.
pub type Helper = Tree;

/// Starts a helper with pipes to talk to it.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn helper(command: Command) -> io::Result<(Helper, ChildStdin, ChildStdout)> {
    let mut tree = Tree::spawn(command)?;
    let pipes = tree.child.stdin().take().zip(tree.child.stdout().take());
    let (input, output) = pipes.ok_or_else(|| io::Error::other("a pipe is missing"))?;
    Ok((tree, input, output))
}

/// Keeps a program from opening a window of its own, which it would when the server has none.
pub fn without_window(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

/// Has Windows end with this program everything it starts from now on, however it ends. One killed
/// while it starts another would leave that one stopped for good, holding its files, because a
/// [`Tree`] is only put in its job after it exists.
///
/// # Errors
///
/// Fails when Windows refuses the job.
pub fn end_all_with_this() -> io::Result<()> {
    let mut ends_all = ExtendedLimitInfo::new();
    ends_all.limit_kill_on_job_close();
    let job = Job::create_with_limit_info(&ends_all).map_err(io::Error::other)?;
    job.assign_current_process().map_err(io::Error::other)?;
    // Closed by Windows, when this program is no more.
    let _ = job.into_handle();
    Ok(())
}

/// Starts a program that goes on after this one: no window, no console of this one, nothing typed
/// here reaching it. What it says goes wrong is written to `errors`.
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
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(errors)
        .spawn()
}
