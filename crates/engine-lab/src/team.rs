//! A real core at work with the fake tool, on a database and a project folder of its own.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use anarchy_core::{Core, Event, Programs, Request, Settings, Vault};
use anarchy_store::{
    AgentId, Color, ConversationId, Engine, FactSubject, Learned, MessageId, NewNote, PersonId,
    Profile, ProjectId, Shape, Store,
};
use anyhow::{Context, Result};
use tempfile::TempDir;
use tokio::{sync::broadcast::Receiver, time::timeout};

/// An event that takes longer than this is not coming.
const PATIENCE: Duration = Duration::from_secs(10);
const DATABASE: &str = "team.db";
/// More memory than any machine has left.
const SCARCE: u64 = u64::MAX;

#[derive(Debug)]
pub struct Team {
    pub core: Core,
    pub project_id: ProjectId,
    settings: Settings,
    folder: TempDir,
}

impl Team {
    /// Both engines run `program`.
    ///
    /// # Errors
    ///
    /// Fails when the folders or the database cannot be made.
    pub async fn start(program: &Path, turns_at_once: usize) -> Result<Self> {
        Self::start_with(program, turns_at_once, |_| {}).await
    }

    /// [`Team::start`] with other times than the product works with.
    ///
    /// # Errors
    ///
    /// Fails when the folders or the database cannot be made.
    pub async fn start_with(
        program: &Path,
        turns_at_once: usize,
        adjust: impl FnOnce(&mut Settings),
    ) -> Result<Self> {
        let folder = tempfile::tempdir()?;
        std::fs::create_dir(project_folder(&folder))?;
        let programs = Programs {
            claude: program.to_owned(),
            codex: program.to_owned(),
        };
        let data = folder.path().to_owned();
        let mut settings = Settings::new(programs, data, turns_at_once);
        // Nothing starts before it is asked for unless a test wants it to.
        settings.ahead.to_spare = Arc::new(AtomicU64::new(SCARCE));
        adjust(&mut settings);
        let core = core(&folder, settings.clone()).await?;
        let path = project_folder(&folder);
        let path = path.to_str().context("the folder has no name in UTF-8")?;
        let project_id = core.add_project(path).await?.id;
        Ok(Self {
            core,
            project_id,
            settings,
            folder,
        })
    }

    /// Has the team see memory to spare, or none.
    pub fn memory_to_spare(&self, there_is: bool) {
        let to_spare = if there_is { 0 } else { SCARCE };
        self.settings
            .ahead
            .to_spare
            .store(to_spare, Ordering::Relaxed);
    }

    /// The database of the team.
    #[must_use]
    pub fn database(&self) -> PathBuf {
        self.folder.path().join(DATABASE)
    }

    /// Where the agents work.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        project_folder(&self.folder)
    }

    /// Shuts the core down and starts another on the same database.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be opened again.
    pub async fn restart(self) -> Result<Self> {
        self.restart_with(|_| {}).await
    }

    /// [`Team::restart`] with other settings.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be opened again.
    pub async fn restart_with(mut self, adjust: impl FnOnce(&mut Settings)) -> Result<Self> {
        adjust(&mut self.settings);
        self.core.shutdown().await;
        let core = core(&self.folder, self.settings.clone()).await?;
        Ok(Self { core, ..self })
    }

    /// Stops the core, has `seed` write straight into the database, which only one server holds
    /// at a time, and starts another on it.
    ///
    /// # Errors
    ///
    /// Fails when `seed` does, or the database cannot be opened.
    pub async fn seeded(self, seed: impl AsyncFnOnce(&Store) -> Result<()>) -> Result<Self> {
        let database = self.database();
        self.core.shutdown().await;
        let store = Store::open(&database)?;
        seed(&store).await?;
        store.close();
        let core = core(&self.folder, self.settings.clone()).await?;
        Ok(Self { core, ..self })
    }

    /// # Errors
    ///
    /// Fails when the core refuses the agent.
    pub async fn agent(&self, name: &str, engine: Engine) -> Result<AgentId> {
        self.agent_with(name, engine, |_| {}).await
    }

    /// [`Team::agent`] with another profile.
    ///
    /// # Errors
    ///
    /// Fails when the core refuses the agent.
    pub async fn agent_with(
        &self,
        name: &str,
        engine: Engine,
        adjust: impl FnOnce(&mut Profile),
    ) -> Result<AgentId> {
        let mut profile = Profile {
            role: "Revisa".to_owned(),
            shape: Shape::Leaf,
            color: Color::Green,
            ..Profile::new(name, engine, "fake")
        };
        adjust(&mut profile);
        let id = AgentId::random();
        self.core.create_agent(id.clone(), profile, None).await?;
        Ok(id)
    }

    /// Starts a conversation of these agents with a first message.
    ///
    /// # Errors
    ///
    /// Fails when the core refuses it.
    pub async fn converse(&self, agent_ids: &[&AgentId], text: &str) -> Result<ConversationId> {
        let id = ConversationId::random();
        let agent_ids = agent_ids.iter().copied().cloned().collect();
        self.core
            .create_conversation(
                id.clone(),
                self.project_id.clone(),
                agent_ids,
                request(text),
            )
            .await?;
        Ok(id)
    }

    /// # Errors
    ///
    /// Fails when the core refuses the message.
    pub async fn send(&self, id: &ConversationId, text: &str) -> Result<()> {
        Ok(self.core.send(id.clone(), request(text)).await?)
    }
}

/// Something to send, with an id of its own.
#[must_use]
pub fn request(text: &str) -> Request {
    Request {
        id: MessageId::random(),
        text: text.to_owned(),
        by: None,
        quotes: Vec::new(),
        uses: Vec::new(),
    }
}

/// Every event up to the first one that is `last`, that one included.
///
/// # Errors
///
/// Fails when it does not come in time, or when events were lost.
pub async fn events_until(
    events: &mut Receiver<Event>,
    mut last: impl FnMut(&Event) -> bool,
) -> Result<Vec<Event>> {
    let mut told = Vec::new();
    loop {
        let event = timeout(PATIENCE, events.recv())
            .await
            .with_context(|| format!("waited in vain after {told:?}"))??;
        let is_last = last(&event);
        told.push(event);
        if is_last {
            return Ok(told);
        }
    }
}

fn project_folder(folder: &TempDir) -> PathBuf {
    folder.path().join("project")
}

async fn core(folder: &TempDir, settings: Settings) -> Result<Core> {
    let store = Store::open(&folder.path().join(DATABASE))?;
    let vault = Vault::open(&folder.path().join("vault.key"))?;
    let (core, _) = Core::start_watched(store, settings, Some(vault)).await?;
    Ok(core)
}

/// Keeps what a person told a bot, however little room the bot has for it. `at` orders it among
/// the others.
///
/// # Errors
///
/// Fails when the database does not take it.
pub async fn keep_note(
    store: &Store,
    project_id: &ProjectId,
    agent: &AgentId,
    from: &ConversationId,
    person: &PersonId,
    text: &str,
    at: i64,
) -> Result<()> {
    let note = NewNote {
        agent_id: agent.clone(),
        owner: Some(person.clone()),
        text: text.to_owned(),
        subject: FactSubject::Other,
        origin: Learned::Told,
        until: None,
    };
    store
        .propose_note(project_id.clone(), from.clone(), note, true, at)
        .await?;
    Ok(())
}
