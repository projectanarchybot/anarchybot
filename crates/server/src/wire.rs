//! What goes through the socket. The other side of it is `web/src/lib/protocol.ts`.

use anarchy_core::{Activity, ActivityState, Event};
use anarchy_store::{
    Agent, AgentId, Color, ConversationId, Engine, FailureKind, Message, MessageId, Profile, Shape,
};
use axum::extract::ws::Utf8Bytes;
use serde::{Deserialize, Serialize};

/// From a tab.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Command {
    /// The first of every connection, and the only one without a request number.
    Start {
        /// The run of the server the numbers in `open` belong to.
        run: Option<String>,
        open: Vec<Shown>,
    },
    Open {
        conversation_id: ConversationId,
    },
    Older {
        conversation_id: ConversationId,
        before: MessageId,
    },
    Create {
        conversation_id: ConversationId,
        agent_ids: Vec<AgentId>,
        message: Written,
    },
    Send {
        conversation_id: ConversationId,
        message: Written,
    },
    Stop {
        conversation_id: ConversationId,
        agent_id: AgentId,
    },
    Resume {
        conversation_id: ConversationId,
        agent_id: AgentId,
    },
    CreateAgent {
        profile: Profile,
    },
    UpdateAgent {
        agent_id: AgentId,
        profile: Profile,
    },
    RemoveAgent {
        agent_id: AgentId,
    },
}

#[derive(Debug, Deserialize)]
pub(crate) struct Request {
    pub(crate) request: u64,
    #[serde(flatten)]
    pub(crate) command: Command,
}

/// A conversation a tab already shows.
#[derive(Debug, Deserialize)]
pub(crate) struct Shown {
    pub(crate) id: ConversationId,
    /// The last change of it the tab saw.
    pub(crate) seq: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Written {
    pub(crate) id: MessageId,
    pub(crate) text: String,
}

/// To a tab, outside the numbered changes of the conversations.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum Notice<'a> {
    Welcome {
        run: &'a str,
    },
    Reply {
        request: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        older: Option<Older>,
    },
    Workspace {
        workspace: Workspace<'a>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Older {
    pub(crate) messages: Vec<Message>,
    pub(crate) has_older: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Workspace<'a> {
    pub(crate) project: Project<'a>,
    pub(crate) agents: Vec<Member<'a>>,
    pub(crate) conversations: Vec<Summary>,
    pub(crate) live: Vec<Live>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Project<'a> {
    pub(crate) name: &'a str,
    pub(crate) path: &'a str,
}

/// An agent, as the screen needs it.
#[derive(Debug, Serialize)]
pub(crate) struct Member<'a> {
    id: &'a AgentId,
    name: &'a str,
    role: &'a str,
    engine: Engine,
    shape: Shape,
    color: Color,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    removed: bool,
}

impl<'a> From<&'a Agent> for Member<'a> {
    fn from(agent: &'a Agent) -> Self {
        let profile = &agent.profile;
        Self {
            id: &agent.id,
            name: &profile.name,
            role: &profile.role,
            engine: profile.engine,
            shape: profile.shape,
            color: profile.color,
            removed: agent.removed,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Summary {
    pub(crate) id: ConversationId,
    pub(crate) title: String,
    pub(crate) agent_ids: Vec<AgentId>,
    pub(crate) latest: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Live {
    pub(crate) conversation_id: ConversationId,
    pub(crate) activity: Doing,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Conversation {
    pub(crate) id: ConversationId,
    pub(crate) title: String,
    pub(crate) agent_ids: Vec<AgentId>,
    pub(crate) messages: Vec<Message>,
    pub(crate) has_older: bool,
    pub(crate) activities: Vec<Doing>,
}

/// What an agent is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Doing {
    agent_id: AgentId,
    #[serde(flatten)]
    state: State,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum State {
    Working {
        since: i64,
    },
    Queued {
        position: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        after_agent_id: Option<AgentId>,
    },
    Done {
        took_ms: i64,
    },
    Stopped,
    Failed {
        kind: &'static str,
        message: String,
    },
}

impl Doing {
    pub(crate) fn is_working(&self) -> bool {
        matches!(self.state, State::Working { .. })
    }
}

impl From<Activity> for Doing {
    fn from(Activity { agent_id, state }: Activity) -> Self {
        let state = match state {
            ActivityState::Working { since } => State::Working { since },
            ActivityState::Queued { position, after } => State::Queued {
                position,
                after_agent_id: after,
            },
            ActivityState::Done { took_ms } => State::Done { took_ms },
            ActivityState::Stopped => State::Stopped,
            ActivityState::Failed(failure) => State::Failed {
                kind: match failure.kind {
                    FailureKind::SignedOut => "signedOut",
                    FailureKind::QuotaExceeded => "quotaExceeded",
                    FailureKind::Overloaded => "overloaded",
                    FailureKind::ContextFull => "contextFull",
                    FailureKind::ServerStopped => "serverStopped",
                    FailureKind::Other => "other",
                },
                message: failure.message,
            },
        };
        Self { agent_id, state }
    }
}

/// Something that happened in a conversation.
#[derive(Debug, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Change {
    Conversation {
        conversation: Conversation,
    },
    Team {
        conversation_id: ConversationId,
        agent_ids: Vec<AgentId>,
    },
    Message {
        conversation_id: ConversationId,
        message: Message,
    },
    Text {
        conversation_id: ConversationId,
        message_id: MessageId,
        text: String,
    },
    Closed {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    Activities {
        conversation_id: ConversationId,
        activities: Vec<Doing>,
    },
}

impl Change {
    /// The change an event makes to one conversation, and to which.
    pub(crate) fn of(event: Event) -> Option<(ConversationId, Self)> {
        let change = match event {
            Event::Workspace => return None,
            Event::Team {
                conversation_id,
                agent_ids,
            } => (
                conversation_id.clone(),
                Self::Team {
                    conversation_id,
                    agent_ids,
                },
            ),
            Event::Message {
                conversation_id,
                message,
            } => (
                conversation_id.clone(),
                Self::Message {
                    conversation_id,
                    message,
                },
            ),
            Event::Text {
                conversation_id,
                message_id,
                text,
            } => (
                conversation_id.clone(),
                Self::Text {
                    conversation_id,
                    message_id,
                    text,
                },
            ),
            Event::Closed {
                conversation_id,
                message_id,
            } => (
                conversation_id.clone(),
                Self::Closed {
                    conversation_id,
                    message_id,
                },
            ),
            Event::Activities {
                conversation_id,
                activities,
            } => (
                conversation_id.clone(),
                Self::Activities {
                    conversation_id,
                    activities: activities.into_iter().map(Doing::from).collect(),
                },
            ),
        };
        Some(change)
    }
}

/// A change with its place in the order of everything that happened.
#[derive(Debug, Serialize)]
pub(crate) struct Stamped<'a> {
    pub(crate) seq: u64,
    #[serde(flatten)]
    pub(crate) change: &'a Change,
}

/// Written once, whoever and however many receive it.
pub(crate) fn frame(value: &impl Serialize) -> Utf8Bytes {
    // Only maps with keys that are not text fail, and there are none here.
    serde_json::to_string(value)
        .inspect_err(|error| tracing::error!(%error, "could not write a frame"))
        .unwrap_or_default()
        .into()
}
