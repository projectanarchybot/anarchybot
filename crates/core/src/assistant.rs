//! The bots made without asking about engines, and how each person has the program.

use anarchy_store::{
    AgentId, Autonomy, Color, Conversation, ConversationId, DEEPEST, Engine, Home, MessageId, Mode,
    PersonId, Persona, Profile, ProjectId, Shape, Teamwork, Tools, Via, Voice,
};
use anarchy_tools::text::is_hidden;
use serde::Deserialize;

use crate::{
    Core, CoreError, Event, LONGEST_NAME, READY_BOTS, ReadyBot, checked, forges,
    models::CLAUDE_MODELS, now, title,
};

const LONGEST_REMEMBER: usize = 4_000;
const LONGEST_GREETING: usize = 2_000;

/// A bot made without asking about engines, models or folders.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewBot {
    pub agent_id: AgentId,
    /// Which of the ready ones it is. Absent for one the person described.
    pub ready: Option<String>,
    pub name: String,
    pub role: String,
    pub instructions: String,
    pub shape: Shape,
    pub color: Color,
}

/// The first bot of a person, made with the conversation where it greets them.
#[derive(Debug, Clone)]
pub struct NewAssistant {
    pub bot: NewBot,
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    /// Where the first conversation is.
    /// Absent on a new server, which gets one in the folder of the bots.
    pub project_id: Option<ProjectId>,
    /// What the bot says first, written by the screen in the person's language.
    pub greeting: String,
}

