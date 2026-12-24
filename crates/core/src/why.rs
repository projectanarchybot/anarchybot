//! "Why did you do that?": the one tool that reads what was written down when a bot did
//! something, and puts the row of one record under its answer. What has no record, it does not
//! know.

use std::{fmt::Write, sync::Arc};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{Adjusting, Adjustment, AgentId, ApprovalId, Record, TurnId, Under};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    CoreError, Event, Inner, now,
    toolbox::{asker_of, own_reply, own_use},
};

pub(crate) const WHY: &str = "why_did";
const NOBODY: &str = "nobody is known to have asked";
const NOTHING: &str = "There is no record of that. Say you do not know why, and do not guess.";

pub(crate) fn why_tool() -> OfferedTool {
    OfferedTool::new(
        WHY,
        "When the person asks why you did something, or what made you: what was written down of \
         your latest actions and their causes. Answer only from it. With `show`, puts the row of \
         one record under your answer, with what they can do about it.",
        &[("show", text_property("The id of a record, as listed"))],
        &[],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) struct Asked {
    show: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) enum WhyRequest {
    #[serde(rename = "why_did")]
    Why(Asked),
}

impl WhyRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[WHY], tool, input)
    }
}

/// Reads the records for one turn.
#[derive(Debug)]
pub(crate) struct Teller {
    inner: Arc<Inner>,
    /// Absent in a process started ahead.
    turn: Option<TurnId>,
    agent_id: AgentId,
}

impl Teller {
    pub(crate) fn new(inner: Arc<Inner>, turn: Option<TurnId>, agent_id: AgentId) -> Self {
        Self {
            inner,
            turn,
            agent_id,
        }
    }

    pub(crate) async fn run(&self, request: WhyRequest) -> ToolReply {
        let WhyRequest::Why(asked) = request;
        own_reply(
            self.tell(asked.show.as_deref()).await,
            "an agent could not read why it did something",
            "The records could not be read.",
        )
    }

    async fn tell(&self, show: Option<&str>) -> Result<String, CoreError> {
        let person = asker_of(&self.inner, self.turn, NOBODY).await?;
        let records = self
            .inner
            .store
            .records(self.agent_id.clone(), person.clone())
            .await?;
        let Some(wanted) = show else {
            return Ok(listed(&records));
        };
        let record = records
            .iter()
            .find(|record| id_of(record) == wanted.trim())
            .ok_or(CoreError::Invalid("there is no record of that id"))?;
        let turn = self.turn.ok_or(CoreError::Invalid(NOBODY))?;
        let shown = Adjustment {
            // The same shape as the other rows under an answer.
            id: ApprovalId::random().to_string(),
            setting: format!("why:{}", id_of(record)),
            name: Some(record.name.clone()),
            before: None,
            after: Some(record.detail.clone()),
            undone: false,
        };
        let new = Adjusting {
            under: Under::Turn(turn),
            person,
            shown: shown.clone(),
            target: None,
            kept: None,
            browser: None,
            at: now(),
        };
        let (conversation_id, message_id) = self.inner.store.keep_adjustment(new).await?;
        self.inner.tell(Event::Adjusted {
            conversation_id,
            message_id,
            adjustment: shown,
        });
        Ok("It is now under your answer.".to_owned())
    }
}

fn id_of(record: &Record) -> String {
    format!("{}:{}", record.kind, record.id)
}

fn listed(records: &[Record]) -> String {
    if records.is_empty() {
        return NOTHING.to_owned();
    }
    let mut told = String::from("Newest first. Say only what these show:\n");
    for record in records {
        // Writing to a string never fails.
        let _ = writeln!(
            told,
            "- [{}] {} {} on {}{}{}",
            id_of(record),
            record.kind,
            record.name,
            record.day,
            if record.detail.is_empty() { "" } else { ": " },
            record.detail
        );
    }
    told
}
