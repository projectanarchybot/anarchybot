//! What the person chose on the card "O programa", kept in the data folder, so that `open` and
//! the icon know it with the server stopped.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

const FILE: &str = "desk.json";
const TOLD: &str = "window-told";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// Open in a window of its own; otherwise in the usual browser.
    pub window: bool,
    /// Show the icon by the clock.
    pub icon: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            window: true,
            icon: true,
        }
    }
}

impl Choice {
    /// What was chosen. A file that is missing or broken says nothing.
    #[must_use]
    pub fn read(data: &Path) -> Self {
        fs::read(data.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Whether anything was ever chosen here.
    #[must_use]
    pub fn written(data: &Path) -> bool {
        data.join(FILE).exists()
    }

    /// # Errors
    ///
    /// Fails when the data folder cannot be written.
    pub fn write(self, data: &Path) -> io::Result<()> {
        // Whole or not at all: it is read by another program at any moment.
        let new = data.join(format!("{FILE}.new"));
        fs::write(&new, serde_json::to_vec(&self)?)?;
        fs::rename(new, data.join(FILE))
    }
}

/// Where it is written down that the person read that closing the window stops nothing.
fn told(data: &Path) -> PathBuf {
    data.join(TOLD)
}

/// Whether that is still to be said.
pub(crate) fn to_tell(data: &Path) -> bool {
    !told(data).exists()
}

pub(crate) fn was_told(data: &Path) {
    if let Err(error) = fs::write(told(data), "") {
        tracing::warn!(%error, "could not write down that the window was explained");
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    /// Catches a choice lost between the programs, or a broken file that turns the icon off.
    #[test]
    fn what_was_chosen_is_read_back_and_a_broken_file_says_nothing() -> Result<()> {
        let data = tempfile::tempdir()?;
        ensure!(Choice::read(data.path()) == Choice::default());

        let chosen = Choice {
            window: false,
            icon: false,
        };
        chosen.write(data.path())?;
        ensure!(Choice::read(data.path()) == chosen);

        fs::write(data.path().join(FILE), "{\"window\":false}")?;
        ensure!(Choice::read(data.path()).icon, "what is not said is on");
        fs::write(data.path().join(FILE), "not json")?;
        ensure!(Choice::read(data.path()) == Choice::default());
        Ok(())
    }

    /// Catches the window explaining itself every time.
    #[test]
    fn closing_the_window_is_explained_once() -> Result<()> {
        let data = tempfile::tempdir()?;
        ensure!(to_tell(data.path()));
        was_told(data.path());
        ensure!(!to_tell(data.path()));
        Ok(())
    }
}
