//! The tools by which the main assistant proposes, from plain words, an automation, a flow or the
//! form of one. What it proposes is kept off until the person accepts it or turns it on.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    Agent, AgentId, AskBefore, AutomationId, AutomationPlan, Condition, ConversationId, Deadline,
    Flow, FlowId, FlowStep, FormPlan, MEETING_ENDED, NOTICE_ARRIVED, OnFail, PAGE_CHANGED,
    PLACE_CROSSED, PRICE_UNDER, PathStep, PersonId, Question, Role, SPENT_OVER, SendBack, TurnId,
    Way,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    CoreError, Event, Inner,
    flows::form::checked_plan,
    named, now,
    toolbox::{WAITS, own_reply, own_use},
    triggers::TRIGGERS,
};

pub(crate) const AUTOMATION: &str = "automation_propose";
const FLOW: &str = "flow_propose";
const FORM: &str = "form_propose";
/// Arrivals a day of a form the person did not set.
const A_DAY: u32 = 20;
/// Chosen on the screen alone: telling the assistant of them would weigh on each of its turns.
const ON_SCREEN: [&str; 6] = [
    NOTICE_ARRIVED,
    PAGE_CHANGED,
    PRICE_UNDER,
    SPENT_OVER,
    MEETING_ENDED,
    PLACE_CROSSED,
];

pub(crate) fn proposing_tools() -> [OfferedTool; 3] {
    [automation_tool(), flow_tool(), form_tool()]
}

pub(crate) fn automation_tool() -> OfferedTool {
    let events: Vec<_> = TRIGGERS
        .iter()
        .map(|trigger| trigger.name)
        .filter(|name| !ON_SCREEN.contains(name))
        .collect();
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
                "Only: kind, list, type (image, text, other), bot or calendar (name), \
                 after (hours; minutes for bot_waits, quiet), before (minutes)"}),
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
    // Few words, as the main assistant is told of this in every turn.
    let way = json!({"type": "object", "properties": {
        "to": {"type": "integer"},
        "if": {"type": "string"},
    }});
    let step = json!({"type": "object", "properties": {
        "bot": {"type": "string"},
        "do": {"type": "string"},
        "title": {"type": "string"},
        "ask": {"type": "boolean"},
        "ways": {"type": "array", "items": way},
        "back": {"type": "object", "properties": {
            "to": {"type": "integer"}, "times": {"type": "integer"},
        }},
        "deadline": {"type": "object", "properties": {
            "minutes": {"type": "integer"},
            "then": {"enum": ["remind", "hand", "tell"]},
        }},
    }, "required": ["do"]});
    OfferedTool::new(
        FLOW,
        "Proposes a flow. The person accepts it.",
        &[
            ("name", json!({"type": "string"})),
            (
                "steps",
                json!({"type": "array", "items": step, "description":
                "No bot: the person. ask: yes first. ways (`to` from 1): with `if` one is chosen, \
                 else all run at once and join. back: redo from `to`, 1-5 times. retries 0-2, \
                 hand (another bot): on failure"}),
            ),
            ("retries", json!({"type": "integer"})),
            ("hand", json!({"type": "boolean"})),
        ],
        &["name", "steps"],
    )
}

fn form_tool() -> OfferedTool {
    let question = json!({"type": "object", "properties": {
        "label": {"type": "string"},
        "kind": {"enum": ["short", "long", "number", "day", "choice", "picture"]},
        "required": {"type": "boolean"},
        "options": {"type": "array", "items": {"type": "string"}},
    }, "required": ["label", "kind"]});
    OfferedTool::new(
        FORM,
        "Writes the form by which strangers start a flow. The person turns it on.",
        &[
            ("flow", text_property("Its name")),
            ("title", json!({"type": "string"})),
            ("line", text_property("Under the title")),
            ("questions", json!({"type": "array", "items": question})),
        ],
        &["flow", "title", "questions"],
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
pub(crate) struct FormProposal {
    flow: String,
    title: String,
    #[serde(default)]
    line: String,
    questions: Vec<Question>,
}

#[derive(Debug, Deserialize)]
pub(crate) enum ProposeRequest {
    #[serde(rename = "automation_propose")]
    Automation(Proposal),
    #[serde(rename = "flow_propose")]
    Flow(FlowProposal),
    #[serde(rename = "form_propose")]
    Form(FormProposal),
}

impl ProposeRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[AUTOMATION, FLOW, FORM], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        match self {
            Self::Automation(proposal) => proposal.name.clone(),
            Self::Flow(proposal) => proposal.name.clone(),
            Self::Form(proposal) => proposal.title.clone(),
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
            ProposeRequest::Form(proposal) => {
                (self.form(proposal).await, "The form could not be written.")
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
            paused: false,
        };
        // A proposal keeps no version, so who it would be of does not matter.
        store.put_flow(flow, PersonId::owner(), now()).await?;
        self.inner.tell(Event::Flows);
        Ok(WAITS.to_owned())
    }
}

impl Proposer {
    /// Writes the form of a flow whoever asks may change, leaving it off.
    async fn form(&self, proposal: FormProposal) -> Result<String, CoreError> {
        let store = &self.inner.store;
        let (by, agents) = self.asked().await?;
        if self.inner.role_of(&by).await? < Role::Member {
            return Err(CoreError::Invalid("who asked may not change flows"));
        }
        let conversation = self.conversation_id.clone();
        let project = store.conversation(conversation).await?.project_id;
        let wanted = proposal.flow.trim().to_lowercase();
        let theirs = |step: &PathStep| {
            let used = |id: &AgentId| agents.iter().any(|agent: &Agent| agent.id == *id);
            step.agent_id.as_ref().is_none_or(used)
        };
        let flow = store
            .flows(project)
            .await?
            .into_iter()
            .find(|flow| flow.name.to_lowercase() == wanted && flow.steps.iter().all(&theirs))
            .ok_or(CoreError::Invalid("there is no flow by that name"))?;
        let kept = store.flow_form(flow.id.clone()).await?;
        if kept.as_ref().is_some_and(|form| form.receiving) {
            return Err(CoreError::Invalid(
                "this form is receiving: the person changes it, or turns it off first",
            ));
        }
        let plan = checked_plan(FormPlan {
            title: proposal.title,
            line: proposal.line,
            questions: proposal.questions,
            per_day: kept.map_or(A_DAY, |form| form.plan.per_day),
        })?;
        store.put_flow_form(flow.id, plan, by).await?;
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
            missing: None,
            gather: None,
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
