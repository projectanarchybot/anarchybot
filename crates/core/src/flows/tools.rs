//! The tools of a step of a flow: to say which way to take, to send back what is wrong and to
//! pass over an item of a list. Each is offered only in the turn of a step it is for, and takes
//! fields: nothing is ever read out of what the bot writes.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply};
use anarchy_store::{TurnId, Way};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    CoreError, Inner,
    toolbox::{own_reply, own_use},
};

const CHOOSE: &str = "flow_choose";
const SEND_BACK: &str = "flow_send_back";
const SKIP: &str = "flow_skip";
/// How much of what is wrong, or of why an item is passed over, is kept.
const LONGEST_SAID: usize = 2_000;

/// The tools of a step with these ways to choose from, that may send back, of an item of a list.
pub(crate) fn step_tools(ways: &[Way], back: bool, each: bool) -> Vec<OfferedTool> {
    let ifs: Vec<_> = ways.iter().filter_map(|way| way.when.as_deref()).collect();
    let choose = (!ifs.is_empty()).then(|| {
        OfferedTool::new(
            CHOOSE,
            "Says which way the flow goes after your step.",
            &[("way", json!({"type": "string", "enum": ifs}))],
            &["way"],
        )
    });
    let send_back = back.then(|| {
        OfferedTool::new(
            SEND_BACK,
            "Sends what you received back to be done again, with what is wrong with it.",
            &[("wrong", json!({"type": "string"}))],
            &["wrong"],
        )
    });
    let skip = each.then(|| {
        OfferedTool::new(
            SKIP,
            "Passes over this item of the list, with a few words of why.",
            &[("why", json!({"type": "string"}))],
            &["why"],
        )
    });
    [choose, send_back, skip].into_iter().flatten().collect()
}

#[derive(Debug, Deserialize)]
pub(crate) struct Choosing {
    way: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Sending {
    wrong: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Skipping {
    why: String,
}

#[derive(Debug, Deserialize)]
pub(crate) enum StepRequest {
    #[serde(rename = "flow_choose")]
    Choose(Choosing),
    #[serde(rename = "flow_send_back")]
    SendBack(Sending),
    #[serde(rename = "flow_skip")]
    Skip(Skipping),
}

impl StepRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[CHOOSE, SEND_BACK, SKIP], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        match self {
            Self::Choose(choosing) => choosing.way.clone(),
            Self::SendBack(sending) => sending.wrong.clone(),
            Self::Skip(skipping) => skipping.why.clone(),
        }
    }
}

/// The step one turn is doing.
#[derive(Debug)]
pub(crate) struct Stepping {
    inner: Arc<Inner>,
    turn: TurnId,
    ways: Vec<Way>,
    back: bool,
    each: bool,
}

impl Stepping {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: TurnId,
        ways: Vec<Way>,
        back: bool,
        each: bool,
    ) -> Self {
        Self {
            inner,
            turn,
            ways,
            back,
            each,
        }
    }

    pub(crate) async fn run(&self, request: StepRequest) -> ToolReply {
        let done = match request {
            StepRequest::Choose(choosing) => self.choose(&choosing.way).await,
            StepRequest::SendBack(sending) => self.send_back(&sending.wrong).await,
            StepRequest::Skip(skipping) => self.skip(&skipping.why).await,
        };
        own_reply(
            done,
            "could not keep what an agent said of its step",
            "It could not be kept.",
        )
    }

    async fn choose(&self, asked: &str) -> Result<String, CoreError> {
        let way = self
            .ways
            .iter()
            .find(|way| way.when.as_deref() == Some(asked.trim()))
            .ok_or(CoreError::Invalid(
                "that is not one of the ways of this step",
            ))?;
        self.inner.store.take_way(self.turn, way.to).await?;
        Ok("Noted.".to_owned())
    }

    async fn send_back(&self, wrong: &str) -> Result<String, CoreError> {
        if !self.back {
            return Err(CoreError::Invalid("this step does not send back"));
        }
        let wrong = said(wrong)?;
        self.inner.store.send_back(self.turn, wrong).await?;
        Ok("Noted. End your answer now.".to_owned())
    }

    async fn skip(&self, why: &str) -> Result<String, CoreError> {
        if !self.each {
            return Err(CoreError::Invalid("this step is not of an item of a list"));
        }
        let why = said(why)?;
        self.inner.store.give_up_item(self.turn, why).await?;
        Ok("Noted. End your answer now.".to_owned())
    }
}

fn said(text: &str) -> Result<String, CoreError> {
    let text: String = text.trim().chars().take(LONGEST_SAID).collect();
    if text.is_empty() {
        return Err(CoreError::Invalid("say it in a few words"));
    }
    Ok(text)
}
