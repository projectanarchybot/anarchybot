//! The tool a bot puts a card under its answer with: an idea that waits for a go-ahead, next steps
//! the person ticks, or a text ready to be sent. Nothing is ever guessed from what it writes.

use anarchy_engine::{OfferedTool, ToolReply};
use anarchy_store::{Card, ConversationId, MessageId, ReadyText, StoreError};
use serde::Deserialize;
use serde_json::json;

use crate::{Event, Inner, log, toolbox::OneTurn};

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
}

pub(crate) fn card_tool() -> OfferedTool {
    OfferedTool::new(
        CARD,
        "Puts buttons under your answer, only when you end it waiting for the person: `proposal` \
         for one idea that needs their go-ahead, `steps` for next steps they tick, or `title` and \
         `text` for a message ready to send, which you then leave out of the answer.",
        &[
            ("proposal", json!({"type": "boolean"})),
            (
                "steps",
                json!({"type": "array", "items": {"type": "string"}, "maxItems": MOST_STEPS}),
            ),
            ("title", json!({"type": "string"})),
            ("text", json!({"type": "string"})),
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
        if !self.proposal && self.steps.is_empty() && ready.is_none() {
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

impl OneTurn {
    pub(crate) async fn show_card(&self, request: CardRequest) -> ToolReply {
        let CardRequest::Card(asked) = request;
        let card = match asked.card() {
            Ok(card) => card,
            Err(why) => return ToolReply::failed(format!("Nothing is shown: {why}.")),
        };
        let Some(turn) = self.turn else {
            return ToolReply::failed("Nothing is shown here.");
        };
        let put = self.inner.store.put_message_card(turn, &card).await;
        self.inner.carded(
            put,
            "Shown under your answer. End it and wait, without repeating it.",
        )
    }
}

impl Inner {
    /// Tells the screens of a card put under an answer, and the bot what came of it.
    pub(crate) fn carded(
        &self,
        put: Result<Option<(ConversationId, MessageId, Card)>, StoreError>,
        done: &str,
    ) -> ToolReply {
        match put {
            Ok(Some((conversation_id, message_id, card))) => {
                self.tell(Event::Carded {
                    conversation_id,
                    message_id,
                    card: Box::new(card),
                });
                ToolReply::done(done)
            }
            Ok(None) => ToolReply::failed("Nothing is shown here."),
            Err(error) => {
                log("could not put a card under an answer", &error);
                ToolReply::failed("It could not be shown.")
            }
        }
    }
}
