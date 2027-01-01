//! The tools a bot votes and keeps the notes of a subject with. Both act only on the
//! conversation of the turn, and are looked for when they are needed.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply};
use anarchy_store::{ConversationId, TurnId, VoteId, VoteRules, VoteTally};
use serde::Deserialize;
use serde_json::json;

use crate::{
    CoreError, Event, Inner, log, now,
    toolbox::own_reply,
    votes::{accepted, in_hours},
};

pub(crate) const VOTE: &str = "group_vote";
pub(crate) const NOTES: &str = "subject_notes";

/// How long a vote lasts when the bot does not say.
const HOURS: i64 = 24;

#[derive(Debug, Deserialize)]
pub(crate) enum InConversationRequest {
    #[serde(rename = "group_vote")]
    Vote(AskedVote),
    #[serde(rename = "subject_notes")]
    Notes(AskedNotes),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AskedVote {
    question: Option<String>,
    #[serde(default)]
    options: Vec<String>,
    #[serde(default)]
    several: bool,
    #[serde(default)]
    secret: bool,
    hours: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AskedNotes {
    #[serde(default)]
    add: Vec<String>,
}

pub(crate) fn vote_tool() -> OfferedTool {
    OfferedTool::new(
        VOTE,
        "Opens a vote for the people of this group under your answer: `question` and `options`, \
         `several` to let each tick more than one, `secret` to name nobody, `hours` it lasts (a \
         day if left out). With no arguments, tells how the latest votes stand.",
        &[
            ("question", json!({"type": "string"})),
            (
                "options",
                json!({"type": "array", "items": {"type": "string"}}),
            ),
            ("several", json!({"type": "boolean"})),
            ("secret", json!({"type": "boolean"})),
            ("hours", json!({"type": "integer"})),
        ],
        &[],
    )
    .rare()
}

pub(crate) fn notes_tool() -> OfferedTool {
    OfferedTool::new(
        NOTES,
        "The notes of the subject of this conversation, which the person and its bots keep: \
         dates, limits and facts that matter for it. Read them before answering about the \
         subject; `add` puts short lines below what is there.",
        &[("add", json!({"type": "array", "items": {"type": "string"}}))],
        &[],
    )
    .rare()
}

/// What a turn does in its own conversation.
#[derive(Debug)]
pub(crate) struct InConversation {
    pub(crate) inner: Arc<Inner>,
    /// Absent in a process started ahead.
    pub(crate) turn: Option<TurnId>,
    pub(crate) conversation_id: ConversationId,
    /// A bot that only reads adds nothing to the notes.
    pub(crate) writes: bool,
}

/// A vote as it is told to a bot.
fn told(tally: &VoteTally) -> String {
    let choices = tally.choices.iter().map(|choice| {
        let names = match choice.names.is_empty() {
            true => String::new(),
            false => format!(" ({})", choice.names.join(", ")),
        };
        format!("- {}: {}{names}", choice.text, choice.votes)
    });
    let state = if tally.closed { "ended" } else { "open" };
    let secret = if tally.secret { ", secret" } else { "" };
    format!(
        "{} [{state}{secret}]\n{}",
        tally.question,
        choices.collect::<Vec<_>>().join("\n")
    )
}

impl InConversation {
    pub(crate) async fn run(&self, request: InConversationRequest) -> ToolReply {
        match request {
            InConversationRequest::Vote(asked) => self.vote(asked).await,
            InConversationRequest::Notes(asked) => self.notes(asked).await,
        }
    }

    async fn vote(&self, asked: AskedVote) -> ToolReply {
        let Some(question) = asked.question else {
            let latest = self
                .inner
                .store
                .latest_votes(self.conversation_id.clone(), now())
                .await;
            let done = latest.map(|votes| match votes.is_empty() {
                true => "There is no vote here.".to_owned(),
                false => votes.iter().map(told).collect::<Vec<_>>().join("\n\n"),
            });
            let done = done.map_err(Into::into);
            return own_reply(done, "could not read the votes", "They could not be read.");
        };
        let at = now();
        let rules = VoteRules {
            question,
            options: asked.options,
            several: asked.several,
            secret: asked.secret,
            ends_at: in_hours(asked.hours.unwrap_or(HOURS).max(1), at),
        };
        let rules = match accepted(rules, at) {
            Ok(rules) => rules,
            Err(why) => return ToolReply::failed(format!("Nothing is shown: {why}.")),
        };
        let Some(turn) = self.turn else {
            return ToolReply::failed("Nothing is shown here.");
        };
        match self
            .inner
            .store
            .put_vote(turn, VoteId::random(), rules)
            .await
        {
            Ok(Some((conversation_id, message_id, card))) => {
                self.inner.tell(Event::Carded {
                    conversation_id,
                    message_id,
                    card: Box::new(card),
                });
                ToolReply::done("The vote is under your answer. End it without repeating it.")
            }
            Ok(None) => ToolReply::failed("Nothing is shown here."),
            Err(error) => {
                log("could not open a vote", &error);
                ToolReply::failed("It could not be opened.")
            }
        }
    }

    async fn notes(&self, asked: AskedNotes) -> ToolReply {
        if !asked.add.is_empty() && !self.writes {
            return ToolReply::failed("You only read: nothing was added.");
        }
        let store = &self.inner.store;
        let done = async {
            if !asked.add.is_empty() {
                store
                    .add_subject_notes(self.conversation_id.clone(), asked.add)
                    .await?;
                self.inner.tell(Event::Noted {
                    conversation_id: self.conversation_id.clone(),
                });
            }
            let notes = store.subject_notes(self.conversation_id.clone()).await?;
            Ok::<_, CoreError>(match notes.is_empty() {
                true => "Nothing is noted yet.".to_owned(),
                false => notes,
            })
        };
        let failed = "The notes could not be read.";
        own_reply(done.await, "could not use the notes of a subject", failed)
    }
}
