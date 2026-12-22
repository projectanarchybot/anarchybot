use std::{fmt, str::FromStr, sync::Arc};

use rusqlite::{
    ToSql,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, ValueRef},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

const LONGEST_ID: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("an id has 1 to {LONGEST_ID} letters, digits or hyphens")]
pub struct InvalidId;

/// Identifiers are text because the browser makes some of them. Cloning one is cheap: every piece
/// of an answer carries two.
macro_rules! text_ids {
    ($($name:ident),+) => {$(
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(Arc<str>);

        impl $name {
            #[must_use]
            pub fn random() -> Self {
                Self(uuid::Uuid::new_v4().simple().to_string().into())
            }
        }

        impl FromStr for $name {
            type Err = InvalidId;

            fn from_str(text: &str) -> Result<Self, InvalidId> {
                let is_valid = (1..=LONGEST_ID).contains(&text.len())
                    && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
                is_valid.then(|| Self(text.into())).ok_or(InvalidId)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl ToSql for $name {
            fn to_sql(&self, assign: Assign<'_>) -> rusqlite::Result<()> {
                self.0.to_sql(assign)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                value.as_str().map(|text| Self(text.into()))
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                String::deserialize(deserializer)?.parse().map_err(D::Error::custom)
            }
        }
    )+};
}

text_ids!(
    ProjectId,
    AgentId,
    ConversationId,
    MessageId,
    BrowserId,
    SecretId,
    AttachmentId
);

/// Enums kept as readable text.
macro_rules! text_enums {
    ($($(#[$meta:meta])* $name:ident { $($(#[$note:meta])* $variant:ident = $text:literal),+ $(,)? })+) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            $($(#[$note])* #[serde(rename = $text)] $variant,)+
        }

        impl ToSql for $name {
            fn to_sql(&self, assign: Assign<'_>) -> rusqlite::Result<()> {
                let text = match self {
                    $(Self::$variant => $text,)+
                };
                text.to_sql(assign)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(FromSqlError::InvalidType),
                }
            }
        }
    )+};
}

text_enums! {
    Engine { Claude = "claude", Codex = "codex" }
    Shape { Domes = "domes", Pinwheel = "pinwheel", Leaf = "leaf", Ring = "ring" }
    Color { Orange = "orange", Blue = "blue", Green = "green", Violet = "violet" }
    TurnState {
        Queued = "queued",
        Running = "running",
        Done = "done",
        Stopped = "stopped",
        Failed = "failed",
    }
    FailureKind {
        /// The account is not signed in, or its credential was refused.
        SignedOut = "signed_out",
        /// A usage or spending limit was reached.
        QuotaExceeded = "quota_exceeded",
        /// The provider is overloaded or failing.
        Overloaded = "overloaded",
        /// The conversation no longer fits in the model's context.
        ContextFull = "context_full",
        /// The server went down in the middle of the answer.
        ServerStopped = "server_stopped",
        Other = "other",
    }
    /// Told from the content of a file, never from its name.
    AttachmentKind { Image = "image", Text = "text", Other = "other" }
}

/// Orders the turns, and never repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TurnId(pub(crate) i64);

/// What removing an agent leaves to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removal {
    /// Its running turns, which only the engine can stop.
    pub running: Vec<TurnId>,
    /// The conversations where it was waiting in line.
    pub left_line: Vec<ConversationId>,
}

/// A folder the agents work in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub path: String,
}

/// What the person decides about an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub role: String,
    pub instructions: String,
    pub engine: Engine,
    pub model: String,
    /// Where it works. Without one, it works in the project of the conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub shape: Shape,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub id: AgentId,
    pub profile: Profile,
    /// A removed agent takes no more turns, but still signs its old messages.
    pub removed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    pub id: ConversationId,
    pub project_id: ProjectId,
    pub title: String,
    pub agent_ids: Vec<AgentId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationSummary {
    pub conversation: Conversation,
    pub updated_at: i64,
    /// Who wrote the last message, and how it begins.
    pub latest: Option<(Option<AgentId>, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: MessageId,
    /// Absent when the person wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub at: i64,
    pub text: String,
    /// Still being written.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
}

/// Something the person wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMessage {
    pub id: MessageId,
    pub at: i64,
    pub text: String,
}

/// Messages in order, the latest last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub messages: Vec<Message>,
    pub has_older: bool,
}

/// Where an agent is in a conversation: its running turn, or else its latest one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentTurn {
    pub agent_id: AgentId,
    pub state: TurnState,
    pub started_at: Option<i64>,
    pub failure: Option<Failure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    /// What the engine said, for whoever investigates.
    pub message: String,
}

/// Everything needed to run a turn that has just left the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedTurn {
    pub id: TurnId,
    pub conversation_id: ConversationId,
    pub agent: Agent,
    /// The empty message the answer goes into.
    pub answer: Message,
    pub folder: String,
    /// The session of the agent's engine to continue.
    pub session: Option<String>,
    /// What the session does not know yet, oldest first.
    pub news: Vec<Line>,
    /// Every file attached to the conversation, oldest first.
    pub files: Vec<Attached>,
}

/// A file the person gave to a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attachment {
    pub id: AttachmentId,
    /// As the person typed it. It is shown, and never used as a path.
    pub name: String,
    pub bytes: i64,
    pub kind: AttachmentKind,
    /// The extension of the copy kept, chosen from the content.
    #[serde(skip)]
    pub extension: String,
}

/// An attachment as the turn of one agent sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attached {
    pub attachment: Attachment,
    /// Arrived after the agent last answered.
    pub is_new: bool,
}

/// How a file was before a conversation first changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Before {
    /// Relative to the root of the repository.
    pub path: String,
    /// The mode and id of its blob. Absent when the file did not exist.
    pub blob: Option<(u32, String)>,
}

/// What a conversation changed in a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub root: String,
    /// The last agent that changed something.
    pub agent_id: AgentId,
    /// In the order of their paths.
    pub files: Vec<Before>,
}

/// A message as another agent reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The name of the agent that wrote it. Absent when it was the person.
    pub author: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnEnd {
    pub at: i64,
    pub text: String,
    pub result: TurnResult,
    /// The session that now knows everything up to this answer. Without one, the next turn
    /// starts from what was known before.
    pub session: Option<String>,
    pub usage: Usage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnResult {
    Done,
    Stopped,
    Failed(Failure),
}

/// Signed because SQLite has no unsigned numbers.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    pub input: i64,
    pub cached_input: i64,
    pub output: i64,
    pub cost_usd: Option<f64>,
}
