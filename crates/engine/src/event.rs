use std::hash::{DefaultHasher, Hash, Hasher};

use crate::{LineChanges, ToolCall};

/// Something that happened during a turn, in the order the engine reported it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum EngineEvent {
    /// A piece of the visible answer.
    Text(String),
    /// What comes next is another message, with nothing between the two.
    Parted,
    /// A piece of the model's reasoning.
    Thinking(String),
    /// A tool is being used.
    StepStarted(ToolCall),
    /// The use of the tool with this id is over.
    StepEnded {
        id: String,
        ok: bool,
        changes: Option<LineChanges>,
        /// A mark of what came back, the same for the same outcome. Absent when the engine
        /// does not tell what did.
        result: Option<u64>,
        /// The words that came back, when the engine tells them: what an answer read.
        text: Option<String>,
    },
    /// A tool changed something with no request for it.
    Unasked(ToolCall),
    /// The engine waits to be told whether the tool may be used.
    Permission {
        /// What [`Conversation::answer`](crate::Conversation::answer) takes.
        request: String,
        call: ToolCall,
    },
    /// The engine wants a tool we offered it to be used, and waits for what it answers.
    ToolRequest {
        /// What [`Conversation::reply`](crate::Conversation::reply) takes.
        request: String,
        /// Its name is the one it was offered by.
        call: ToolCall,
    },
    /// The engine is summarizing the conversation to make room, which takes a while of its own.
    Summarizing,
    /// The provider's current usage limits.
    Quota(Vec<QuotaWindow>),
    /// The engine hit a temporary failure and is trying again by itself.
    Retrying { message: String },
    /// Something said with [`Conversation::steer`](crate::Conversation::steer) was taken into
    /// the turn.
    Steered { id: String },
    /// The turn is over. Always the last event of a turn.
    Done(TurnOutcome),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnOutcome {
    pub status: TurnStatus,
    pub usage: TokenUsage,
    /// Cost of this turn alone, when the engine reports one.
    pub cost_usd: Option<f64>,
    /// How big the conversation was at its last answer, in tokens. Zero when not known.
    pub context: u64,
    /// How many of them the tool reads at once before it summarizes. Zero when not known.
    pub window: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnStatus {
    Completed,
    Interrupted,
    Failed(TurnFailure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnFailure {
    pub kind: FailureKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FailureKind {
    /// The account is not signed in, or its credential was refused.
    SignedOut,
    /// A usage or spending limit was reached.
    QuotaExceeded,
    /// The provider is overloaded or failing.
    Overloaded,
    /// The conversation no longer fits in the model's context.
    ContextFull,
    /// The session to continue no longer exists.
    SessionLost,
    Other,
}

/// Tokens used by one turn. The two engines count differently; this is the common form.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TokenUsage {
    /// Input tokens that did not come from the cache.
    pub input: u64,
    /// Input tokens read from the cache.
    pub cached_input: u64,
    pub output: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaWindow {
    /// What it limits, when it is not all of the account: a model, or a bucket of its own.
    pub name: Option<String>,
    /// Length of the window, when known.
    pub minutes: Option<u64>,
    /// How much of it was used, from 0 to 100, when told.
    pub used_percent: Option<f64>,
    /// Unix time, in seconds, when the window resets.
    pub resets_at: Option<u64>,
}

impl QuotaWindow {
    /// Whether two tellings are of the same window.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        self.minutes == other.minutes && self.name == other.name
    }
}

/// What a tool says of the usage limits of the account it is signed in with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AccountLimits {
    /// The name the provider gives to what the person pays for.
    pub plan: Option<String>,
    pub windows: Vec<QuotaWindow>,
}

/// The mark of what came back from a use of a tool, which tells it apart without keeping it.
pub(crate) fn fingerprint(result: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    result.hash(&mut hasher);
    hasher.finish()
}
