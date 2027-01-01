//! What happened to the server, in marks of its own: when it was out and why, what it changed to,
//! its copies and what was repaired. Never words of a conversation, and never a guess. Kept in a
//! file beside the database, so that going back to a copy does not undo it and a damaged database
//! does not hide it.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use anarchy_core::{WhyOut, now};
use serde::{Deserialize, Serialize};

use crate::{fixing::Part, pulse};

const FILE: &str = "happened.json";
const KEPT: i64 = 90 * 24 * 60 * 60 * 1000;
/// A server that falls over and over says it this many times at most.
const MOST: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "what",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum What {
    /// The server was out from `from` until the mark.
    Out {
        from: i64,
        why: WhyOut,
    },
    /// It came back as another version.
    Version {
        from: i64,
        version: String,
        newer: bool,
    },
    /// Everything went back to how it was at `to`.
    WentBack {
        to: i64,
    },
    NotWentBack,
    Copied {
        bytes: u64,
    },
    NotCopied,
    /// What the repair put right by itself.
    Repaired {
        part: Part,
    },
    DiskShort,
    /// Room freed in the night, by itself.
    Freed {
        bytes: u64,
    },
    /// A tool of the bots changed to another version by itself.
    ToolUpdated {
        tool: String,
        version: String,
    },
    /// The owner said that another computer under the name of a server of the account is theirs.
    ServerConfirmed {
        server: String,
    },
    /// The owner let another computer of the account take the copy kept here.
    CopyHandedOver {
        server: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mark {
    pub(crate) at: i64,
    #[serde(flatten)]
    pub(crate) what: What,
}

#[derive(Debug)]
pub(crate) struct History {
    file: PathBuf,
    writing: Mutex<()>,
}

impl History {
    pub(crate) fn new(data: &Path) -> Self {
        Self {
            file: data.join(FILE),
            writing: Mutex::new(()),
        }
    }

    /// The oldest first.
    pub(crate) fn read(&self) -> Vec<Mark> {
        let kept: Vec<Mark> = fs::read(&self.file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        since(kept, now() - KEPT)
    }

    pub(crate) fn note(&self, what: What) {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut marks = self.read();
        marks.push(Mark { at: now(), what });
        marks.drain(..marks.len().saturating_sub(MOST));
        if let Err(error) = pulse::write(&self.file, &marks) {
            tracing::warn!(%error, "could not note what happened");
        }
    }
}

fn since(mut marks: Vec<Mark>, from: i64) -> Vec<Mark> {
    marks.retain(|mark| mark.at >= from);
    marks
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn what_is_noted_is_read_again_and_the_old_is_let_go() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let history = History::new(folder.path());
        ensure!(history.read().is_empty());
        history.note(What::DiskShort);
        history.note(What::Copied { bytes: 10 });

        let kept = History::new(folder.path()).read();

        ensure!(
            kept.len() == 2 && kept[0].what == What::DiskShort,
            "{kept:?}"
        );
        ensure!(since(kept, now() + 1).is_empty());
        Ok(())
    }

    #[test]
    fn no_more_than_the_last_ones_are_kept() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let history = History::new(folder.path());
        for bytes in 0..MOST + 5 {
            history.note(What::Copied {
                bytes: bytes as u64,
            });
        }

        let kept = history.read();

        ensure!(kept.len() == MOST);
        ensure!(kept[0].what == What::Copied { bytes: 5 }, "{:?}", kept[0]);
        Ok(())
    }
}
