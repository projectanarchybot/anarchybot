//! What goes through the pipes: one JSON line each way, and after a `sound` line that many bytes
//! of sound.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What is spoken comes as 16-bit samples of one channel, this many a second.
pub const SAMPLE_RATE: u32 = 24_000;
/// What is heard comes as 16-bit samples of one channel, this many a second.
pub const HEARD_RATE: u32 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    Pt,
    En,
    Es,
}

/// How long the person is quiet before what they were saying is taken as ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pause {
    Short,
    #[default]
    Normal,
    Long,
}

impl Pause {
    /// The quiet that ends it, in thousandths of a second.
    #[must_use]
    pub fn millis(self) -> u16 {
        match self {
            Self::Short => 400,
            Self::Normal => 600,
            Self::Long => 1_200,
        }
    }
}

/// The speed a voice speaks at, in hundredths: what it speaks at unless told otherwise.
pub const NORMAL_SPEED: u16 = 100;

fn normal_speed() -> u16 {
    NORMAL_SPEED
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
    Install {
        /// The voice of English too.
        #[serde(default)]
        english: bool,
    },
    CancelInstall,
    Remove,
    Hear {
        files: Vec<PathBuf>,
        names: Vec<String>,
        /// Given for a sound that is read by its times: the second of the whole the recording
        /// begins at. Each stretch of speech is then on a line of its own, after its time.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<u32>,
    },
    Speak {
        text: String,
        /// Of who asks, for a text that does not show its own.
        language: Language,
        /// One of the closed list of the program. Any other is read by the one it comes with.
        voice: String,
        #[serde(default = "normal_speed")]
        speed: u16,
    },
    /// Hears as the person speaks: the sound follows in `frames`, until `stop`.
    Listen {
        language: Language,
        #[serde(default)]
        pause: Pause,
    },
    /// Followed by that many bytes of sound: 16-bit samples of one channel, at [`HEARD_RATE`].
    Frames {
        of: u64,
        bytes: usize,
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
    Heard {
        texts: Vec<String>,
    },
    Sound {
        bytes: usize,
    },
    /// The person has been speaking for a while: not a cough.
    Speech,
    /// What was understood so far of what is being said.
    Partial {
        text: String,
    },
    /// The person ended what they were saying.
    Said {
        text: String,
    },
    /// Answers an empty frame, which ends what was being said: empty when nothing was.
    Released {
        text: String,
    },
    Done,
    Failed {
        why: Failure,
    },
}

/// How the voice stands on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(flatten)]
    pub state: State,
    /// Whether it can speak and hear, which more being downloaded does not change.
    pub ready: bool,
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
    /// Already on this machine.
    pub there: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PartKind {
    Hearing,
    Speaking,
    /// The hearing of a call.
    Live,
    English,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unable {
    Platform,
    Processor,
    Memory,
}

/// What the live hearing tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// The person has been speaking for a while.
    Speech,
    Partial(String),
    Said(String),
    /// What was said up to an empty frame, which a person who holds to speak lets go with.
    Released(String),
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
