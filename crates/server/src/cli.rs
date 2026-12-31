//! The commands of a program that an installer put on the machine: how it stands, signing the
//! tools of the bots in, and changing or removing it by the installer that came with it.

mod account;
pub(crate) mod installed;
mod qr;
#[cfg(windows)]
mod service;
mod status;
mod words;

pub(crate) use status::{sign_in_page, welcome};

use std::{ffi::OsString, fs::File, process::ExitCode};

/// Runs `args` when they are one of these commands. With none at all, a program that was
/// installed says how it stands, and any other starts its server as it always did.
pub(crate) fn run(args: &[OsString]) -> Option<ExitCode> {
    let note = installed::note();
    let verb = match args.first() {
        None if note.is_some() => "status",
        None => return None,
        Some(verb) => verb.to_str()?,
    };
    let note = note.as_ref();
    let rest = args.get(1..).unwrap_or_default();
    let done = match verb {
        "status" => status::show(note),
        "logs" => status::logs(note),
        "account" => account::sign_in(note, rest),
        // Anywhere else, `setup` only joins an account, which the commands of the desktop do.
        "setup" if note.is_none() => return None,
        "setup" | "update" | "uninstall" => installed::change(note, verb, rest),
        #[cfg(windows)]
        "service" => service::run(rest.to_vec()),
        // Windows starts and stops the service of a server, and nobody else.
        #[cfg(windows)]
        "start" | "stop" if note.is_some_and(|note| note.server) => service::control(verb),
        _ => return None,
    };
    Some(done.map_or_else(|error| crate::failed(&error), |()| ExitCode::SUCCESS))
}

/// Where the log goes, when there is no terminal to say it in.
pub(crate) fn log_file(args: &[OsString]) -> Option<File> {
    #[cfg(windows)]
    if args.first().is_some_and(|verb| verb == "service") {
        return service::log_file(args);
    }
    let _ = args;
    None
}