impl Core {
    /// Of everyone who chose something.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn modes(&self) -> Result<Vec<Mode>, CoreError> {
        Ok(self.inner.store.modes().await?)
    }

    /// What the assistant of a person was told about them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn persona(&self, person_id: PersonId) -> Result<Persona, CoreError> {
        Ok(self.inner.store.persona(person_id).await?)
    }

    /// The first screen of a person in a project.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn home(
        &self,
        project_id: ProjectId,
        person_id: PersonId,
    ) -> Result<Home, CoreError> {
        let home = self.inner.store.home(project_id, person_id.clone());
        let (home, away) = tokio::try_join!(
            async { Ok::<_, CoreError>(home.await?) },
            self.inner.away_of(person_id.clone()),
        )?;
        let first_steps = self.first_steps(person_id.clone()).await?;
        self.inner
            .offers_at_home(
                person_id,
                Home {
                    away,
                    first_steps,
                    ..home
                },
            )
            .await
    }

    /// Shows a person everything the program has, or the simple screens.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_advanced(&self, person_id: PersonId, advanced: bool) -> Result<(), CoreError> {
        self.inner.store.set_advanced(person_id, advanced).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// Takes effect in the assistant's next turn.
    ///
    /// # Errors
    ///
    /// Fails when a field is not valid.
    pub async fn set_persona(
        &self,
        person_id: PersonId,
        persona: Persona,
    ) -> Result<(), CoreError> {
        let persona = checked_persona(persona)?;
        self.inner
            .store
            .set_persona(person_id, None, persona)
            .await?;
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// Makes the first bot of a person, and the conversation where it greets them. Asking again
    /// for the same one, after a lost answer, is harmless.
    ///
    /// # Errors
    ///
    /// Fails when the person already has another assistant, no account is connected, or what was
    /// chosen is not valid.
    pub async fn start_assistant(
        &self,
        person_id: PersonId,
        new: NewAssistant,
    ) -> Result<(), CoreError> {
        let agent_id = new.bot.agent_id.clone();
        let modes = self.inner.store.modes().await?;
        let kept = modes
            .into_iter()
            .find(|mode| mode.person_id == person_id)
            .and_then(|mode| mode.assistant_id);
        if kept.is_some_and(|kept| kept != agent_id) {
            return Err(CoreError::Invalid("there already is an assistant"));
        }
        if new.greeting.trim().is_empty() || new.greeting.chars().count() > LONGEST_GREETING {
            return Err(CoreError::Invalid("the message is empty or too long"));
        }
        let mut profile = self.described(&new.bot).await?;
        profile.tools.calendar = true;
        profile.tools.mail = true;
        let profile = checked(profile).await?;
        let store = &self.inner.store;
        store
            .create_agent(agent_id.clone(), profile, Some(person_id.clone()), now())
            .await?;
        let project_id = match new.project_id {
            Some(id) => id,
            None => self.open_project(&self.bots_folder().await?).await?,
        };
        let conversation = Conversation {
            id: new.conversation_id,
            project_id,
            title: title(&new.greeting),
            agent_ids: vec![agent_id],
        };
        store
            .open_with_greeting(
                person_id.clone(),
                conversation,
                new.message_id,
                new.greeting,
                now(),
            )
            .await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// Makes a bot that helps. Asking again for the same one is harmless.
    ///
    /// # Errors
    ///
    /// Fails when no account is connected or what was chosen is not valid.
    pub async fn add_bot(&self, owner: PersonId, new: NewBot) -> Result<(), CoreError> {
        let mut profile = self.described(&new).await?;
        profile.team = Teamwork::default();
        let ready = ready_of(&new);
        profile.tools.calendar = ready.is_some_and(|one| one.calendar);
        profile.tools.mail = ready.is_some_and(|one| one.key == "mail");
        let profile = checked(profile).await?;
        self.inner
            .store
            .create_agent(new.agent_id, profile, Some(owner), now())
            .await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// A bot as it was described, reaching the internet as its job needs.
    async fn described(&self, new: &NewBot) -> Result<Profile, CoreError> {
        let mut profile = self
            .assistant_profile(new.name.clone(), new.shape, new.color)
            .await?;
        profile.role.clone_from(&new.role);
        profile.instructions.clone_from(&new.instructions);
        let ready = ready_of(new);
        profile.tools.browser = ready.is_some_and(|one| one.browser);
        profile.tools.web = ready.is_none_or(|one| one.web);
        Ok(profile)
    }

    /// What the person chose for new bots, or else the engine with an account and its usual
    /// model; the folder of the bots, and the person asked before anything that cannot be taken
    /// back.
    pub(crate) async fn assistant_profile(
        &self,
        name: String,
        shape: Shape,
        color: Color,
    ) -> Result<Profile, CoreError> {
        let (engine, model) = self.new_bot_engine().await?;
        let folder = self.bots_folder().await?;
        checked(Profile {
            name,
            role: String::new(),
            instructions: String::new(),
            engine,
            model,
            folder: Some(folder),
            shape,
            color,
            autonomy: Autonomy::Ask,
            tools: Tools {
                web: true,
                ..Tools::default()
            },
            limit_usd: None,
            team: Teamwork {
                delegates: true,
                depth: DEEPEST,
                ..Teamwork::default()
            },
            effort: None,
            voice: Voice::default(),
        })
        .await
    }

    pub(crate) async fn new_bot_engine(&self) -> Result<(Engine, String), CoreError> {
        if let Some((engine, model)) = self.inner.store.new_bot().await? {
            let usable = match self.inner.store.via_of(engine, model.clone()).await? {
                Via::Account(_) => self.connected_engine().await.ok() == Some(engine),
                Via::Provider(_) => true,
                Via::Tool(tool) => tool.signed_in,
                Via::Gone | Via::Off(_) => false,
            };
            if usable {
                return Ok((engine, model));
            }
        }
        let engine = self.connected_engine().await?;
        Ok((engine, self.usual_model(engine).await?))
    }

    /// The model a program answers with when none was chosen.
    pub(crate) async fn usual_model(&self, engine: Engine) -> Result<String, CoreError> {
        match engine {
            Engine::Claude => Ok(CLAUDE_MODELS[0].to_owned()),
            Engine::Codex => {
                if self.models().codex.is_empty() {
                    self.inner.learn_models(Engine::Codex).await;
                }
                let models = self.models().codex;
                models.into_iter().next().ok_or(CoreError::Unanswered)
            }
            Engine::Acp => Err(CoreError::Invalid("this model names no tool")),
        }
    }

    async fn connected_engine(&self) -> Result<Engine, CoreError> {
        let statuses = self.account_statuses(false).await?;
        let off = self.inner.store.turned_off().await?;
        let connected = |engine| {
            statuses.iter().any(|status| {
                status.account.engine == engine
                    && status.account.chosen
                    && !off.contains(status.account.id.as_str())
                    && (status.signed_in || status.account.key.is_some())
            })
        };
        [Engine::Claude, Engine::Codex]
            .into_iter()
            .find(|&engine| connected(engine))
            .ok_or(CoreError::NotSignedIn)
    }
}

/// The ready bot one was made from, when it was.
fn ready_of(new: &NewBot) -> Option<&'static ReadyBot> {
    let key = new.ready.as_deref()?;
    READY_BOTS.iter().find(|one| one.key == key)
}

/// What a bot is told to call a person, or nothing.
pub(crate) fn checked_calls_me(name: &str) -> Result<String, CoreError> {
    let name = name.trim();
    if name.chars().count() > LONGEST_NAME
        || name.contains(forges)
        || name.contains(char::is_control)
        || name.contains(is_hidden)
    {
        return Err(CoreError::Invalid("this name cannot be used"));
    }
    Ok(name.to_owned())
}

/// The fields go into what the engine is told: none may pass for another part of it.
fn checked_persona(mut persona: Persona) -> Result<Persona, CoreError> {
    persona.calls_me = checked_calls_me(&persona.calls_me)?;
    persona.remember = persona.remember.trim().to_owned();
    if persona.remember.chars().count() > LONGEST_REMEMBER {
        return Err(CoreError::Invalid("the description is too long"));
    }
    persona.subjects.sort_unstable();
    persona.subjects.dedup();
    Ok(persona)
}
