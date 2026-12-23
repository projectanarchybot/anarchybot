//! The plan a bot shows before a work that takes long. It is a request like any other: the person
//! approves it or not, with the buttons of everything else that is asked.

use anarchy_engine::{OfferedTool, text_property};
use serde::Deserialize;
use serde_json::Value;

use crate::toolbox::own_use;

pub(crate) const PLAN: &str = "plan_show";

pub(crate) fn plan_tool() -> OfferedTool {
    OfferedTool::new(
        PLAN,
        "Before a work the person asked for that takes many steps or long, shows them your plan and \
         waits for their yes. Not for what is quick.",
        &[(
            "plan",
            text_property("A few short lines, in their language"),
        )],
        &["plan"],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) struct Shown {
    pub(crate) plan: String,
}

#[derive(Debug, Deserialize)]
pub(crate) enum PlanRequest {
    #[serde(rename = "plan_show")]
    Show(Shown),
}

impl PlanRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[PLAN], tool, input)
    }

    pub(crate) fn plan(self) -> String {
        let Self::Show(shown) = self;
        shown.plan
    }
}
