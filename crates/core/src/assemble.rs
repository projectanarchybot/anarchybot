//! The coordinator: from what the person wants to get done, one turn whose only tool proposes a
//! team. Nothing is created: the person changes the proposal and accepts it, or not.

use std::{sync::PoisonError, time::Duration};

use anarchy_engine::{
    Conversation, Decision, EngineError, EngineEvent, FailureKind, OfferedTool, ToolReply,
    TurnOutcome, TurnStatus,
};
use anarchy_store::{Autonomy, Color, Engine, Profile, Shape, Teamwork, Tools, Voice};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::{Instant, sleep_until};
use tokio_util::sync::CancellationToken;

use crate::{Core, CoreError, checked, gate::stopped, log, notices::Happened, now, turn::usage_of};

const PROPOSE: &str = "propose_team";
/// Agents one proposal has at most.
const MOST_PROPOSED: usize = 5;
const LONGEST_GOAL: usize = 4_000;
/// How long an engine has to stop by itself.
const STOP_GRACE: Duration = Duration::from_secs(5);

const SYSTEM: &str = "You assemble a small team of agents for one person. From their goal, choose \
    at most five agents, each with one clear part, and propose them with propose_team, once. Fewer \
    is better. Write names, roles and instructions in the language of the goal. The first one \
    coordinates: it may ask the others for help. Give each agent only the tools its part needs. \
    You have no other tool, and nothing is created until the person accepts.";

impl Core {
    /// Proposes a team for a goal, with the engine and model the person chose. Empty when the
    /// person stopped it.
    ///
    /// # Errors
    ///
    /// Fails when the goal is not valid, the month's limit was reached, another team is being
    /// assembled, or the engine does not answer.
    pub async fn assemble(
        &self,
        goal: &str,
        engine: Engine,
        model: &str,
    ) -> Result<Vec<Profile>, CoreError> {
        let goal = goal.trim();
        if goal.is_empty() || goal.chars().count() > LONGEST_GOAL {
            return Err(CoreError::Invalid(
                "say what the team is for, in a few lines",
            ));
        }
        let inner = &self.inner;
        // Refuses the model before anything is started with it.
        checked(Profile::new("Team", engine, model)).await?;
        if inner.store.is_spent(now()).await? {
            return Err(CoreError::OverLimit);
        }
        let stop = inner.stop.child_token();
        {
            let mut assembling = inner
                .assembling
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if assembling.as_ref().is_some_and(|one| !one.is_cancelled()) {
                return Err(CoreError::Busy);
            }
            *assembling = Some(stop.clone());
        }
        // Lets the next one in however this ends.
        let _free = stop.clone().drop_guard();
        self.propose(goal, engine, model, &stop).await
    }

    /// Stops the team being assembled.
    pub fn stop_assembling(&self) {
        let assembling = self
            .inner
            .assembling
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(stop) = assembling.as_ref() {
            stop.cancel();
        }
    }

    async fn propose(
        &self,
        goal: &str,
        engine: Engine,
        model: &str,
        stop: &CancellationToken,
    ) -> Result<Vec<Profile>, CoreError> {
        let inner = &self.inner;
        let agents = inner.store.agents().await?;
        let names: Vec<_> = agents
            .iter()
            .filter(|agent| !agent.removed)
            .map(|agent| agent.profile.name.as_str())
            .collect();
        let mut asked = format!("The goal:\n{goal}");
        if !names.is_empty() {
            asked = format!(
                "{asked}\n\nAgents that exist already, not to be proposed again: {}.",
                names.join(", ")
            );
        }
        let mut proposal = Proposal {
            engine,
            model: model.to_owned(),
            taken: names.iter().map(|name| name.to_lowercase()).collect(),
            look: names.len(),
            agents: Vec::new(),
        };
        let via = inner.store.via_of(engine, model.to_owned()).await?;
        let access = inner
            .access_of(&via)
            .ok_or(CoreError::Invalid("that service of models was removed"))?;
        let folder = &inner.assembly_folder;
        let tool = propose_tool();
        let outcome = inner
            .engines
            .consult(
                &access,
                model,
                SYSTEM,
                tool,
                folder,
                &asked,
                &mut proposal,
                stop,
            )
            .await;
        let outcome = outcome.map_err(|error| {
            log("could not assemble a team", &error);
            match error {
                EngineError::Spawn { .. } => CoreError::NotInstalled,
                _ => CoreError::Unanswered,
            }
        })?;
        let listed = inner.engines.catalog.of_service(model);
        let usage = usage_of(engine, model, &via, &outcome, listed.as_ref());
        inner
            .store
            .count_outside_turns(now(), None, usage.cost_usd, usage.estimated)
            .await?;
        // It counts toward the limit that is told about as any turn does.
        if let Some(cost) = usage.cost_usd.filter(|cost| *cost > 0.0) {
            inner.notices.happened(Happened::Spent(cost));
        }
        inner.tell(crate::Event::Workspace);
        match outcome.status {
            _ if stop.is_cancelled() => Ok(Vec::new()),
            TurnStatus::Failed(failure) if failure.kind == FailureKind::SignedOut => {
                Err(CoreError::NotSignedIn)
            }
            _ if proposal.agents.is_empty() => Err(CoreError::Unanswered),
            _ => Ok(proposal.agents),
        }
    }
}

/// What a turn with a single tool of ours gives its uses to.
pub(crate) trait Taker {
    /// The name of the tool.
    fn tool(&self) -> &'static str;

    /// Checks and keeps what one use of it says.
    async fn take(&mut self, input: &Value) -> ToolReply;
}

