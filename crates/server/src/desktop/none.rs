//! Services and terminals do it here.

use std::{ffi::OsString, process::ExitCode};

/// Nothing is taken: every word is for the program itself.
pub(crate) async fn run(_args: &[OsString]) -> Option<ExitCode> {
    None
}
