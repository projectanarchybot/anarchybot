//! The accounts, services and tools: switched off and on, which account is in use, and what may
//! be spent. Before one is switched off, the bots that use it are named with where each goes.

use std::{collections::HashSet, sync::Arc};

use anarchy_store::{Account, AccountId, Agent, AgentId, Engine, Proposed, Spare, StoreError, Via};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    Setting,
    apply::{Current, switched},
    bots::{read_model, written},
};
use crate::{CoreError, Inner, now};

const OFF: &str = "off";
const ON: &str = "on";
const ENGINES: [(Engine, &str); 2] = [(Engine::Claude, "Claude"), (Engine::Codex, "Codex")];
const MOST_USD: f64 = 1_000_000.0;
/// The setting of the line of a bot that goes elsewhere with what is switched off.
pub(super) const MOVES: &str = "moves";

/// A bot that goes elsewhere when something is switched off: where it was and where it goes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Move {
    id: AgentId,
    name: String,
    /// `engine:model` before and after. Absent after: it stays, and cannot answer.
    from: String,
    to: Option<String>,
    from_name: String,
    to_name: Option<String>,
}

/// What switching something off takes, and what gives it back.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Switching {
    /// Those that were on.
    ids: Vec<String>,
    /// The account in use of the program, when it is of one.
    chosen: Option<AccountId>,
    moves: Vec<Move>,
}

/// What a conversation calls who answers.
fn via_name(via: &Via) -> String {
    match via {
        Via::Account(account) if !account.name.is_empty() => account.name.clone(),
        Via::Account(account) => engine_name(account.engine).to_owned(),
        Via::Provider(provider) => provider.name.clone(),
        Via::Tool(tool) => tool.name.clone(),
        Via::Off(name) => name.clone(),
        Via::Gone => String::new(),
    }
}

fn engine_name(engine: Engine) -> &'static str {
    ENGINES
        .iter()
        .find(|(one, _)| *one == engine)
        .map_or("", |(_, name)| name)
}

fn engine_named(name: &str) -> Option<Engine> {
    ENGINES
        .iter()
        .find(|(_, one)| one.eq_ignore_ascii_case(name.trim()))
        .map(|(engine, _)| *engine)
}

/// An amount as it is kept, or `off` for none.
pub(super) fn wanted_amount(asked: &str) -> Result<String, CoreError> {
    let refused = CoreError::Invalid("say an amount in US dollars, or off");
    let asked = asked.trim().to_lowercase();
    if asked == OFF {
        return Ok(asked);
    }
    let digits = asked
        .trim_start_matches("us$")
        .trim_start_matches('$')
        .trim();
    let usd: f64 = digits.replace(',', ".").parse().map_err(|_| refused)?;
    if !(0.0..=MOST_USD).contains(&usd) {
        return Err(CoreError::Invalid("this limit cannot be used"));
    }
    Ok(usd.to_string())
}

fn amount_now(usd: Option<f64>) -> String {
    usd.map_or_else(|| OFF.to_owned(), |usd| usd.to_string())
}

impl Inner {
    async fn accounts_of(&self, engine: Engine) -> Result<Vec<Account>, CoreError> {
        let mut accounts = self.store.accounts().await?;
        accounts.retain(|account| account.engine == engine);
        Ok(accounts)
    }

    /// Which thing a name is of: `engine:claude`, `account:<id>`, `provider:<id>` or
    /// `tool:<id>`, and what it is called.
    pub(super) async fn service_target(
        &self,
        which: Option<&str>,
    ) -> Result<(String, String), CoreError> {
        let which = which.map(str::trim).unwrap_or_default();
        if let Some(engine) = engine_named(which) {
            let target = format!("engine:{}", engine.name());
            return Ok((target, engine_name(engine).to_owned()));
        }
        let is = |name: &str| name.eq_ignore_ascii_case(which);
        let (accounts, providers, tools) = tokio::try_join!(
            self.store.accounts(),
            self.store.providers(),
            self.store.acp_tools(),
        )?;
        let account = accounts.iter().find(|one| is(&one.name));
        let found = account
            .map(|one| (format!("account:{}", one.id), one.name.clone()))
            .or_else(|| {
                let one = providers.iter().find(|one| is(&one.name))?;
                Some((format!("provider:{}", one.id), one.name.clone()))
            })
            .or_else(|| {
                let one = tools.iter().find(|one| is(&one.name))?;
                Some((format!("tool:{}", one.id), one.name.clone()))
            });
        found.ok_or_else(|| {
            let mut names: Vec<_> = ENGINES.iter().map(|(_, name)| (*name).to_owned()).collect();
            names.extend(providers.into_iter().map(|one| one.name));
            names.extend(tools.into_iter().map(|one| one.name));
            let names = names.join("; ");
            CoreError::Store(StoreError::Refused(format!("say which one: {names}")))
        })
    }

