//! The tools by which a bot leaves something for later, and the two it has only when there is
//! something to say by them: that a routine found nothing new, and what the person answered about
//! keeping the routines on.

use std::sync::{Arc, OnceLock};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{AgentId, ConversationId, MessageId, NewWait, PersonId, TurnId, WaitId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ahead,
    conditions::{CONDITIONS, Condition, Of, Onlooker, period, target},
};
use crate::{
    CoreError, Inner, now,
    toolbox::{own_reply, own_use},
};

const COME_BACK: &str = "come_back";
const WAIT: &str = "wait_for";
const NOTHING_NEW: &str = "nothing_new";
const STAY_QUIET: &str = "stay_quiet";
const KEEP: &str = "routines_keep";
const LONGEST_NOTE: usize = 2_000;

/// The ones every turn has. They never change, so that no session starts over because of them.
pub(crate) fn waiting_tools() -> [OfferedTool; 2] {
    let when: Vec<_> = CONDITIONS.iter().map(|one| one.name).collect();
    [
        OfferedTool::new(
            COME_BACK,
            "Wakes you here later, once, with your note. At most 30 days ahead.",
            &[
                ("at", text_property("Local YYYY-MM-DDTHH:MM")),
                ("note", json!({"type": "string"})),
            ],
            &["at", "note"],
        ),
        OfferedTool::new(
            WAIT,
            "Wakes you here when it happens, or at `until` if it has not (30 days at most). \
             Waiting costs nothing: do not check yourself.",
            &[
                ("when", json!({"type": "string", "enum": when})),
                (
                    "of",
                    text_property("Thing id, conversation title, file in your folder or address"),
                ),
                ("until", text_property("Local YYYY-MM-DDTHH:MM")),
                ("then", text_property("What to do then")),
            ],
            &["when", "of", "until", "then"],
        ),
    ]
}

/// Offered only in the turns of a routine that speaks when there is news.
pub(crate) fn nothing_new_tool() -> OfferedTool {
    OfferedTool::new(
        NOTHING_NEW,
        "Call this when there is nothing new worth telling the person: the run then ends \
         without a message. Say nothing else.",
        &[],
        &[],
    )
}

/// Offered only where another bot already answered what the person said.
pub(crate) fn stay_quiet_tool() -> OfferedTool {
    OfferedTool::new(
        STAY_QUIET,
        "Call this when another already answered and you have nothing to add: you then post no \
         message. Never write that you have nothing to add.",
        &[],
        &[],
    )
}

/// Offered only where the person was asked about their routines.
pub(crate) fn keep_tool() -> OfferedTool {
    OfferedTool::new(
        KEEP,
        "Records what the person answered about keeping their routines on.",
        &[("keep", json!({"type": "boolean"}))],
        &["keep"],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) enum WaitRequest {
    #[serde(rename = "come_back")]
    ComeBack { at: String, note: String },
    #[serde(rename = "wait_for")]
    WaitFor {
        when: String,
        of: String,
        until: String,
        then: String,
    },
    #[serde(rename = "nothing_new")]
    NothingNew {},
    #[serde(rename = "stay_quiet")]
    StayQuiet {},
    #[serde(rename = "routines_keep")]
    Keep { keep: bool },
}

impl WaitRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(
            &[COME_BACK, WAIT, NOTHING_NEW, STAY_QUIET, KEEP],
            tool,
            input,
        )
    }
}

/// What a turn that says nothing leaves behind: of a routine, the message that asked goes too.
#[derive(Debug, Clone)]
pub(crate) struct Quiet {
    pub(crate) task: Option<MessageId>,
}

/// Where one turn leaves things from.
#[derive(Debug)]
pub(crate) struct Waiter {
    inner: Arc<Inner>,
    /// Absent in a process started ahead.
    turn: Option<TurnId>,
    agent_id: AgentId,
    conversation_id: ConversationId,
    /// What goes with a turn that had nothing to tell or to add, once it said so.
    quiet: OnceLock<Quiet>,
}

