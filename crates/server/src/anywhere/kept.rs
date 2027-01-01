//! What a home keeps of its account: its key, which never leaves it, and the name it was given.

use std::{fs, io::ErrorKind, path::Path};

use anarchy_line::{Identity, PORTS};
use anarchy_platform::files::create_private_folder;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::{https, visits::remove};

const KEY: &str = "identity";
const LINKED: &str = "link.json";
/// There while the person turned off getting in by e-mail: it holds for any account.
const SURE_OFF: &str = "sure-off";
/// Where the bridge last answered.
const PORT: &str = "port";

/// What the service said of this home.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Linked {
    pub(super) name: String,
    pub(super) label: String,
    pub(super) ticket_key: String,
    /// Where the bridge takes the visitors of the name.
    #[serde(default = "first_port")]
    pub(super) port: u16,
    /// The e-mail of the account, with its middle left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) account: Option<String>,
    /// Asked to be taken out, and the bridge not told yet.
    #[serde(default)]
    pub(super) leaving: bool,
    /// When the last list of computers taken was made, so that an older one is not taken again.
    #[serde(default)]
    pub(super) homes_made: i64,
}

fn first_port() -> u16 {
    PORTS[0]
}

/// Whether who the person confirmed by e-mail gets in without being asked about.
pub(super) fn sure(folder: &Path) -> bool {
    !folder.join(SURE_OFF).exists()
}

pub(super) fn keep_sure(folder: &Path, on: bool) -> Result<()> {
    if !on {
        create_private_folder(folder)?;
        return https::keep(folder, SURE_OFF, &[]).context("could not keep the choice");
    }
    Ok(remove(&folder.join(SURE_OFF))?)
}

/// The port the bridge last answered at, when one ever did.
pub(super) fn port(folder: &Path) -> Option<u16> {
    fs::read_to_string(folder.join(PORT)).ok()?.parse().ok()
}

pub(super) fn keep_port(folder: &Path, port: u16) -> Result<()> {
    create_private_folder(folder)?;
    https::keep(folder, PORT, port.to_string().as_bytes()).context("could not keep the port")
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
        return Ok(remove(&folder.join(LINKED))?);
    };
    create_private_folder(folder)?;
    let text = serde_json::to_vec(linked)?;
    https::keep(folder, LINKED, &text).context("could not keep the account of this home")
}