    /// What a target of the services is called.
    pub(super) async fn service_name(&self, target: &str) -> Result<String, CoreError> {
        let gone = CoreError::Invalid("there is no such one");
        let (kind, id) = target.split_once(':').ok_or(gone)?;
        if kind == "engine" {
            let name = engine_named(id).map(|engine| engine_name(engine).to_owned());
            return name.ok_or(CoreError::Invalid("there is no such one"));
        }
        let found = match kind {
            "account" => (self.store.accounts().await?.into_iter())
                .find(|one| one.id.as_str() == id)
                .map(|one| one.name),
            "provider" => (self.store.providers().await?.into_iter())
                .find(|one| one.id.as_str() == id)
                .map(|one| one.name),
            _ => (self.store.acp_tools().await?.into_iter())
                .find(|one| one.id.as_str() == id)
                .map(|one| one.name),
        };
        found.ok_or(CoreError::Invalid("there is no such one"))
    }

    /// The ids `target` switches.
    async fn ids_of(&self, target: &str) -> Result<Vec<String>, CoreError> {
        let gone = CoreError::Invalid("there is no such one");
        match target.split_once(':') {
            Some(("engine", name)) => {
                let engine = engine_named(name).ok_or(gone)?;
                let accounts = self.accounts_of(engine).await?;
                Ok(accounts.iter().map(|one| one.id.to_string()).collect())
            }
            Some((_, id)) => Ok(vec![id.to_owned()]),
            None => Err(gone),
        }
    }

    /// Whether a bot can be answered by this model now, and by what.
    async fn destination(&self, engine: Engine, model: &str, going: &[String]) -> Option<Via> {
        let via = self.store.via_of(engine, model.to_owned()).await.ok()?;
        if via.id().is_some_and(|id| going.contains(&id)) {
            return None;
        }
        let ready = match &via {
            Via::Account(account) => {
                account.key.is_some() || self.probe_account(account).await.signed_in
            }
            Via::Provider(_) => true,
            Via::Tool(tool) => tool.signed_in,
            Via::Gone | Via::Off(_) => false,
        };
        ready.then_some(via)
    }

    /// Where the bots of what is switched off go: the bot in reserve, or else the other program.
    async fn moves(self: &Arc<Self>, ids: &[String]) -> Result<Vec<Move>, CoreError> {
        let mut using: Vec<(Agent, Via)> = Vec::new();
        for agent in self.store.agents().await? {
            if agent.removed || agent.retired {
                continue;
            }
            let via = self
                .store
                .via_of(agent.profile.engine, agent.profile.model.clone())
                .await?;
            if via.id().is_some_and(|id| ids.contains(&id)) {
                using.push((agent, via));
            }
        }
        if using.is_empty() {
            return Ok(Vec::new());
        }
        let spare = self.store.limit_choices().await?.spare;
        let mut there = None;
        if let Some(Spare { engine, model }) = spare
            && let Some(via) = self.destination(engine, &model, ids).await
        {
            there = Some((engine, model, via));
        }
        let core = self.as_core();
        for (engine, _) in ENGINES {
            if there.is_some() {
                break;
            }
            let Ok(model) = core.usual_model(engine).await else {
                continue;
            };
            if let Some(via) = self.destination(engine, &model, ids).await {
                there = Some((engine, model, via));
            }
        }
        Ok(using
            .into_iter()
            .map(|(agent, via)| Move {
                id: agent.id,
                name: agent.profile.name,
                from: written(agent.profile.engine, &agent.profile.model),
                to: there
                    .as_ref()
                    .map(|(engine, model, _)| written(*engine, model)),
                from_name: via_name(&via),
                to_name: there.as_ref().map(|(.., via)| via_name(via)),
            })
            .collect())
    }

