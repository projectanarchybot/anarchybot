//! Making a bot and changing what it is, by the functions the screen calls. A power is never
//! raised here: a new one asks before it acts, and only tools are taken away.

use std::sync::Arc;

use anarchy_store::{AgentId, Autonomy, Engine, PersonId, Profile, Proposed, Tools};
use serde_json::Value;

use super::{Of, Setting, apply::Current};
use crate::{CoreError, Inner, effort::is_known, models::CLAUDE_MODELS};

/// The setting of the line that says what a bot to be made is for.
const DOES: &str = "bot_does";
/// The value of a bot that is not there.
const GONE: &str = "removed";
const UNUSABLE: CoreError = CoreError::Invalid("there is no model by that name");

/// The tools a bot may be left without by talking, by the names `which` writes them with.
pub(super) const TOOLS: [&str; 6] = ["files", "commands", "web", "browser", "calendar", "mail"];

fn tool_of<'a>(tools: &'a mut Tools, name: &str) -> Option<&'a mut bool> {
    match name {
        "files" => Some(&mut tools.files),
        "commands" => Some(&mut tools.commands),
        "web" => Some(&mut tools.web),
        "browser" => Some(&mut tools.browser),
        "calendar" => Some(&mut tools.calendar),
        "mail" => Some(&mut tools.mail),
        _ => None,
    }
}

/// What a routine without a model of its own is said to be of.
pub(super) const THE_BOTS: &str = "bot";

/// `engine:model`, as a value of a model is written.
pub(super) fn written(engine: Engine, model: &str) -> String {
    format!("{}:{model}", engine.name())
}

pub(super) fn read_model(value: &str) -> Result<(Engine, String), CoreError> {
    let (engine, model) = value.split_once(':').ok_or(UNUSABLE)?;
    let engine = match engine {
        "claude" => Engine::Claude,
        "codex" => Engine::Codex,
        _ => return Err(UNUSABLE),
    };
    Ok((engine, model.to_owned()))
}

/// `<bot>/<tool>`, as a change keeps which tool of which bot it was of.
fn bot_and_tool(target: Option<&str>) -> Result<(AgentId, &str), CoreError> {
    let found = target.and_then(|target| {
        let (bot, tool) = target.split_once('/')?;
        Some((bot.parse().ok()?, tool))
    });
    found.ok_or(CoreError::Invalid("say which one"))
}

pub(super) fn id_of_bot(target: Option<&str>) -> Result<AgentId, CoreError> {
    target
        .and_then(|target| target.parse().ok())
        .ok_or(CoreError::Invalid("say which bot, by its name"))
}

/// What a bot to be made is for, as a line of the card: it works by it from its first answer.
pub(super) fn does_line(what_for: Option<&Value>) -> Option<Proposed> {
    let what_for = what_for.and_then(Value::as_str)?;
    Some(Proposed {
        setting: DOES.to_owned(),
        name: None,
        before: String::new(),
        after: what_for.to_owned(),
        also: Vec::new(),
    })
}

/// What is said for the level of the model, when a bot keeps none.
pub(super) const NO_LEVEL: &str = "default";

impl Inner {
    /// The model a value asked for is of, as `engine:model`.
    pub(super) async fn model_asked(&self, asked: &str) -> Result<String, CoreError> {
        let lower = asked.to_lowercase();
        let lower = lower.as_str();
        if let Ok((engine, model)) = read_model(lower) {
            return Ok(written(engine, &model));
        }
        if CLAUDE_MODELS.contains(&lower) {
            return Ok(written(Engine::Claude, lower));
        }
        // What the tools told of, by the name they are kept by or the one they are shown by.
        for engine in [Engine::Claude, Engine::Codex] {
            let offers = self.engines.catalog.offers(engine);
            let found = offers
                .iter()
                .find(|one| one.id.to_lowercase() == lower || one.name.to_lowercase() == lower);
            if let Some(model) = found {
                return Ok(written(engine, &model.id));
            }
        }
        // The name of a service, then one of its models, or a model only one of them has.
        let providers = self.store.providers().await?;
        let mut found = providers.iter().flat_map(|provider| {
            let after = lower
                .strip_prefix(&provider.name.to_lowercase())
                .map(str::trim);
            provider
                .models
                .iter()
                .filter(move |model| {
                    let model = model.to_lowercase();
                    after.is_some_and(|after| after == model) || model == lower
                })
                .map(move |model| format!("@{}:{model}", provider.id))
        });
        match (found.next(), found.next()) {
            (Some(model), None) => Ok(written(Engine::Codex, &model)),
            _ => Err(UNUSABLE),
        }
    }

