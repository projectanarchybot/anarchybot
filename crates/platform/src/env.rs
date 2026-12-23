//! The variables of the server that what it starts may see. Everything else, secrets included,
//! has to be passed on purpose.

use std::ffi::OsString;

pub use crate::system::env::{GIT, GIT_SETTINGS, moved_home, own_home};

/// What means the same on every system.
const COMMON: &[&str] = &[
    "PATH",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TZ",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "NODE_EXTRA_CA_CERTS",
    "SSL_CERT_DIR",
    "SSL_CERT_FILE",
];

/// What anything started on behalf of the person inherits from the server, and nothing else.
pub fn inherited() -> impl Iterator<Item = (&'static str, OsString)> {
    present(COMMON.iter().chain(crate::system::env::OWN))
}

/// Those of `names` that are set, with their values.
pub fn present<'a>(
    names: impl IntoIterator<Item = &'a &'static str>,
) -> impl Iterator<Item = (&'static str, OsString)> {
    names
        .into_iter()
        .filter_map(|name| Some((*name, std::env::var_os(name)?)))
}
