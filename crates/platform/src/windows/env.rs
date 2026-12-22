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
