//! What a home keeps of its account: its key, which never leaves it, and the name it was given.

use std::{fs, io::ErrorKind, path::Path};

use anarchy_line::Identity;
use anarchy_platform::files::create_private_folder;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::https;

const KEY: &str = "identity";
const LINKED: &str = "link.json";

/// What the service said of this home.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Linked {
    pub(super) name: String,
    pub(super) label: String,
    pub(super) ticket_key: String,
    /// Asked to be taken out, and the bridge not told yet.
    #[serde(default)]
    pub(super) leaving: bool,
}

/// The key of this home, made the first time it is asked for.
pub(super) fn identity(folder: &Path) -> Result<Identity> {
    let kept = folder.join(KEY);
    match fs::read(&kept) {
        Ok(key) => Ok(Identity::read(&key)?),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let (identity, key) = Identity::make()?;
            create_private_folder(folder)?;
            https::keep(folder, KEY, &key).context("could not keep the key of this home")?;
            Ok(identity)
        }
        Err(error) => Err(error).context("could not read the key of this home"),
    }
}

/// The account this home is of. None when what is kept cannot be read, so that the person joins
/// again.
pub(super) fn linked(folder: &Path) -> Option<Linked> {
    let text = fs::read(folder.join(LINKED)).ok()?;
    serde_json::from_slice(&text)
        .inspect_err(|error| tracing::warn!(%error, "what was kept of the account is unreadable"))
        .ok()
}

pub(super) fn keep_linked(folder: &Path, linked: Option<&Linked>) -> Result<()> {
    let Some(linked) = linked else {
        return match fs::remove_file(folder.join(LINKED)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        };
    };
    create_private_folder(folder)?;
    let text = serde_json::to_vec(linked)?;
    https::keep(folder, LINKED, &text).context("could not keep the account of this home")
}
