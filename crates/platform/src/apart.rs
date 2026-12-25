//! A program that goes on after the one that started it.

use std::{
    ffi::OsString,
    fs::File,
    io,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use crate::system::process::spawn_apart;

/// Starts a program that goes on after this one, with nothing typed here reaching it. What it
/// says goes wrong is written to `errors`.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn start_apart(program: &Path, args: &[OsString], errors: File) -> io::Result<Child> {
    let mut command = Command::new(program);
    command.args(args);
    quiet(&mut command, errors)
}

/// The same for one that has to outlive the service of the person this may run in, which ends
/// with it everything of its own: it goes into a unit of its own, when systemd takes it.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn start_outside_service(program: &Path, args: &[OsString], errors: File) -> io::Result<Child> {
    let in_service = cfg!(target_os = "linux")
        && std::fs::read_to_string("/proc/self/cgroup")
            .is_ok_and(|groups| groups.contains("anarchy-bot.service"));
    if in_service {
        let mut command = Command::new("systemd-run");
        command
            .args(["--user", "--scope", "--quiet", "--collect", "--"])
            .arg(program)
            .args(args);
        if let Ok(mut child) = quiet(&mut command, errors.try_clone()?) {
            // It stays as the program it starts. One that ends at once could not make the unit.
            std::thread::sleep(Duration::from_millis(500));
            if !matches!(child.try_wait(), Ok(Some(_))) {
                return Ok(child);
            }
        }
    }
    start_apart(program, args, errors)
}

fn quiet(command: &mut Command, errors: File) -> io::Result<Child> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(errors);
    spawn_apart(command)
}
