//! The tool a bot puts a card under its answer with: an idea that waits for a go-ahead, next steps
//! the person ticks, or a text ready to be sent. Nothing is ever guessed from what it writes.

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{Card, ConversationId, MessageId, ReadyText, StoreError};
use serde::Deserialize;
use serde_json::json;
use std::sync::PoisonError;

use crate::{
    Event, Inner,
    delivery_proof::{Claimed, MOST_CHECKS, Shows},
    log,
    prompt::cut_line,
    toolbox::OneTurn,
};

pub(crate) const CARD: &str = "answer_card";

const MOST_STEPS: usize = 5;
const LONGEST_STEP: usize = 120;
const LONGEST_TITLE: usize = 80;
const LONGEST_TEXT: usize = 4_000;

#[derive(Debug, Deserialize)]
pub(crate) enum CardRequest {
    #[serde(rename = "answer_card")]
    Card(Asked),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Asked {
    #[serde(default)]
    proposal: bool,
    #[serde(default)]
    steps: Vec<String>,
    title: Option<String>,
    text: Option<String>,
    /// Lines of what was checked; empty when it could not be.
    checked: Option<Vec<Claimed>>,
    shows: Option<Shows>,
    missing: Option<String>,
}

pub(crate) fn card_tool() -> OfferedTool {
    OfferedTool::new(
        CARD,
        "Puts a card under your answer. When you end it waiting for the person: `proposal` for \
         one idea that needs their go-ahead, `steps` for next steps they tick, or `title` and \
         `text` for a message ready to send, which you then leave out of the answer. When you say \
         something is done: `checked`, each line with `saw`, the exact words you read that show it \
         (empty when you could not check), and `shows`: the file you made, a picture of the page, \
         or the change from before to after.",
        &[
            ("proposal", json!({"type": "boolean"})),
            (
                "steps",
                json!({"type": "array", "items": {"type": "string"}, "maxItems": MOST_STEPS}),
            ),
            ("title", json!({"type": "string"})),
            ("text", json!({"type": "string"})),
            (
                "checked",
                json!({"type": "array", "maxItems": MOST_CHECKS, "items": {"type": "object",
                    "properties": {"line": {"type": "string"}, "saw": {"type": "string"}}}}),
            ),
            (
                "shows",
                json!({"type": "string", "enum": ["file", "picture", "change"]}),
            ),
            (
                "missing",
                text_property("The one thing only the person can say, as a short question"),
            ),
        ],
        &[],
    )
}

impl Asked {
    /// What to show, or why nothing can be.
    fn card(self) -> Result<Card, &'static str> {
        let fits =
            |text: &str, longest: usize| !text.trim().is_empty() && text.chars().count() <= longest;
        if self.steps.len() > MOST_STEPS || !self.steps.iter().all(|step| fits(step, LONGEST_STEP))
        {
            return Err("give up to five steps, each in a few words");
        }
        let ready = match (self.title, self.text) {
            (Some(title), Some(text))
                if fits(&title, LONGEST_TITLE) && fits(&text, LONGEST_TEXT) =>
            {
                Some(ReadyText { title, text })
            }
            (None, None) => None,
            _ => return Err("a ready text needs a short title and a text"),
        };
        if !self.proposal
            && self.steps.is_empty()
            && ready.is_none()
            && self.checked.is_none()
            && self.missing.is_none()
        {
            return Err("there is nothing to show");
        }
        Ok(Card {
            proposal: self.proposal,
            steps: self.steps,
            ready,
            ..Card::default()
        })
    }
}

impl Inner {
    /// Tells every tab of the card under an answer, as it stands after a change. `failed` says
    /// what could not be done, for the log.
    pub(crate) fn tell_card(&self, put: Result<PutCard, StoreError>, failed: &str) {
        match put {
            Ok(Some((conversation_id, message_id, card))) => self.tell(Event::Carded {
                conversation_id,
                message_id,
                card: Box::new(card),
            }),
            Ok(None) => {}
            Err(error) => log(failed, &error),
        }
    }
}

/// Where a card was put and how it stands, when there was where.
type PutCard = Option<(ConversationId, MessageId, Card)>;

impl OneTurn {
    pub(crate) async fn show_card(&self, request: CardRequest) -> ToolReply {
        let CardRequest::Card(asked) = request;
        let proof = asked.checked.clone().map(|checked| (checked, asked.shows));
        let missing = asked.missing.clone();
        let card = match asked.card() {
            Ok(card) => card,
            Err(why) => return ToolReply::failed(format!("Nothing is shown: {why}.")),
        };
        let Some(turn) = self.turn else {
            return ToolReply::failed("Nothing is shown here.");
        };
        if let Some(proof) = proof {
            *self.claimed.lock().unwrap_or_else(PoisonError::into_inner) = Some(proof);
        }
        if let Some(missing) = missing.filter(|missing| !missing.trim().is_empty()) {
            let missing = cut_line(&missing, LONGEST_STEP);
            if let Err(error) = self.inner.store.row_asks(turn, missing).await {
                log("could not keep what a row is missing", &error);
            }
        }
        // The lines of a proof are shown once the answer ends, and it does not wait for anyone.
        if card == Card::default() {
            return ToolReply::done("Kept, and shown under your answer. Finish it.");
        }
        match self.inner.store.put_message_card(turn, &card).await {
            Ok(None) => ToolReply::failed("Nothing is shown here."),
            Err(error) => {
                log("could not put a card under an answer", &error);
                ToolReply::failed("It could not be shown.")
            }
            put => {
                self.inner
                    .tell_card(put, "could not put a card under an answer");
                ToolReply::done("Shown under your answer. End it and wait, without repeating it.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbox::told_size;

    /// What it adds to each turn that offers it, in characters.
    #[test]
    fn the_tool_stays_small() {
        let size = told_size(&[card_tool()]);

        assert!(size < 1_200, "{size}");
    }
}
