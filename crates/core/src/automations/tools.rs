//! The one tool by which the main assistant proposes an automation from plain words. What it
//! proposes is kept off until the person turns it on.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    Agent, AskBefore, AutomationId, AutomationPlan, Condition, ConversationId, FlowStep, TurnId,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    CoreError, Inner, now,
    toolbox::{WAITS, own_reply, own_use},
    triggers::TRIGGERS,
};

const PROPOSE: &str = "automation_propose";
const FAILED: &str = "The automation could not be proposed.";

pub(crate) fn automation_tool() -> OfferedTool {
    let events: Vec<_> = TRIGGERS.iter().map(|trigger| trigger.name).collect();
    let step = json!({"type": "object", "properties": {
        "bot": {"type": "string"},
        "do": {"type": "string"},
    }, "required": ["bot", "do"]});
    OfferedTool::new(
        PROPOSE,
        "Proposes an automation: when something happens, bots act. The person turns it on.",
        &[
            ("name", json!({"type": "string"})),
            ("when", json!({"type": "string", "enum": events})),
            (
                "with",
                json!({"type": "object", "description":
                "Only these: kind, list, type (image, text, other), bot or calendar (name), \
                 after (hours; minutes for bot_waits), before (minutes)"}),
            ),
            ("if", text_property("Condition, when there is one")),
            ("then", json!({"type": "array", "items": step})),
            (
                "ask",
                json!({"type": "string", "enum": ["always", "outside"]}),
            ),
        ],
        &["name", "when", "then"],
    )
}

#[derive(Debug, Deserialize)]
struct Step {
    bot: String,
    #[serde(rename = "do")]
    task: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Proposal {
    name: String,
    when: String,
    #[serde(default)]
    with: Map<String, Value>,
    #[serde(rename = "if")]
    only_if: Option<String>,
    then: Vec<Step>,
    ask: Option<AskBefore>,
}

#[derive(Debug, Deserialize)]
pub(crate) enum AutomationRequest {
    #[serde(rename = "automation_propose")]
    Propose(Proposal),
}

impl AutomationRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[PROPOSE], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        let Self::Propose(proposal) = self;
        proposal.name.clone()
    }
}

/// Where one turn of the main assistant proposes from.
#[derive(Debug)]
pub(crate) struct Proposer {
    inner: Arc<Inner>,
    /// Absent in a process started ahead.
    turn: Option<TurnId>,
    conversation_id: ConversationId,
}

impl Proposer {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        conversation_id: ConversationId,
    ) -> Self {
        Self {
            inner,
            turn,
            conversation_id,
        }
    }

    pub(crate) async fn run(&self, request: AutomationRequest) -> ToolReply {
        let AutomationRequest::Propose(proposal) = request;
        let done = self.propose(proposal).await;
        own_reply(done, "an agent could not propose an automation", FAILED)
    }

    async fn propose(&self, proposal: Proposal) -> Result<String, CoreError> {
        let store = &self.inner.store;
        let asker = match self.turn {
            Some(turn) => store.turn_asker(turn).await?,
            None => None,
        };
        let by = asker.ok_or(CoreError::Invalid("nobody is known to have asked"))?;
        let agents = store.agents().await?;
        let bot = |name: &str| {
            let found = agents
                .iter()
                .find(|agent: &&Agent| !agent.removed && same(&agent.profile.name, name));
            found
                .map(|agent| agent.id.clone())
                .ok_or(CoreError::Invalid(
                    "there is no bot by that name: use the names of the team",
                ))
        };
        let mut steps = Vec::new();
        for step in proposal.then {
            steps.push(FlowStep {
                agent_id: bot(&step.bot)?,
                task: step.task,
                wait: false,
            });
        }
        let mut with = std::collections::BTreeMap::new();
        for (name, value) in proposal.with {
            let text = match value {
                Value::String(text) => text,
                other => other.to_string(),
            };
            let text = match name.as_str() {
                "bot" => bot(&text)?.to_string(),
                _ => text,
            };
            with.insert(name, text);
        }
        let plan = AutomationPlan {
            id: AutomationId::random(),
            name: proposal.name,
            event: proposal.when,
            with,
            only_if: proposal
                .only_if
                .filter(|text| !text.trim().is_empty())
                .map(|text| Condition::Sentence { text }),
            steps,
            ask: proposal.ask.unwrap_or(AskBefore::Outside),
            on: false,
        };
        let plan = self.inner.checked_automation(plan).await?;
        let conversation = self.conversation_id.clone();
        let project = store.conversation(conversation.clone()).await?.project_id;
        store
            .save_automation(plan, project, by, Some(conversation), now())
            .await?;
        self.inner.automations_changed();
        Ok(WAITS.to_owned())
    }
}

fn same(name: &str, asked: &str) -> bool {
    name.to_lowercase() == asked.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the tool adds to each turn of the main assistant, in characters.
    #[test]
    fn the_tool_stays_small() {
        let tool = automation_tool();
        let told = tool.name.len() + tool.description.len() + tool.input_schema.to_string().len();

        assert!(told < 900, "{told}");
    }
}
