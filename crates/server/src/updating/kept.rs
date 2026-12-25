//! What the server remembers about new versions, in a file of its own and not in the database:
//! going back puts an older database in its place, and none of this is to go back with it.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::{Deserialize, Serialize};

use super::{calm::Nights, notes::WhatChanged, write_whole};

const FILE: &str = "state.json";

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Kept {
    /// The number from 1 to 100 this server drew for each version, told to nobody.
    pub(crate) draws: BTreeMap<String, u8>,
    /// The newest version the person was shown.
    pub(crate) shown: Option<String>,
    /// That one, when it was stopped before being taken.
    pub(crate) stopped: Option<String>,
    /// The words on what changed of a version: of the one running, once it is.
    pub(crate) notes: Option<Noted>,
    /// How long a version has waited for a night when nobody uses the server.
    pub(crate) nights: Nights,
    /// When the list of the store is asked for next.
    pub(crate) store_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Noted {
    pub(crate) version: String,
    pub(crate) changes: WhatChanged,
}

impl Kept {
    /// The number of `version`, drawn the first time it is asked for.
    pub(crate) fn draw(&mut self, version: &str) -> u8 {
        *self.draws.entry(version.to_owned()).or_insert_with(|| {
            // With no random numbers, the one that takes a version only when all do.
            getrandom::u32().map_or(100, |number| u8::try_from(number % 100 + 1).unwrap_or(100))
        })
    }
}

/// [`Kept`], read at the start and written with each change.
#[derive(Debug)]
pub(crate) struct Keeping {
    path: PathBuf,
    kept: Mutex<Kept>,
}

impl Keeping {
    pub(crate) fn open(folder: &Path) -> Self {
        let path = folder.join(FILE);
        let kept = fs::read(&path).ok();
        let kept = kept.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            path,
            kept: Mutex::new(kept.unwrap_or_default()),
        }
    }

    pub(crate) fn get(&self) -> Kept {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn change<T>(&self, change: impl FnOnce(&mut Kept) -> T) -> T {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let done = change(&mut kept);
        let written = serde_json::to_vec(&*kept).map_err(std::io::Error::from);
        if let Err(error) = written.and_then(|bytes| write_whole(&self.path, &bytes)) {
            tracing::warn!(%error, "could not keep what is known of new versions");
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn a_number_is_drawn_once_and_kept() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let drawn = Keeping::open(temp.path()).change(|kept| kept.draw("2.0.0"));

        assert!((1..=100).contains(&drawn));
        let again = Keeping::open(temp.path()).change(|kept| kept.draw("2.0.0"));
        assert_eq!(again, drawn);
        Ok(())
    }
}
