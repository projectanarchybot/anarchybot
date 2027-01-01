//! Joining from a terminal, for a server with no browser: the command asks the running server in
//! a file, and the server answers in another, both where only it reads.

use std::{
    fs,
    io::ErrorKind,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_platform::files::create_private_folder;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

use super::{Anywhere, AnywhereSetting, FOLDER, changed};
use crate::{App, https, visits::remove};

const ASKED: &str = "setup";
const ANSWER: &str = "setup.json";
/// Between two looks of each side for what the other wrote.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// What the server says to the terminal.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Setup {
    /// Where to sign in, and the code the page there must show.
    Join { url: String, code: String },
    /// Already of an account, where the computer is called `label`.
    Joined { label: String, site: String },
    /// The word the installer brought was used or is too old.
    Refused,
}

/// Asks the server running on `data` how it joins an account, and waits for up to `patience`.
/// With the word of `invite`, it joins by it. `None` when this program has no service of
/// accounts.
///
/// # Errors
///
/// Fails when what is asked or answered cannot be written or read, or no answer came.
pub async fn set_up(
    data: &Path,
    setting: &AnywhereSetting,
    invite: Option<&str>,
    patience: Duration,
) -> Result<Option<Setup>> {
    if !Anywhere::new(setting, data)?.exists() {
        return Ok(None);
    }
    let folder = data.join(FOLDER);
    create_private_folder(&folder)?;
    let answer = folder.join(ANSWER);
    remove(&answer)?;
    let invite = invite.unwrap_or_default();
    https::keep(&folder, ASKED, invite.as_bytes()).context("could not ask the server")?;
    let deadline = Instant::now() + patience;
    while Instant::now() < deadline {
        sleep(LOOK_EVERY).await;
        let Ok(said) = fs::read(&answer) else {
            continue;
        };
        remove(&answer)?;
        return Ok(Some(serde_json::from_slice(&said)?));
    }
    remove(&folder.join(ASKED))?;
    bail!("the service of accounts was not reached: try again")
}

impl Anywhere {
    /// Takes what the terminal asked, when it did.
    fn heed_terminal(&self) -> Result<bool> {
        let asked = self.folder.join(ASKED);
        let word = match fs::read_to_string(&asked) {
            Ok(word) => word,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        fs::remove_file(asked)?;
        match self.account().and(self.greeting()) {
            Some((label, site)) => self.tell_terminal(&Setup::Joined { label, site })?,
            None if word.is_empty() => self.join_by_code()?,
            None => self.join_by_invite(word),
        }
        Ok(true)
    }

    pub(super) fn tell_terminal(&self, said: &Setup) -> Result<()> {
        create_private_folder(&self.folder)?;
        let said = serde_json::to_vec(said)?;
        https::keep(&self.folder, ANSWER, &said).context("could not answer the terminal")
    }
}

/// Listens to the terminal, for as long as the server runs.
pub(super) async fn heed(app: Arc<App>) {
    loop {
        sleep(LOOK_EVERY).await;
        match app.anywhere.heed_terminal() {
            Ok(true) => changed(&app),
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(error = %format!("{error:#}"), "the terminal was not answered");
            }
        }
    }
}
