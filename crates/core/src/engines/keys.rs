//! The API keys, given to the tools only in what they are started with.

use std::sync::{MutexGuard, PoisonError};

use anarchy_engine::{
    EngineError, Launch,
    codex::{CodexServer, private_home},
};
use anarchy_store::Engine;

use super::Engines;
use crate::vault::Secret;

/// The variable Claude Code takes a key from.
const CLAUDE_KEY: &str = "ANTHROPIC_API_KEY";

#[derive(Debug, Default)]
pub(super) struct Keys {
    claude: Option<Secret>,
    codex: Option<Secret>,
}

impl Engines {
    /// Takes effect in the next turn: the processes holding what was there before are dropped, the
    /// ones in a turn when it ends.
    pub(crate) async fn set_key(&self, engine: Engine, key: Option<Secret>) {
        {
            let mut keys = self.keys();
            match engine {
                Engine::Claude => keys.claude = key,
                Engine::Codex => keys.codex = key,
            }
        }
        self.discard(engine).await;
    }

    /// Ends the processes of an engine that are waiting.
    pub(crate) async fn discard(&self, engine: Engine) {
        match engine {
            Engine::Claude => self.claude.clear(),
            Engine::Codex => drop(self.codex.lock().await.take()),
        }
    }

    /// Where a Claude Code turn starts, with the key when there is one.
    pub(super) fn claude_launch(&self, folder: &str) -> Launch {
        let mut launch = Launch::new(&self.programs.claude, folder);
        if let Some(key) = &self.keys().claude {
            launch
                .env
                .push((CLAUDE_KEY.into(), key.expose().to_owned().into()));
        }
        launch
    }

    /// Codex does not read a key from its environment here: it is told over its own protocol, and
    /// keeps it in memory only.
    pub(super) async fn start_codex(&self) -> Result<CodexServer, EngineError> {
        private_home(&self.codex_home)?;
        let mut launch = Launch::new(&self.programs.codex, std::env::temp_dir());
        launch
            .env
            .push(("CODEX_HOME".into(), self.codex_home.clone().into()));
        let key = self.keys().codex.clone();
        match key {
            Some(key) => CodexServer::start_with_key(&launch, key.expose()).await,
            None => CodexServer::start(&launch).await,
        }
    }

    fn keys(&self) -> MutexGuard<'_, Keys> {
        // Nothing done under this lock can panic.
        self.keys.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
