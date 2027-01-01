//! One short request, on behalf of a person and outside any conversation, to the cheapest model
//! the account of their assistant has.

use std::time::Duration;

use anarchy_engine::{OfferedTool, TurnStatus};
use anarchy_store::{Agent, AgentId, Engine, PersonId};
use tokio::time::timeout;

use crate::{
    CoreError, Event, Inner, assemble::Taker, log, notices::Happened, now, prices, turn::usage_of,
};

/// A model that takes longer is given up on.
const LONGEST_WAIT: Duration = Duration::from_secs(3 * 60);

impl Inner {
    /// Asks, with `tool` as the only way to answer. Fails when nobody can be asked, the month's
    /// limit was reached, or the engine does not answer.
    pub(crate) async fn ask_cheaply(
        &self,
        person: &PersonId,
        system: &str,
        tool: OfferedTool,
        goal: &str,
        taker: &mut impl Taker,
    ) -> Result<(), CoreError> {
        let agent = self.helper_of(person).await?;
        let engine = agent.profile.engine;
        let model = self
            .cheaper_model(&agent)
            .unwrap_or_else(|| agent.profile.model.clone());
        self.ask_once(None, engine, &model, system, tool, goal, taker)
            .await?;
        Ok(())
    }

    /// Asks `model` once, outside any conversation, with `tool` as all it has, and counts what it
    /// cost, as of `of` when it was asked for one bot, whose limit then holds too. Gives back the
    /// cost, when the tool said.
    #[expect(clippy::too_many_arguments, reason = "one request, each part its own")]
    pub(crate) async fn ask_once(
        &self,
        of: Option<AgentId>,
        engine: Engine,
        model: &str,
        system: &str,
        tool: OfferedTool,
        goal: &str,
        taker: &mut impl Taker,
    ) -> Result<Option<f64>, CoreError> {
        let spent = match &of {
            Some(agent) => self.store.is_spent_by(agent.clone(), now()).await?,
            None => self.store.is_spent(now()).await?,
        };
        if spent {
            return Err(CoreError::OverLimit);
        }
        let via = self.store.via_of(engine, model.to_owned()).await?;
        let access = self
            .access_of(&via)
            .ok_or(CoreError::Invalid("that service of models was removed"))?;
        let stop = self.stop.child_token();
        let folder = &self.assembly_folder;
        let asked = self
            .engines
            .consult(&access, model, system, tool, folder, goal, taker, &stop);
        let outcome = timeout(LONGEST_WAIT, asked)
            .await
            .map_err(|_| CoreError::Unanswered)?
            .map_err(|error| {
                log("could not ask a model", &error);
                CoreError::Unanswered
            })?;
        let listed = self.engines.catalog.of_service(model);
        let usage = usage_of(engine, model, &via, &outcome, listed.as_ref());
        self.store
            .count_outside_turns(now(), of, usage.cost_usd, usage.estimated)
            .await?;
        if let Some(cost) = usage.cost_usd.filter(|cost| *cost > 0.0) {
            self.notices.happened(Happened::Spent(cost));
        }
        self.tell(Event::Workspace);
        match outcome.status {
            TurnStatus::Failed(_) => Err(CoreError::Unanswered),
            _ => Ok(usage.cost_usd),
        }
    }

    /// The model that costs less than the one of an agent. `None` when there is none to tell.
    pub(crate) fn cheaper_model(&self, agent: &Agent) -> Option<String> {
        self.cheaper(agent.profile.engine, &agent.profile.model)
    }

    /// The same, of a model of an engine.
    pub(crate) fn cheaper(&self, engine: Engine, model: &str) -> Option<String> {
        match engine {
            // A service of another says nothing of its prices.
            _ if model.starts_with('@') => None,
            Engine::Claude => Some("haiku".to_owned()),
            // Its model is named with it.
            Engine::Acp => None,
            Engine::Codex => self
                .engines
                .catalog
                .codex_ids()
                .and_then(|models| prices::cheapest(&models).map(str::to_owned)),
        }
    }

    /// The assistant of a person, or else the first agent there is.
    pub(crate) async fn helper_of(&self, person: &PersonId) -> Result<Agent, CoreError> {
        let (modes, agents) = tokio::try_join!(self.store.modes(), self.store.agents())?;
        let assistant = modes
            .into_iter()
            .find(|mode| mode.person_id == *person)
            .and_then(|mode| mode.assistant_id);
        let mut there = agents.into_iter().filter(|agent| !agent.removed);
        let first = there.next();
        let chosen = there.find(|agent| Some(&agent.id) == assistant.as_ref());
        chosen
            .or(first)
            .ok_or(CoreError::Invalid("there is no bot to ask"))
    }
}