    pub(super) async fn profile_of(&self, id: AgentId) -> Result<Profile, CoreError> {
        Ok(self.store.agent(id).await?.profile)
    }

    /// A level or a way of working asked for a bot, by its name.
    pub(super) async fn effort_asked(
        &self,
        target: Option<&str>,
        asked: &str,
    ) -> Result<String, CoreError> {
        if asked == NO_LEVEL || is_known(asked) {
            return Ok(asked.to_owned());
        }
        // One a tool added later, for a bot whose model takes it.
        let profile = self.profile_of(id_of_bot(target)?).await?;
        let offer = self.engines.catalog.offer(profile.engine, &profile.model);
        offer
            .filter(|offer| offer.efforts.iter().any(|one| one == asked))
            .map(|_| asked.to_owned())
            .ok_or(CoreError::Invalid("it does not take this value"))
    }

    /// What a setting of a bot is now.
    pub(super) async fn bot_now(
        &self,
        setting: Setting,
        target: Option<&str>,
    ) -> Result<Current, CoreError> {
        if setting == Setting::BotTools {
            let (id, tool) = bot_and_tool(target)?;
            let mut profile = self.profile_of(id).await?;
            let on = tool_of(&mut profile.tools, tool).is_some_and(|on| *on);
            return Ok(Current {
                value: super::apply::switched(on).to_owned(),
                name: Some(format!("{}/{tool}", profile.name)),
                kept: None,
            });
        }
        let id = id_of_bot(target)?;
        if setting == Setting::NewBot {
            let agents = self.store.agents().await?;
            let found = agents.into_iter().find(|one| one.id == id && !one.removed);
            return Ok(Current {
                value: found.map_or_else(|| GONE.to_owned(), |one| one.profile.name),
                name: None,
                kept: None,
            });
        }
        let profile = self.profile_of(id).await?;
        let value = match setting {
            Setting::BotName => profile.name.clone(),
            Setting::BotModel => written(profile.engine, &profile.model),
            _ => profile.effort.unwrap_or_else(|| NO_LEVEL.to_owned()),
        };
        Ok(Current {
            value,
            name: Some(profile.name),
            kept: None,
        })
    }

    /// Makes or changes a bot. For a new one, `value` is its name, and empty takes it away again.
    pub(super) async fn set_bot(
        self: &Arc<Self>,
        of: &Of,
        setting: Setting,
        target: Option<&str>,
        value: &str,
        kept: Option<&Value>,
    ) -> Result<(), CoreError> {
        let core = self.as_core();
        if setting == Setting::NewBot {
            let id = id_of_bot(target)?;
            if value.is_empty() {
                core.remove_agent(id, of.person.clone()).await?;
                return Ok(());
            }
            let what_for = kept.and_then(Value::as_str).unwrap_or_default();
            let (engine, model) = core.new_bot_engine().await?;
            let mut profile = Profile::new(value, engine, &model);
            what_for.clone_into(&mut profile.role);
            profile.autonomy = Autonomy::Ask;
            // Only what reads and writes files of its own: the rest is given on the screen.
            profile.tools.commands = false;
            let owner = (!of.person.is_owner()).then(|| of.person.clone());
            core.create_agent(id, profile, owner).await?;
            return Ok(());
        }
        let (id, tool) = match setting {
            Setting::BotTools => {
                let (id, tool) = bot_and_tool(target)?;
                (id, Some(tool))
            }
            _ => (id_of_bot(target)?, None),
        };
        let mut profile = self.profile_of(id.clone()).await?;
        match setting {
            Setting::BotName => value.clone_into(&mut profile.name),
            Setting::BotModel => (profile.engine, profile.model) = read_model(value)?,
            Setting::BotEffort => {
                profile.effort = (value != NO_LEVEL).then(|| value.to_owned());
            }
            _ => {
                if let Some(on) = tool.and_then(|tool| tool_of(&mut profile.tools, tool)) {
                    *on = value == "on";
                }
            }
        }
        core.update_agent(id, profile).await
    }

    /// The bot named, which `person` may change.
    pub(super) async fn bot_to_change(
        &self,
        person: &PersonId,
        which: Option<&str>,
    ) -> Result<AgentId, CoreError> {
        let which = which.ok_or(CoreError::Invalid("say which bot, by its name"))?;
        let id = self.bot_named(person, which).await?;
        let limits = self.store.bot_limits(Some(person.clone())).await?;
        if limits.use_only.contains(&id) {
            return Err(CoreError::Invalid("this bot is not yours to change"));
        }
        Ok(id)
    }
}
