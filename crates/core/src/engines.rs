mod keys;

use std::{
    path::{Path, PathBuf},
    sync::{self, Arc},
    time::Duration,
};

use anarchy_engine::{
    ClaudePool, Conversation, EngineError, EngineEvent, TokenUsage, TurnOutcome, TurnStatus,
    claude::ClaudeOptions,
    codex::{CodexOptions, CodexServer},
};
use anarchy_store::{Engine, StartedTurn};
use tokio::{
    sync::Mutex,
    time::{Instant, sleep_until, timeout_at},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::prompt;

/// How long an engine has to stop by itself. After that, it is dropped.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// Enough to understand a project. Anything that changes it waits for the approvals to exist.
const CLAUDE_TOOLS: [&str; 3] = ["Read", "Glob", "Grep"];

/// Where the command line tools are.
#[derive(Debug, Clone)]
pub struct Programs {
    pub claude: PathBuf,
    pub codex: PathBuf,
}

/// The engines, with whatever they keep alive between turns.
#[derive(Debug)]
pub(crate) struct Engines {
    pub(crate) programs: Programs,
    keys: sync::Mutex<keys::Keys>,
    claude: ClaudePool,
    codex: Mutex<Option<Arc<CodexServer>>>,
}

pub(crate) struct Answer {
    pub(crate) outcome: TurnOutcome,
    /// Absent when nothing reached the engine.
    pub(crate) session: Option<String>,
}

impl Engines {
    pub(crate) fn new(programs: Programs) -> Self {
        Self {
            programs,
            keys: sync::Mutex::default(),
            claude: ClaudePool::default(),
            codex: Mutex::default(),
        }
    }

    /// Ends the processes nobody has used for a while.
    pub(crate) fn tidy(&self) {
        self.claude.evict_idle();
    }

    /// Runs one turn, giving each piece of the answer to `say`.
    pub(crate) async fn answer(
        &self,
        turn: &StartedTurn,
        session: Option<&str>,
        files: &Path,
        prompt: &str,
        stop: &CancellationToken,
        say: impl FnMut(String) + Send,
    ) -> Result<Answer, EngineError> {
        if stop.is_cancelled() {
            return Ok(Answer {
                outcome: stopped(),
                session: None,
            });
        }
        let profile = &turn.agent.profile;
        let instructions = prompt::instructions(profile);
        match profile.engine {
            Engine::Claude => {
                let known = session.and_then(|session| Uuid::parse_str(session).ok());
                let session_id = known.unwrap_or_else(Uuid::new_v4);
                // Given from the start, so that a first attachment restarts no process. Made
                // right here: handing one system call to another thread costs more than it does,
                // and the first word waits for it.
                std::fs::create_dir_all(files).map_err(|source| EngineError::Spawn {
                    program: self.programs.claude.display().to_string(),
                    source,
                })?;
                let mut conversation = self.claude.checkout(ClaudeOptions {
                    launch: self.claude_launch(&turn.folder),
                    model: profile.model.clone(),
                    system_prompt: instructions,
                    tools: CLAUDE_TOOLS.map(str::to_owned).into(),
                    read_also: vec![files.to_owned()],
                    session_id,
                    resume: known.is_some(),
                })?;
                let outcome = run(&mut conversation, prompt, stop, say).await?;
                // After a failure the next turn may not continue this session.
                if !matches!(outcome.status, TurnStatus::Failed(_)) {
                    self.claude.checkin(conversation);
                }
                Ok(Answer {
                    outcome,
                    session: Some(session_id.to_string()),
                })
            }
            Engine::Codex => {
                let options = CodexOptions {
                    model: Some(profile.model.clone()),
                    instructions: Some(instructions),
                    resume: session.map(str::to_owned),
                };
                let server = self.codex().await?;
                let mut conversation = server.open(turn.folder.as_ref(), &options).await?;
                let outcome = run(&mut conversation, prompt, stop, say).await?;
                Ok(Answer {
                    outcome,
                    session: Some(conversation.thread_id().to_owned()),
                })
            }
        }
    }

    /// The Codex process, started when first needed and again if it ended.
    pub(crate) async fn codex(&self) -> Result<Arc<CodexServer>, EngineError> {
        // Held while it starts, so that two turns never start two of them.
        let mut current = self.codex.lock().await;
        if let Some(server) = current.as_ref()
            && server.is_running()
        {
            return Ok(Arc::clone(server));
        }
        let server = Arc::new(self.start_codex().await?);
        *current = Some(Arc::clone(&server));
        Ok(server)
    }
}

fn stopped() -> TurnOutcome {
    TurnOutcome {
        status: TurnStatus::Interrupted,
        usage: TokenUsage::default(),
        cost_usd: None,
    }
}

async fn run(
    conversation: &mut impl Conversation,
    prompt: &str,
    stop: &CancellationToken,
    mut say: impl FnMut(String) + Send,
) -> Result<TurnOutcome, EngineError> {
    conversation.send(prompt).await?;
    let interrupt = conversation.interrupt_handle();
    let mut deadline = None;
    loop {
        let event = tokio::select! {
            () = stop.cancelled(), if deadline.is_none() => {
                let limit = Instant::now() + STOP_GRACE;
                deadline = Some(limit);
                // Whether it worked shows in the events that follow, or in their absence.
                let _ = timeout_at(limit, interrupt.interrupt()).await;
                continue;
            }
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                return Ok(stopped());
            }
            event = conversation.next_event() => event,
        };
        match event {
            Ok(EngineEvent::Text(text)) => say(text),
            Ok(EngineEvent::Done(outcome)) => return Ok(outcome),
            Ok(_) => {}
            // The person wanted it to stop, and it did.
            Err(_) if deadline.is_some() => return Ok(stopped()),
            Err(error) => return Err(error),
        }
    }
}