    /// The lines of the card for the bots that go elsewhere.
    pub(super) fn moved_lines(kept: Option<&Value>) -> Vec<Proposed> {
        let switching: Option<Switching> =
            kept.and_then(|kept| serde_json::from_value(kept.clone()).ok());
        let moves = switching
            .map(|switching| switching.moves)
            .unwrap_or_default();
        moves
            .into_iter()
            .map(|one| Proposed {
                setting: MOVES.to_owned(),
                name: Some(one.name),
                before: one.from_name,
                after: one.to_name.unwrap_or_default(),
                also: Vec::new(),
            })
            .collect()
    }

    pub(super) async fn service_now(
        self: &Arc<Self>,
        target: Option<&str>,
        name: Option<String>,
    ) -> Result<Current, CoreError> {
        let target = target.ok_or(CoreError::Invalid("say which one"))?;
        let ids = self.ids_of(target).await?;
        let off = self.store.turned_off().await?;
        let on: Vec<String> = ids.into_iter().filter(|id| !off.contains(id)).collect();
        let engine = target.strip_prefix("engine:").and_then(engine_named);
        let chosen = match engine {
            Some(engine) => Some(self.store.chosen_account(engine).await?.id),
            None => None,
        };
        let moves = self.moves(&on).await?;
        Ok(Current {
            value: switched(!on.is_empty()).to_owned(),
            name,
            kept: Some(json!(Switching {
                ids: on,
                chosen,
                moves,
            })),
        })
    }

    async fn change_bot(self: &Arc<Self>, id: &AgentId, model: &str) -> Result<(), CoreError> {
        let mut profile = self.store.agent(id.clone()).await?.profile;
        (profile.engine, profile.model) = read_model(model)?;
        self.as_core().update_agent(id.clone(), profile).await
    }

    /// Switches off, moving the bots that use it, or on. `kept` is what a change took, to give
    /// it all back.
    pub(super) async fn set_service(
        self: &Arc<Self>,
        target: Option<&str>,
        value: &str,
        kept: Option<&Value>,
    ) -> Result<(), CoreError> {
        let target = target.ok_or(CoreError::Invalid("say which one"))?;
        let ids = self.ids_of(target).await?;
        let kept: Option<Switching> =
            kept.and_then(|kept| serde_json::from_value(kept.clone()).ok());
        if value == ON {
            let Some(kept) = kept else {
                self.store.switch_off(ids, false).await?;
                return self.told_services().await;
            };
            self.store.switch_off(kept.ids, false).await?;
            if let Some(chosen) = kept.chosen {
                self.choose(chosen).await?;
            }
            // A bot changed since keeps what it was given.
            for one in kept.moves {
                let profile = self.store.agent(one.id.clone()).await?.profile;
                if Some(written(profile.engine, &profile.model)) == one.to {
                    self.change_bot(&one.id, &one.from).await?;
                }
            }
            return self.told_services().await;
        }
        let off = self.store.turned_off().await?;
        let on: Vec<String> = ids.into_iter().filter(|id| !off.contains(id)).collect();
        let moves = self.moves(&on).await?;
        self.store.switch_off(on.clone(), true).await?;
        // Another account of the same program takes over from the one switched off.
        if let Some(engine) = target.strip_prefix("account:") {
            self.hand_over(
                engine
                    .parse()
                    .map_err(|_| CoreError::Invalid("no such one"))?,
            )
            .await?;
        }
        for one in moves {
            if let Some(to) = one.to {
                self.change_bot(&one.id, &to).await?;
            }
        }
        for id in on {
            self.engines.discard_service(&id).await;
        }
        self.told_services().await
    }

    async fn hand_over(&self, id: AccountId) -> Result<(), CoreError> {
        let engine = self.engine_of(&id).await?;
        if self.store.chosen_account(engine).await?.id != id {
            return Ok(());
        }
        let off = self.store.turned_off().await?;
        let accounts = self.accounts_of(engine).await?;
        if let Some(other) = accounts.iter().find(|one| !off.contains(one.id.as_str())) {
            // Choosing switches it on, which it is already.
            self.choose(other.id.clone()).await?;
        }
        Ok(())
    }

