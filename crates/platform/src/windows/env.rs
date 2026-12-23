use std::{ffi::OsString, path::Path};

use crate::env::present;

/// What makes `folder` the home of a program that is given nothing else, beside what Windows
/// itself needs to run one.
pub fn own_home(folder: &Path) -> impl Iterator<Item = (&'static str, OsString)> {
    let system = present(&["SystemRoot", "SystemDrive", "TEMP", "TMP"]);
    [("HOME", folder.into()), ("USERPROFILE", folder.into())]
        .into_iter()
        .chain(system)
}

pub(crate) const OWN: &[&str] = &[
    "USERPROFILE",
    "USERNAME",
    "HOMEDRIVE",
    "HOMEPATH",
    "APPDATA",
    "LOCALAPPDATA",
    "PROGRAMDATA",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramW6432",
    "SystemRoot",
    "SystemDrive",
    "windir",
    "COMSPEC",
    "PATHEXT",
    "TEMP",
    "TMP",
    // Where Claude Code finds the Bash it needs.
    "CLAUDE_CODE_GIT_BASH_PATH",
];

/// What Git gets, when it only reads.
pub const GIT: &[&str] = &[
    "PATH",
    "PATHEXT",
    "SystemRoot",
    "USERPROFILE",
    "TEMP",
    "TMP",
];
/// Settings Git needs here on top of its own. Without the settings of the system, which are not
/// read, the line endings of a checkout would make every file look changed.
pub const GIT_SETTINGS: &[&str] = &["-c", "core.autocrlf=true"];