impl Waiter {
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
            quiet: OnceLock::new(),
        }
    }

    /// Has the turn leave nothing behind, whatever it answers.
    pub(crate) fn say_nothing(&self, task: MessageId) {
        let _ = self.quiet.set(Quiet { task: Some(task) });
    }

    pub(crate) fn quiet(&self) -> Option<Quiet> {
        self.quiet.get().cloned()
    }

    pub(crate) async fn run(&self, request: WaitRequest) -> ToolReply {
        own_reply(
            self.done(request).await,
            "an agent could not leave something for later",
            "That could not be set.",
        )
    }

    async fn done(&self, request: WaitRequest) -> Result<String, CoreError> {
        let nobody = CoreError::Invalid("nobody is known to have asked");
        let Some(turn) = self.turn else {
            return Err(nobody);
        };
        let person = self.inner.store.turn_asker(turn).await?;
        match request {
            WaitRequest::NothingNew {} => {
                let task = self.inner.store.go_quiet(turn).await?;
                let _ = self.quiet.set(Quiet { task: Some(task) });
                Ok("End your answer now.".to_owned())
            }
            WaitRequest::StayQuiet {} => {
                self.inner.store.stay_silent(turn).await?;
                let _ = self.quiet.set(Quiet { task: None });
                Ok("End your answer now.".to_owned())
            }
            WaitRequest::ComeBack { at, note } => {
                let person = person.ok_or(nobody)?;
                let (zone, _) = self.inner.zone_of(Some(person.clone())).await?;
                let at = ahead(&zone, &at)?;
                let wait = self.wait(turn, person, note, at)?;
                self.keep(wait).await
            }
            WaitRequest::WaitFor {
                when,
                of,
                until,
                then,
            } => {
                let person = person.ok_or(nobody)?;
                let (zone, _) = self.inner.zone_of(Some(person.clone())).await?;
                let until = ahead(&zone, &until)?;
                let wait = self.wait(turn, person, then, until)?;
                let wait = self.watching(wait, &when, &of).await?;
                self.keep(wait).await
            }
            WaitRequest::Keep { keep } => {
                let asked = self
                    .inner
                    .store
                    .asked_in(self.conversation_id.clone())
                    .await?;
                let person = person.filter(|person| Some(person) == asked.as_ref());
                let person = person.ok_or(CoreError::Invalid("it was asked of another person"))?;
                self.inner.answer_away(person, keep).await?;
                Ok("Noted.".to_owned())
            }
        }
    }

    /// A return at `ends_at`.
    fn wait(
        &self,
        turn: TurnId,
        person_id: PersonId,
        note: String,
        ends_at: i64,
    ) -> Result<NewWait, CoreError> {
        let note = note.trim().to_owned();
        if note.is_empty() || note.chars().count() > LONGEST_NOTE {
            return Err(CoreError::Invalid("say what to do then, in a few lines"));
        }
        Ok(NewWait {
            id: WaitId::random(),
            turn,
            person_id,
            watch: String::new(),
            target: String::new(),
            note,
            seen: None,
            next_at: ends_at,
            ends_at,
            at: now(),
        })
    }

    /// The same, waiting for something until then, with what is there now.
    async fn watching(&self, wait: NewWait, when: &str, of: &str) -> Result<NewWait, CoreError> {
        let inner = &self.inner;
        let condition = Condition::named(when)?;
        let conversation = self.conversation_id.clone();
        let project = inner.store.conversation(conversation.clone()).await?;
        let project = project.project_id;
        let target = target(inner, condition, of, &wait.person_id, &project).await?;
        if condition.of == Of::Conversation && target == conversation.as_str() {
            return Err(CoreError::Invalid(
                "this conversation ends only after you answer",
            ));
        }
        let folder = inner.store.work_folder(conversation, self.agent_id.clone());
        let onlooker = Onlooker {
            person: wait.person_id.clone(),
            folder: folder.await?,
        };
        let look = inner
            .look_at(condition, &target, &onlooker, None, false)
            .await?;
        if condition.change && look.seen.is_none() {
            return Err(CoreError::Invalid("that address did not answer"));
        }
        let next_at = if look.holds {
            0
        } else {
            period(when).map_or(wait.ends_at, |period| {
                wait.at.saturating_add(period).min(wait.ends_at)
            })
        };
        Ok(NewWait {
            watch: condition.name.to_owned(),
            target,
            seen: look.seen,
            next_at,
            ..wait
        })
    }

    async fn keep(&self, wait: NewWait) -> Result<String, CoreError> {
        self.inner.store.add_wait(wait).await?;
        self.inner.rescheduled.notify_one();
        Ok("Set. You will be woken here: do not wait for it now.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What each tool adds to the turns it is offered in, in characters.
    #[test]
    fn the_tools_stay_small() {
        let tools = waiting_tools()
            .into_iter()
            .chain([nothing_new_tool(), keep_tool()]);
        for tool in tools {
            let told =
                tool.name.len() + tool.description.len() + tool.input_schema.to_string().len();

            assert!(told < 900, "{}: {told}", tool.name);
        }
    }
}
