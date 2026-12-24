//! The tools by which the main assistant proposes, from plain words, an automation or a flow.
//! What it proposes is kept off until the person accepts it.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    Agent, AgentId, AskBefore, AutomationId, AutomationPlan, Condition, ConversationId, Deadline,
    Flow, FlowId, FlowStep, OnFail, PathStep, PersonId, SendBack, TurnId, Way,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    CoreError, Event, Inner, named, now,
    toolbox::{WAITS, own_reply, own_use},
    triggers::TRIGGERS,
};

pub(crate) const AUTOMATION: &str = "automation_propose";
const FLOW: &str = "flow_propose";

pub(crate) fn proposing_tools() -> [OfferedTool; 2] {
    [automation_tool(), flow_tool()]
}

pub(crate) fn automation_tool() -> OfferedTool {
    let events: Vec<_> = TRIGGERS.iter().map(|trigger| trigger.name).collect();
    let step = json!({"type": "object", "properties": {
        "bot": {"type": "string"},
        "do": {"type": "string"},
    }, "required": ["bot", "do"]});
    OfferedTool::new(
        AUTOMATION,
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
            ("replaces", text_property("Routine it takes the place of")),
        ],
        &["name", "when", "then"],
    )
}

fn flow_tool() -> OfferedTool {
    let way = json!({"type": "object", "properties": {
        "to": {"type": "integer"},
        "if": {"type": "string"},
    }, "required": ["to"]});
    let step = json!({"type": "object", "properties": {
        "bot": {"type": "string"},
        "do": {"type": "string"},
        "title": {"type": "string"},
        "ask": {"type": "boolean"},
        "ways": {"type": "array", "items": way},
        "back": {"type": "object", "properties": {
            "to": {"type": "integer"}, "times": {"type": "integer"},
        }, "required": ["to", "times"]},
        "deadline": {"type": "object", "properties": {
            "minutes": {"type": "integer"},
            "then": {"type": "string", "enum": ["remind", "hand", "tell"]},
        }, "required": ["minutes", "then"]},
    }, "required": ["do"]});
    OfferedTool::new(
        FLOW,
        "Proposes a flow of steps the person starts. The person accepts it.",
        &[
            ("name", json!({"type": "string"})),
            (
                "steps",
                json!({"type": "array", "items": step, "description":
                "No bot: the person does it. ask: a yes first. ways: none goes to the next; \
                 `to` counts from 1; several with `if` choose one, without it all begin at once, \
                 and where they meet waits for all. back: may send back to an earlier `to` when \
                 not good, 1-5 times"}),
            ),
            (
                "retries",
                json!({"type": "integer", "description": "0-2, when a service fails"}),
            ),
            (
                "hand",
                json!({"type": "boolean", "description": "Another bot takes a step that fails"}),
            ),
        ],
        &["name", "steps"],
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
    replaces: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FlowWay {
    to: u32,
    #[serde(rename = "if")]
    when: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PathedStep {
    bot: Option<String>,
    #[serde(rename = "do")]
    task: String,
    title: Option<String>,
    #[serde(default)]
    ask: bool,
    ways: Option<Vec<FlowWay>>,
    back: Option<SendBack>,
    deadline: Option<Deadline>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FlowProposal {
    name: String,
    steps: Vec<PathedStep>,
    #[serde(default)]
    retries: u32,
    #[serde(default)]
    hand: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) enum ProposeRequest {
    #[serde(rename = "automation_propose")]
    Automation(Proposal),
    #[serde(rename = "flow_propose")]
    Flow(FlowProposal),
}

impl ProposeRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[AUTOMATION, FLOW], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        match self {
            Self::Automation(proposal) => proposal.name.clone(),
            Self::Flow(proposal) => proposal.name.clone(),
        }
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

    pub(crate) async fn run(&self, request: ProposeRequest) -> ToolReply {
        let (done, failed) = match request {
            ProposeRequest::Automation(proposal) => (
                self.automation(proposal).await,
                "The automation could not be proposed.",
            ),
            ProposeRequest::Flow(proposal) => {
                (self.flow(proposal).await, "The flow could not be proposed.")
            }
        };
        own_reply(done, "an agent could not make a proposal", failed)
    }

    /// Whom it is proposed to, and the team that may be asked to act.
    async fn asked(&self) -> Result<(PersonId, Vec<Agent>), CoreError> {
        let store = &self.inner.store;
        let asker = match self.turn {
            Some(turn) => store.turn_asker(turn).await?,
            None => None,
        };
        let by = asker.ok_or(CoreError::Invalid("nobody is known to have asked"))?;
        let team = self.inner.team_of(Some(by.clone())).await?;
        Ok((by, team))
    }

    async fn automation(&self, mut proposal: Proposal) -> Result<String, CoreError> {
        let store = &self.inner.store;
        let (by, agents) = self.asked().await?;
        let replaced = match proposal.replaces.take() {
            Some(name) => {
                let found = store.routine_named(by.clone(), name).await;
                Some(found.map_err(|_| CoreError::Invalid("there is no routine by that name"))?)
            }
            None => None,
        };
        let plan = self.inner.planned(proposal, &agents).await?;
        let conversation = self.conversation_id.clone();
        let project = store.conversation(conversation.clone()).await?.project_id;
        store
            .propose_automation(plan, project, by, conversation, replaced, now())
            .await?;
        self.inner.automations_changed();
        Ok(WAITS.to_owned())
    }

    async fn flow(&self, proposal: FlowProposal) -> Result<String, CoreError> {
        let store = &self.inner.store;
        let (_, agents) = self.asked().await?;
        let mut steps = Vec::new();
        for step in proposal.steps {
            let ways = step.ways.map(|ways| {
                let way = |way: FlowWay| Way {
                    // Counted from 1 for the model; 0 is refused as leading back.
                    to: way.to.saturating_sub(1),
                    when: way.when,
                };
                ways.into_iter().map(way).collect()
            });
            let back = step.back.map(|back| SendBack {
                to: back.to.saturating_sub(1),
                ..back
            });
            steps.push(PathStep {
                agent_id: step.bot.map(|name| bot(&agents, &name)).transpose()?,
                task: step.task,
                wait: step.ask,
                title: step.title,
                ways,
                back,
                deadline: step.deadline,
            });
        }
        self.inner.check_path(&mut steps).await?;
        let conversation = self.conversation_id.clone();
        let flow = Flow {
            id: FlowId::random(),
            project_id: store.conversation(conversation).await?.project_id,
            name: named(&proposal.name)?,
            steps,
            on_fail: OnFail {
                retries: proposal.retries.min(2),
                hand: proposal.hand,
            },
            proposed: true,
        };
        // A proposal keeps no version, so who it would be of does not matter.
        store.put_flow(flow, PersonId::owner(), now()).await?;
        self.inner.tell(Event::Flows);
        Ok(WAITS.to_owned())
    }
}

impl Inner {
    /// What a proposal says, as a plan that is still off.
    pub(crate) async fn planned(
        &self,
        proposal: Proposal,
        agents: &[Agent],
    ) -> Result<AutomationPlan, CoreError> {
        let mut steps = Vec::new();
        for step in proposal.then {
            steps.push(FlowStep {
                agent_id: bot(agents, &step.bot)?,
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
                "bot" => bot(agents, &text)?.to_string(),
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
        self.checked_automation(plan).await
    }
}

/// The bot of the team by that name, without regard to case.
pub(crate) fn bot(agents: &[Agent], asked: &str) -> Result<AgentId, CoreError> {
    let asked = asked.trim().to_lowercase();
    agents
        .iter()
        .find(|agent| !agent.removed && agent.profile.name.to_lowercase() == asked)
        .map(|agent| agent.id.clone())
        .ok_or(CoreError::Invalid(
            "there is no bot by that name: use the names of the team",
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbox::told_size;

    /// What each tool adds to each turn of the main assistant, in characters.
    #[test]
    fn the_tools_stay_small() {
        for tool in proposing_tools() {
            let name = tool.name.clone();
            let told = told_size(&[tool]);

            assert!(told < 900, "{name}: {told}");
        }
    }
}
