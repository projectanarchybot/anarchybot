//! The tools a bot has only inside a meeting: to note what was agreed, to ask to speak and to
//! put numbers on the screen. Nothing of this is read out of what it says.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{Body, ConversationId, NewPoint, PointKind, TurnId};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    CoreError, Inner,
    toolbox::{own_reply, own_use},
};

pub(crate) const NOTE: &str = "meeting_note";
pub(crate) const RAISE: &str = "meeting_raise";
pub(crate) const SHOW: &str = "meeting_show";

pub(crate) fn meeting_tools() -> Vec<OfferedTool> {
    vec![
        OfferedTool::new(
            NOTE,
            "Keeps what the meeting agreed: decided, a task, or open for what only the person \
             can settle. One short sentence each.",
            &[
                (
                    "kind",
                    json!({"type": "string", "enum": ["decided", "task", "open"]}),
                ),
                ("text", json!({"type": "string"})),
                (
                    "whose",
                    text_property("the name of the bot, or of the person invited, that does it"),
                ),
                ("due", text_property("YYYY-MM-DD")),
                (
                    "options",
                    json!({"type": "array", "items": {"type": "string"}, "maxItems": 3}),
                ),
            ],
            &["kind", "text"],
        ),
        OfferedTool::new(
            RAISE,
            "Asks to speak of a topic of the agenda, by its number, or of the current one.",
            &[("topic", json!({"type": "integer"}))],
            &[],
        ),
        OfferedTool::new(
            SHOW,
            "Puts 1 to 3 blocks on the screen of the meeting, by \"kind\": \
             table{title?,columns,rows} chart{title,unit?,points:[[label,number]]} \
             numbers{items:[{label,value,note?,tone?:good|attention}]}",
            &[(
                "blocks",
                json!({"type": "array", "items": {"type": "object"}}),
            )],
            &["blocks"],
        ),
    ]
}

/// One use of these tools.
#[derive(Debug, Deserialize)]
pub(crate) enum MeetingRequest {
    #[serde(rename = "meeting_note")]
    Note {
        kind: PointKind,
        text: String,
        whose: Option<String>,
        due: Option<String>,
        #[serde(default)]
        options: Vec<String>,
    },
    #[serde(rename = "meeting_raise")]
    Raise { topic: Option<u32> },
    #[serde(rename = "meeting_show")]
    Show { blocks: Vec<Body> },
}

impl MeetingRequest {
    /// `None` for a tool that is not of a meeting.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[NOTE, RAISE, SHOW], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        match self {
            Self::Note { text, .. } => text.clone(),
            Self::Raise { .. } | Self::Show { .. } => String::new(),
        }
    }
}

/// The meeting one turn of a bot speaks in.
#[derive(Debug)]
pub(crate) struct Minutes {
    inner: Arc<Inner>,
    turn: TurnId,
    conversation_id: ConversationId,
}

impl Minutes {
    pub(crate) fn new(inner: Arc<Inner>, turn: TurnId, conversation_id: ConversationId) -> Self {
        Self {
            inner,
            turn,
            conversation_id,
        }
    }

    pub(crate) async fn run(&self, request: MeetingRequest) -> ToolReply {
        let done = self.done(request).await;
        if done.is_ok() {
            self.inner.tell_meetings(&self.conversation_id).await;
        }
        own_reply(
            done,
            "could not keep what an agent did in a meeting",
            "The meeting could not be reached.",
        )
    }

    async fn done(&self, request: MeetingRequest) -> Result<String, CoreError> {
        let store = &self.inner.store;
        match request {
            MeetingRequest::Note {
                kind,
                text,
                whose,
                due,
                options,
            } => {
                let point = NewPoint {
                    kind,
                    text,
                    whose,
                    due,
                    options,
                };
                store.note_point(self.turn, point).await?;
                Ok("Noted.".to_owned())
            }
            MeetingRequest::Raise { topic } => {
                store.raise_hand(self.turn, topic).await?;
                Ok("You will be given the floor.".to_owned())
            }
            MeetingRequest::Show { blocks } => {
                store.show_in_meeting(self.turn, blocks).await?;
                Ok("It is on the screen.".to_owned())
            }
        }
    }
}