    async fn told_services(&self) -> Result<(), CoreError> {
        self.wake.notify_one();
        self.tell(crate::Event::Workspace);
        Ok(())
    }

    /// The name of the account in use of a program.
    pub(super) async fn account_in_use(&self, target: Option<&str>) -> Result<Current, CoreError> {
        let engine = target
            .and_then(engine_named)
            .ok_or(CoreError::Invalid("say which one: Claude or Codex"))?;
        let account = self.store.chosen_account(engine).await?;
        Ok(Current {
            value: via_name(&Via::Account(account)),
            name: Some(engine_name(engine).to_owned()),
            kept: None,
        })
    }

    /// The account of this name, as the value kept of which is in use.
    pub(super) async fn account_named(
        &self,
        target: Option<&str>,
        name: &str,
    ) -> Result<(AccountId, String), CoreError> {
        let engine = target
            .and_then(engine_named)
            .ok_or(CoreError::Invalid("say which one: Claude or Codex"))?;
        let accounts = self.accounts_of(engine).await?;
        let found = accounts.into_iter().find_map(|account| {
            let called = via_name(&Via::Account(account.clone()));
            called
                .eq_ignore_ascii_case(name.trim())
                .then_some((account.id, called))
        });
        found.ok_or(CoreError::Invalid("there is no account by that name"))
    }

    pub(super) async fn spending_now(&self, setting: Setting) -> Result<Current, CoreError> {
        let value = match setting {
            Setting::LimitMonth => amount_now(self.store.spending(now(), None).await?.limit_usd),
            Setting::LimitDay => amount_now(self.store.limit_choices().await?.day_usd),
            Setting::KeptPart => self.store.limit_choices().await?.kept_percent.to_string(),
            _ => self.store.limit_choices().await?.spare.map_or_else(
                || OFF.to_owned(),
                |spare| written(spare.engine, &spare.model),
            ),
        };
        Ok(Current {
            value,
            name: None,
            kept: None,
        })
    }

    pub(super) async fn set_spending(
        self: &Arc<Self>,
        setting: Setting,
        value: &str,
    ) -> Result<(), CoreError> {
        let core = self.as_core();
        match setting {
            Setting::LimitMonth => core.set_limit(value.parse().ok()).await,
            Setting::LimitDay => core.set_day_limit(value.parse().ok()).await,
            Setting::KeptPart => {
                let percent = value
                    .parse()
                    .map_err(|_| CoreError::Invalid("say a percent"))?;
                core.set_kept_percent(percent).await
            }
            _ if value == OFF => core.set_spare(None).await,
            _ => {
                let (engine, model) = read_model(value)?;
                core.set_spare(Some(Spare { engine, model })).await
            }
        }
    }

    /// What may be left without by each program, for the tool that finds.
    pub(super) async fn told_services_now(&self) -> Result<String, CoreError> {
        let off: HashSet<String> = self.store.turned_off().await?;
        let (accounts, providers, tools) = tokio::try_join!(
            self.store.accounts(),
            self.store.providers(),
            self.store.acp_tools(),
        )?;
        let mut told = Vec::new();
        for (engine, name) in ENGINES {
            let any = accounts
                .iter()
                .any(|one| one.engine == engine && !off.contains(one.id.as_str()));
            told.push(format!("{name}: {}", switched(any)));
        }
        for account in &accounts {
            if !account.name.is_empty() {
                let in_use = if account.chosen { ", in use" } else { "" };
                told.push(format!(
                    "account {}: {}{in_use}",
                    account.name,
                    switched(!off.contains(account.id.as_str()))
                ));
            }
        }
        let services = providers
            .iter()
            .map(|one| (&one.name, one.id.to_string()))
            .chain(tools.iter().map(|one| (&one.name, one.id.to_string())));
        for (name, id) in services {
            told.push(format!("{name}: {}", switched(!off.contains(&id))));
        }
        Ok(told.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn amounts_are_in_dollars_and_written_one_way() -> Result<()> {
        assert_eq!(wanted_amount("US$ 100")?, "100");
        assert_eq!(wanted_amount("$12,50")?, "12.5");
        assert_eq!(wanted_amount("OFF")?, "off");
        assert!(wanted_amount("R$ 100").is_err());
        assert!(wanted_amount("-1").is_err());
        Ok(())
    }
}
