use std::{ffi::OsString, path::Path};

/// What makes `folder` the home of a program that is given nothing else.
pub fn own_home(folder: &Path) -> impl Iterator<Item = (&'static str, OsString)> {
    [("HOME", folder.into())].into_iter()
}

/// What moves every folder a program keeps its things in into `folder`, over what it inherits.
pub fn moved_home(folder: &Path) -> impl Iterator<Item = (&'static str, OsString)> {
    [
        ("HOME", ""),
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
        ("XDG_STATE_HOME", ".local/state"),
        ("XDG_CACHE_HOME", ".cache"),
    ]
    .into_iter()
    .map(|(name, below)| (name, folder.join(below).into()))
}

pub(crate) const OWN: &[&str] = &[
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TMPDIR",
    "XDG_CACHE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
];

/// What Git gets, when it only reads.
pub const GIT: &[&str] = &["PATH", "HOME", "XDG_CONFIG_HOME"];
/// Settings Git needs here on top of its own.
pub const GIT_SETTINGS: &[&str] = &[];
