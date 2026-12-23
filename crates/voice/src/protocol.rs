//! What goes through the pipes: one JSON line each way, and after a `sound` line that many bytes
//! of sound.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What is spoken comes as 16-bit samples of one channel, this many a second.
pub const SAMPLE_RATE: u32 = 24_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    Pt,
    En,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Request {
    pub id: u64,
    #[serde(flatten)]
    pub ask: Ask,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
pub(crate) enum Ask {
    Status,
    Install,
    CancelInstall,
    Remove,
    Hear {
        files: Vec<PathBuf>,
        names: Vec<String>,
    },
    Speak {
        text: String,
        language: Language,
    },
    /// The sound of the request with this id is not wanted any more.
    Stop {
        of: u64,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Reply {
    pub id: u64,
    #[serde(flatten)]
    pub tell: Tell,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "tell", rename_all = "camelCase")]
pub(crate) enum Tell {
    Status(Status),
    Heard { texts: Vec<String> },
    Sound { bytes: usize },
    Done,
    Failed { why: Failure },
}

/// How the voice stands on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(flatten)]
    pub state: State,
    /// What is downloaded, and what each part weighs.
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum State {
    /// Not downloaded. `failed` says why the last try did not end well.
    Off {
        #[serde(skip_serializing_if = "Option::is_none")]
        failed: Option<Failure>,
    },
    Installing {
        done: u64,
        total: u64,
    },
    On,
    /// This machine cannot run it, so nothing is offered to be downloaded.
    Unable {
        why: Unable,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub kind: PartKind,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PartKind {
    Hearing,
    Speaking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unable {
    Platform,
    Processor,
    Memory,
}

/// Why something asked did not happen, as far as the person can do anything about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
pub enum Failure {
    #[error("there is not enough room on the disk")]
    Disk,
    #[error("the download did not come through")]
    Network,
    #[error("what was downloaded is not what was expected")]
    Checksum,
    #[error("the voice is not on")]
    Off,
    #[error("the voice could not do it")]
    Broken,
}