/// Runs the one turn of a model that has a single tool, to its end.
pub(crate) async fn coordinate(
    conversation: &mut impl Conversation,
    goal: &str,
    taker: &mut impl Taker,
    stop: &CancellationToken,
) -> Result<TurnOutcome, EngineError> {
    conversation.send(goal).await?;
    let interrupt = conversation.interrupt_handle();
    let mut deadline: Option<Instant> = None;
    loop {
        let event = tokio::select! {
            () = stop.cancelled(), if deadline.is_none() => {
                deadline = Some(Instant::now() + STOP_GRACE);
                // Whether it worked shows in what follows.
                let _ = interrupt.interrupt().await;
                continue;
            }
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                return Ok(stopped());
            }
            event = conversation.next_event() => event?,
        };
        match event {
            EngineEvent::ToolRequest { request, call } => {
                let reply = if call.tool == taker.tool() {
                    taker.take(&call.input).await
                } else {
                    ToolReply::failed("There is no such tool.")
                };
                conversation.reply(&request, reply).await?;
            }
            EngineEvent::Permission { request, .. } => {
                let deny = Decision::Deny(format!("Only {} may be used.", taker.tool()));
                conversation.answer(&request, deny).await?;
            }
            EngineEvent::Done(outcome) => return Ok(outcome),
            _ => {}
        }
    }
}

fn propose_tool() -> OfferedTool {
    let text = |description: &str| json!({"type": "string", "description": description});
    let yes = |description: &str| json!({"type": "boolean", "description": description});
    OfferedTool {
        name: PROPOSE.to_owned(),
        description: "Shows the person the team you propose.".to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {"agents": {
                "type": "array",
                "maxItems": MOST_PROPOSED,
                "items": {
                    "type": "object",
                    "properties": {
                        "name": text("A short first name"),
                        "role": text("Its part, in a few words"),
                        "instructions": text("How it should work, in a few sentences"),
                        "changes": yes("Whether it changes files, asking the person first"),
                        "commands": yes("Whether it needs to run commands"),
                        "web": yes("Whether it needs the web"),
                        "delegates": yes("Whether it may ask the others for help"),
                    },
                    "required": ["name", "role", "instructions"],
                },
            }},
            "required": ["agents"],
        }),
        rare: false,
    }
}

#[derive(Deserialize)]
struct Proposed {
    name: String,
    role: String,
    instructions: String,
    #[serde(default)]
    changes: bool,
    #[serde(default)]
    commands: bool,
    #[serde(default)]
    web: bool,
    #[serde(default)]
    delegates: bool,
}

/// What the coordinator proposed so far, and what each proposal is checked against.
pub(crate) struct Proposal {
    engine: Engine,
    model: String,
    /// Names no agent may have, in small letters.
    taken: Vec<String>,
    /// How many agents there are, so that each new one looks different.
    look: usize,
    agents: Vec<Profile>,
}

impl Taker for Proposal {
    fn tool(&self) -> &'static str {
        PROPOSE
    }

    /// Replaces the proposal with the one just made. Only what passes the checks of any profile
    /// stays, and nothing gets more than a new agent that asks: no connector and no secret.
    async fn take(&mut self, input: &Value) -> ToolReply {
        #[derive(Deserialize)]
        struct Team {
            agents: Vec<Proposed>,
        }
        let team = match Team::deserialize(input) {
            Ok(team) => team,
            Err(error) => return ToolReply::failed(error.to_string()),
        };
        self.agents.clear();
        let mut refused = Vec::new();
        for proposed in team.agents.into_iter().take(MOST_PROPOSED) {
            let number = self.look + self.agents.len();
            let profile = Profile {
                name: proposed.name,
                role: proposed.role,
                instructions: proposed.instructions,
                // Never above asking the person.
                autonomy: match proposed.changes || proposed.commands {
                    true => Autonomy::Ask,
                    false => Autonomy::Read,
                },
                tools: Tools {
                    files: true,
                    commands: proposed.commands,
                    web: proposed.web,
                    browser: false,
                    calendar: false,
                    mail: false,
                    connectors: Vec::new(),
                    skills: Vec::new(),
                },
                team: Teamwork {
                    delegates: proposed.delegates,
                    ..Teamwork::default()
                },
                effort: None,
                voice: Voice::default(),
                shape: SHAPES[number % SHAPES.len()],
                color: COLORS[number % COLORS.len()],
                ..Profile::new("Team", self.engine, &self.model)
            };
            let name = profile.name.clone();
            match checked(profile).await {
                Ok(profile) => {
                    let lower = profile.name.to_lowercase();
                    let known = |one: &Profile| one.name.to_lowercase() == lower;
                    if self.taken.contains(&lower) || self.agents.iter().any(known) {
                        refused.push(format!("{name}: the name is taken"));
                    } else {
                        self.agents.push(profile);
                    }
                }
                Err(error) => refused.push(format!("{name}: {error}")),
            }
        }
        if self.agents.is_empty() {
            return ToolReply::failed(format!("Nothing could be used. {}", refused.join("; ")));
        }
        ToolReply::done("The person is looking at your proposal. Say in one line that it is ready.")
    }
}

const SHAPES: [Shape; 6] = [
    Shape::Arch,
    Shape::Leaf,
    Shape::Shield,
    Shape::Clover,
    Shape::Petals,
    Shape::Burst,
];
const COLORS: [Color; 6] = [
    Color::Orange,
    Color::Green,
    Color::Violet,
    Color::Blue,
    Color::Pink,
    Color::Yellow,
];
