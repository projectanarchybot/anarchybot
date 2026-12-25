//! What a person lets each bot do without asking, and what they ask of all of them in their words.
//! Only a person changes any of it, on the screen.

use anarchy_browser::site_named;
use anarchy_store::{AgentId, ConnectorId, PersonId, Rule, StoreError, Trust};
use anarchy_tools::McpTool;
use serde::Serialize;

use crate::{Core, CoreError, now, policy};

/// A tool of a linked app, as the page of a bot lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppTool {
    pub name: String,
    pub spends: bool,
}

const MOST_SITES: usize = 50;
const LONGEST_RULE: usize = 300;

/// The sites as typed, each by its name, in order and once.
pub(crate) fn named_sites(typed: &[String]) -> Result<Vec<String>, CoreError> {
    if typed.len() > MOST_SITES {
        return Err(CoreError::Invalid("there are too many sites"));
    }
    let mut sites = typed
        .iter()
        .map(|typed| site_named(typed))
        .collect::<Option<Vec<_>>>()
        .ok_or(CoreError::Invalid("that is not the name of a site"))?;
    sites.sort();
    sites.dedup();
    Ok(sites)
}

impl Core {
    /// What was chosen of a bot.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn trust(&self, agent_id: AgentId) -> Result<Trust, CoreError> {
        Ok(self.inner.store.trust(agent_id).await?)
    }

    /// The tools of a linked app `person` sees, each with whether it spends credits when nobody
    /// marked it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such app, or the database cannot be read.
    pub async fn app_tools(
        &self,
        connector_id: &ConnectorId,
        person: &PersonId,
    ) -> Result<Vec<AppTool>, CoreError> {
        if !self.inner.connector(connector_id).await?.reached_by(person) {
            return Err(StoreError::NotFound("connector").into());
        }
        let listed = self.inner.connectors.listed(connector_id);
        let tool = |one: McpTool| AppTool {
            spends: one.charges.is_some() || policy::spends(&one.name),
            name: one.name,
        };
        Ok(listed.into_iter().map(tool).collect())
    }

    /// Keeps what was chosen of a bot. It holds from the next thing the bot does.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot, a site has no name or there are too many.
    pub async fn set_trust(&self, agent_id: AgentId, mut trust: Trust) -> Result<(), CoreError> {
        if let Some(sites) = &mut trust.sites {
            *sites = named_sites(sites)?;
        }
        self.inner.store.set_trust(agent_id, trust).await?;
        // A process started ahead was told what it may do as it was.
        self.inner.engines.forget_warm();
        Ok(())
    }

    /// What a person asked of all bots, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn rules(&self, person: PersonId) -> Result<Vec<Rule>, CoreError> {
        Ok(self.inner.store.rules(person).await?)
    }

    /// # Errors
    ///
    /// Fails when the text is empty or too long, or there are too many.
    pub async fn add_rule(&self, person: PersonId, text: &str) -> Result<(), CoreError> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() || text.chars().count() > LONGEST_RULE {
            return Err(CoreError::Invalid("write it in one short sentence"));
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        self.inner.store.add_rule(person, id, text, now()).await?;
        self.inner.engines.forget_warm();
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person has no such rule.
    pub async fn remove_rule(&self, person: PersonId, id: String) -> Result<(), CoreError> {
        self.inner.store.remove_rule(person, id).await?;
        self.inner.engines.forget_warm();
        Ok(())
    }
}
