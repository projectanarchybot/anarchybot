//! A short note for someone of the house, which a bot leaves after a yes in the conversation the
//! other person has with it. Nothing of theirs is read, and only the note goes to them.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    AgentId, ConversationId, FamilyNote, Message, MessageId, PersonId, StoreError, TurnId,
};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    CoreError, Event, Inner,
    mail::tools::agreed_to,
    notices::{Happened, note_words},
    now,
    toolbox::{asker_of, own_use, synced_reply},
};

const NOTE: &str = "note_to_person";
/// Characters of a note.
const LONGEST: usize = 1000;

/// Offered when there is someone to write to.
pub(crate) fn note_tool(targets: &[(PersonId, String)]) -> OfferedTool {
    let names: Vec<_> = targets.iter().map(|(_, name)| name.as_str()).collect();
    OfferedTool::new(
        NOTE,
        &format!(
            "Leaves a short note for someone of the house, when the person asks. The person is \
             always asked first. Who can be written to: {}.",
            names.join(", ")
        ),
        &[
            ("to", text_property("Their name")),
            ("text", text_property("The note")),
        ],
        &["to", "text"],
    )
}

/// One use of this tool.
#[derive(Debug, Deserialize)]
pub(crate) enum NoteRequest {
    #[serde(rename = "note_to_person")]
    Leave { to: String, text: String },
}

impl NoteRequest {
    /// `None` for any other tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[NOTE], tool, input)
    }

    /// Whom it is for, never what it says.
    pub(crate) fn about(&self) -> String {
        let Self::Leave { to, .. } = self;
        to.clone()
    }
}

struct Planned {
    sender: PersonId,
    person: PersonId,
    text: String,
    /// What the one asking reads before saying yes.
    shown: String,
}

/// Where one turn of an agent leaves notes from.
#[derive(Debug)]
pub(crate) struct Messenger {
    inner: Arc<Inner>,
    /// Absent in a process started ahead, which uses nothing before its turn.
    turn: Option<TurnId>,
    agent_id: AgentId,
    conversation_id: ConversationId,
}

impl Messenger {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        agent_id: AgentId,
        conversation_id: ConversationId,
    ) -> Self {
        Self {
            inner,
            turn,
            agent_id,
            conversation_id,
        }
    }

    async fn planned(&self, request: &NoteRequest) -> Result<Planned, CoreError> {
        let NoteRequest::Leave { to, text } = request;
        let sender = asker_of(&self.inner, self.turn, "nobody in particular asks for it").await?;
        let text = text.trim();
        if text.is_empty() || text.chars().count() > LONGEST {
            return Err(CoreError::Invalid(
                "write a note of up to a thousand characters",
            ));
        }
        let store = &self.inner.store;
        let targets = store.note_targets(sender.clone(), self.agent_id.clone());
        let wanted = to.trim().to_lowercase();
        let (person, name) = targets
            .await?
            .into_iter()
            .find(|(_, name)| name.to_lowercase() == wanted)
            .ok_or(StoreError::NotFound("person"))?;
        let words = note_words(self.inner.language_of(sender.clone()).await?);
        Ok(Planned {
            shown: format!("{} {name}:\n{text}", words.to),
            sender,
            person,
            text: text.to_owned(),
        })
    }

    /// What a use would leave, when it can be done at all.
    pub(crate) async fn would_leave(&self, request: &NoteRequest) -> Option<String> {
        Some(self.planned(request).await.ok()?.shown)
    }

    /// `agreed` is what the person was shown and said yes to, without which nothing goes.
    pub(crate) async fn run(&self, request: NoteRequest, agreed: Option<&str>) -> ToolReply {
        synced_reply(
            self.done(&request, agreed).await,
            [
                "There is nobody of that name to leave a note for.",
                "It changed meanwhile. Try again.",
            ],
            "an agent could not leave a note",
            "The note was not left.",
        )
    }

    async fn done(&self, request: &NoteRequest, agreed: Option<&str>) -> Result<String, CoreError> {
        let planned = self.planned(request).await?;
        agreed_to(agreed, &planned.shown)?;
        let inner = &self.inner;
        let names = inner.store.person_names().await?;
        let from = names
            .into_iter()
            .find(|one| one.id == planned.sender)
            .map(|one| one.name)
            .filter(|name| !name.is_empty());
        let words = note_words(inner.language_of(planned.person.clone()).await?);
        let title = from.map_or_else(
            || words.someone.to_owned(),
            |from| format!("{} {from}", words.from),
        );
        let text = format!("{title}: {}", planned.text);
        let message_id = MessageId::random();
        let at = now();
        let note = FamilyNote {
            person: planned.person,
            agent_id: self.agent_id.clone(),
            beside: self.conversation_id.clone(),
            message_id: message_id.clone(),
            title,
            text: text.clone(),
            at,
        };
        let (conversation_id, new) = inner.store.leave_note(note).await?;
        let agent_id = self.agent_id.clone();
        inner.tell(Event::Message {
            conversation_id: conversation_id.clone(),
            message: Box::new(Message::plain(message_id, Some(agent_id), at, text.clone())),
        });
        if new {
            inner.tell(Event::Workspace);
        }
        // Told as an answer that came, to the one it is for alone.
        inner.notices.happened(Happened::Ended {
            conversation_id,
            agent_id: self.agent_id.clone(),
            failed: false,
            routine: false,
            text,
            made: Vec::new(),
        });
        Ok("It was left for them.".to_owned())
    }
}
