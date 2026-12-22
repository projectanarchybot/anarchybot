//! The one tool by which the bot of a step with more than one way says which to take. It is
//! offered only in the turn of such a step, and takes none but its ways: nothing is ever read
//! out of what the bot writes.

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

pub(crate) fn choose_tool(ways: &[Way]) -> OfferedTool {
    let ifs: Vec<_> = ways.iter().filter_map(|way| way.when.as_deref()).collect();
    OfferedTool::new(
        CHOOSE,
        "Says which way the flow goes after your step.",
        &[("way", json!({"type": "string", "enum": ifs}))],
        &["way"],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) struct Choosing {
    way: String,
}

#[derive(Debug, Deserialize)]
pub(crate) enum ChoiceRequest {
    #[serde(rename = "flow_choose")]
    Choose(Choosing),
}

impl ChoiceRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[CHOOSE], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        let Self::Choose(choosing) = self;
        choosing.way.clone()
    }
}

/// The ways of the step one turn is doing.
#[derive(Debug)]
pub(crate) struct Chooser {
    inner: Arc<Inner>,
    turn: TurnId,
    ways: Vec<Way>,
}

impl Chooser {
    pub(crate) fn new(inner: Arc<Inner>, turn: TurnId, ways: Vec<Way>) -> Self {
        Self { inner, turn, ways }
    }

    pub(crate) async fn run(&self, request: ChoiceRequest) -> ToolReply {
        let ChoiceRequest::Choose(choosing) = request;
        let done = self.choose(&choosing.way).await;
        own_reply(
            done,
            "could not keep the way an agent chose",
            "The way could not be kept.",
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
}
