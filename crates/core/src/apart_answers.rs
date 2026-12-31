//! An answer only for who asked, inside a group: the one tool for it, and what that person does
//! with it afterwards. It is never a message until they show it.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{ApartOf, Message, MessageId, PersonId, TurnId};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    Core, CoreError, Event, Inner, LONGEST_MESSAGE,
    notices::Happened,
    now,
    toolbox::{own_reply, own_use},
};

pub(crate) const TELL_ONLY: &str = "tell_only";
/// What any tool gets once something was told apart.
pub(crate) const SAY_NO_MORE: &str = "You told this only to who asked. Do and write nothing more in this answer, \
    and never repeat it in this group.";

pub(crate) fn tell_only_tool() -> OfferedTool {
    OfferedTool::new(
        TELL_ONLY,
        "Others read this group. To tell only the person who asked, in a card nobody else sees: \
         what you know only because it is theirs, or what they ask to hear in private. Call it \
         before writing anything, since everyone reads what you write; after it you write and do \
         nothing more.",
        &[("text", text_property("All of what only they are to read."))],
        &["text"],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) struct Told {
    text: String,
}

#[derive(Debug, Deserialize)]
pub(crate) enum ApartRequest {
    #[serde(rename = "tell_only")]
    Tell(Told),
}

impl ApartRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[TELL_ONLY], tool, input)
    }
}

/// What one turn may tell apart, and whether it did.
#[derive(Debug)]
pub(crate) struct Whisper {
    pub(crate) inner: Arc<Inner>,
    /// Absent in a process started ahead.
    pub(crate) turn: Option<TurnId>,
    /// It answers a person in a group, where something may be told apart.
    pub(crate) may: bool,
    pub(crate) told: AtomicBool,
}

impl Whisper {
    pub(crate) fn told(&self) -> bool {
        self.told.load(Ordering::Relaxed)
    }

    /// Taken as told from when it is asked for, so that nothing that comes along with it goes on.
    pub(crate) fn begin(&self) {
        self.told.store(true, Ordering::Relaxed);
    }

    pub(crate) async fn tell(&self, request: ApartRequest) -> ToolReply {
        let kept = self.keep(request).await;
        // What could not be told apart is still to be answered.
        self.told.store(kept.is_ok(), Ordering::Relaxed);
        own_reply(
            kept,
            "an agent could not tell one person",
            "It could not be told.",
        )
    }

    async fn keep(&self, ApartRequest::Tell(told): ApartRequest) -> Result<String, CoreError> {
        let text = told.text.trim().to_owned();
        if text.is_empty() || text.len() > LONGEST_MESSAGE {
            return Err(CoreError::Invalid("write what they are to read"));
        }
        let turn = self.turn.filter(|_| self.may).ok_or(CoreError::Invalid(
            "this is only for answering a person in a group",
        ))?;
        let told = self
            .inner
            .store
            .tell_apart(turn, MessageId::random(), text, now())
            .await?;
        self.inner.notices.happened(Happened::ToldApart {
            conversation_id: told.conversation_id.clone(),
            agent_id: told.agent_id.clone(),
            person: told.person.clone(),
        });
        self.inner.tell_apart(told);
        Ok("Only they see it. Write and do nothing more in this answer, and never repeat it in this \
            group."
            .to_owned())
    }
}

impl Core {
    /// Takes away something that was told only to this person.
    ///
    /// # Errors
    ///
    /// Fails when they have no such one.
    pub async fn drop_apart(&self, person: PersonId, id: MessageId) -> Result<(), CoreError> {
        let left = self.inner.store.drop_apart(person, id).await?;
        self.inner.tell_apart(left);
        Ok(())
    }

    /// Writes into the group something that was told only to this person.
    ///
    /// # Errors
    ///
    /// Fails when they have no such one.
    pub async fn show_apart(&self, person: PersonId, id: MessageId) -> Result<(), CoreError> {
        let at = now();
        let (left, text) = self.inner.store.show_apart(person, id.clone(), at).await?;
        let message = Message::plain(id, Some(left.agent_id.clone()), at, text);
        self.inner.tell(Event::Message {
            conversation_id: left.conversation_id.clone(),
            message: Box::new(message),
        });
        self.inner.tell_apart(left);
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}

impl Inner {
    /// Tells the tabs of one person what they have apart in a conversation.
    fn tell_apart(&self, of: ApartOf) {
        self.tell(Event::Apart {
            person: of.person,
            conversation_id: of.conversation_id,
            answers: of.answers,
        });
    }
}
