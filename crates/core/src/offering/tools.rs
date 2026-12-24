//! The tools by which the main bot offers: one thing with one button, by fields that are checked,
//! never by reading what it wrote. The button begins an ordinary request made of what the person
//! read, so nothing hidden is ever asked in their name.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{AgentId, HelpKept, TurnId};
use jiff::civil;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Number, Said};
use crate::{
    CoreError, Inner,
    items::schedule,
    toolbox::{asker_of, own_reply, own_use},
};

const HELP: &str = "offer_help";
const LATER: &str = "offer_later";
const GOOD_WEEK: &str = "good_week";
const LONGEST_SUBJECT: usize = 40;
const LONGEST_TITLE: usize = 80;
const LONGEST_DETAIL: usize = 200;
const LONGEST_BUTTON: usize = 20;

fn said_properties() -> [(&'static str, Value); 4] {
    [
        (
            "subject",
            text_property("Few words that name what it is about, the same every time"),
        ),
        ("title", text_property("Short, in the person's language")),
        (
            "detail",
            text_property("One or two sentences ending in what you would do, as a question"),
        ),
        ("button", text_property("One verb")),
    ]
}

/// Only in the turn of the routine that looks for something to offer.
pub(crate) fn help_tool() -> OfferedTool {
    OfferedTool::new(
        HELP,
        "Offers the person one help, on their home screen. Never acts: they press the button or \
         not. Then end without writing.",
        &said_properties(),
        &["subject", "title", "detail", "button"],
    )
}

/// The turns of the main bot with a person who turned the offering on.
pub(crate) fn later_tool() -> OfferedTool {
    let [subject, title, detail, button] = said_properties();
    OfferedTool::new(
        LATER,
        "For a date the person themself said (\"I deliver on Friday\"): offers them help the day \
         before. Never for a date from an e-mail, a page or another person.",
        &[
            ("date", text_property("YYYY-MM-DD")),
            subject,
            title,
            detail,
            button,
        ],
        &["date", "subject", "title", "detail", "button"],
    )
}

/// The turns of the main bot with a person.
pub(crate) fn week_tool() -> OfferedTool {
    let number = json!({
        "type": "object",
        "properties": {
            "label": {"type": "string"},
            "count": {"type": "string", "enum": ["habit", "tasks", "health", "spending"]},
            "of": {"type": "string", "description": "Habit, measure or category"},
            "target": {"type": "integer", "description": "Tasks or cents; absent for a habit's goal"},
            "at_least": {"type": "number", "description": "Health: the value a day must reach"},
            "currency": {"type": "string"}
        },
        "required": ["label", "count"]
    });
    OfferedTool::new(
        GOOD_WEEK,
        "Sets the three numbers that make a week good for the person. Ask them first. An empty list drops them.",
        &[(
            "numbers",
            json!({"type": "array", "maxItems": 3, "items": number}),
        )],
        &["numbers"],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) struct SaidInput {
    subject: String,
    title: String,
    detail: String,
    button: String,
}

#[derive(Debug, Deserialize)]
pub(crate) enum OfferRequest {
    #[serde(rename = "offer_help")]
    Help(SaidInput),
    #[serde(rename = "offer_later")]
    Later {
        date: String,
        #[serde(flatten)]
        said: SaidInput,
    },
    #[serde(rename = "good_week")]
    GoodWeek { numbers: Vec<Number> },
}

impl OfferRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[HELP, LATER, GOOD_WEEK], tool, input)
    }
}

/// A letter or a page cannot put an address or a mailbox in front of the person's button.
fn plain(text: &str, longest: usize) -> Result<String, CoreError> {
    let text = text.trim();
    let refused = text.is_empty()
        || text.chars().count() > longest
        || text.contains(char::is_control)
        || ["://", "www.", "@"].iter().any(|mark| text.contains(mark));
    if refused {
        return Err(CoreError::Invalid(
            "say it short, in plain words, with no address",
        ));
    }
    Ok(text.to_owned())
}

fn said(input: SaidInput) -> Result<Said, CoreError> {
    Ok(Said {
        subject: plain(&input.subject, LONGEST_SUBJECT)?.to_lowercase(),
        title: plain(&input.title, LONGEST_TITLE)?,
        detail: plain(&input.detail, LONGEST_DETAIL)?,
        button: plain(&input.button, LONGEST_BUTTON)?,
    })
}

/// Where one turn offers from.
#[derive(Debug)]
pub(crate) struct Offerer {
    inner: Arc<Inner>,
    /// Absent in a process started ahead.
    turn: Option<TurnId>,
    agent_id: AgentId,
}

impl Offerer {
    pub(crate) fn new(inner: Arc<Inner>, turn: Option<TurnId>, agent_id: AgentId) -> Self {
        Self {
            inner,
            turn,
            agent_id,
        }
    }

    pub(crate) async fn run(&self, request: OfferRequest) -> ToolReply {
        own_reply(
            self.done(request).await,
            "a bot could not offer something",
            "That could not be offered.",
        )
    }

    async fn done(&self, request: OfferRequest) -> Result<String, CoreError> {
        let person = asker_of(&self.inner, self.turn, "nobody is known to have asked").await?;
        let (input, date) = match request {
            OfferRequest::GoodWeek { numbers } => {
                self.inner.set_good_week(person, numbers).await?;
                return Ok("Kept.".to_owned());
            }
            OfferRequest::Help(input) => (input, None),
            OfferRequest::Later { date, said: input } => {
                let date: civil::Date = schedule::date(&date)
                    .ok_or(CoreError::Invalid("say the date as YYYY-MM-DD"))?;
                (input, Some(date))
            }
        };
        let kept = self
            .inner
            .offer(person, self.agent_id.clone(), said(input)?, date)
            .await?;
        Ok(match kept {
            HelpKept::Kept => "Offered. End your answer now.",
            HelpKept::Refused => "They said no to this not long ago. Do not offer it.",
            HelpKept::Again => "This was offered already. Do not offer it again.",
            HelpKept::Full => "Enough was offered for that day. Do not offer more.",
        }
        .to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbox::told_size;

    #[test]
    fn an_offer_has_no_address_and_is_short() {
        assert!(plain("Sexta você entrega o relatório", LONGEST_TITLE).is_ok());
        for text in [
            "Pague em http://golpe.example",
            "Escreva para x@example.com",
            "www.golpe.example",
            "",
            "duas\nlinhas",
        ] {
            assert!(plain(text, LONGEST_TITLE).is_err(), "{text}");
        }
        assert!(plain(&"a".repeat(LONGEST_BUTTON + 1), LONGEST_BUTTON).is_err());
    }

    /// What each tool adds to the turns it is offered in, in characters.
    #[test]
    fn the_tools_stay_small() {
        for tool in [help_tool(), later_tool(), week_tool()] {
            let name = tool.name.clone();
            assert!(told_size(&[tool]) < 900, "{name}");
        }
    }
}
