//! The account each engine works with: what its tool says, signing in, API keys and models.

use std::{env, path::PathBuf, sync::OnceLock, time::Duration};

use anarchy_engine::{EngineError, Launch, ToolOutput, run_tool};
use anarchy_store::Engine;
use tokio::{
    sync::Mutex,
    time::{Instant, timeout},
};

use crate::{
    Core, CoreError, Event, Inner,
    vault::{Secret, Vault},
};

/// The names Claude Code accepts for its models.
const CLAUDE_MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
/// How long a tool has to say what it is and who it works for.
const LOOK: Duration = Duration::from_secs(10);
/// How long a person has to sign in.
const SIGN_IN: Duration = Duration::from_secs(5 * 60);
/// How long what the tools said is repeated without asking them again.
const FRESH_FOR: Duration = Duration::from_secs(30);
const LONGEST_KEY: usize = 500;
/// What the sign-in needs to open a browser, besides what every tool gets.
const DESKTOP: [&str; 6] = [
    "BROWSER",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XAUTHORITY",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
];

const ENGINES: [Engine; 2] = [Engine::Claude, Engine::Codex];

/// How one engine stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineStatus {
    pub engine: Engine,
    pub installed: bool,
    pub version: Option<String>,
    /// Whether the tool is signed in by itself.
    pub signed_in: bool,
    /// The end of the API key kept here, which is used instead of the sign-in. Empty when the key
    /// is too short to show any of it.
    pub key_end: Option<String>,
}

/// What can be chosen for an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Models {
    pub claude: &'static [&'static str],
    pub codex: Vec<String>,
}

/// What a tool said about itself.
#[derive(Debug, Clone, Default)]
struct Probe {
    version: Option<String>,
    installed: bool,
    signed_in: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Accounts {
    pub(crate) vault: Option<Vault>,
    /// Held while asking, so that all who ask together share the answer.
    probes: Mutex<Option<(Instant, [Probe; 2])>>,
    /// One sign-in at a time for each engine.
    signing_in: [Mutex<()>; 2],
    codex_models: OnceLock<Vec<String>>,
}

impl Accounts {
    pub(crate) fn new(vault: Option<Vault>) -> Self {
        Self {
            vault,
            ..Self::default()
        }
    }

    pub(crate) fn vault(&self) -> Result<&Vault, CoreError> {
        self.vault.as_ref().ok_or(CoreError::Crypto)
    }
}

impl Inner {
    /// Reads the keys kept here and hands them to the engines. One that cannot be read is left
    /// out, and can be typed again.
    pub(crate) async fn load_keys(&self) -> Result<(), CoreError> {
        let Some(vault) = &self.accounts.vault else {
            return Ok(());
        };
        for (engine, sealed) in self.store.api_keys().await? {
            match vault.unseal(key_id(engine), &sealed) {
                Ok(key) => self.engines.set_key(engine, Some(key)).await,
                Err(_) => tracing::warn!(?engine, "could not read the key kept for an engine"),
            }
        }
        Ok(())
    }
}

impl Core {
    /// Keeps an API key for an engine, or removes it. The next turn works with it.
    ///
    /// # Errors
    ///
    /// Fails when it does not look like a key, or cannot be saved.
    pub async fn set_api_key(&self, engine: Engine, key: Option<Secret>) -> Result<(), CoreError> {
        let sealed = match &key {
            Some(key) => {
                let value = key.expose();
                if value.is_empty()
                    || value.len() > LONGEST_KEY
                    || !value.bytes().all(|byte| byte.is_ascii_graphic())
                {
                    return Err(CoreError::Invalid("this key cannot be used"));
                }
                Some(self.inner.accounts.vault()?.seal(key_id(engine), key)?)
            }
            None => None,
        };
        self.inner.store.set_api_key(engine, sealed).await?;
        self.inner.engines.set_key(engine, key).await;
        Ok(())
    }

    /// How each engine stands. The tools are asked again when `ask_again`, or when what they said
    /// is old.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn engine_statuses(&self, ask_again: bool) -> Result<Vec<EngineStatus>, CoreError> {
        let keys = self.inner.store.api_keys().await?;
        let probes = {
            let mut kept = self.inner.accounts.probes.lock().await;
            match &*kept {
                Some((at, probes)) if !ask_again && at.elapsed() < FRESH_FOR => probes.clone(),
                _ => {
                    let (claude, codex) =
                        tokio::join!(self.probe(Engine::Claude), self.probe(Engine::Codex));
                    let probes = [claude, codex];
                    *kept = Some((Instant::now(), probes.clone()));
                    probes
                }
            }
        };
        let statuses = ENGINES.into_iter().zip(probes).map(|(engine, probe)| {
            let key = keys.iter().find(|(known, _)| *known == engine);
            EngineStatus {
                engine,
                installed: probe.installed,
                version: probe.version,
                signed_in: probe.signed_in,
                key_end: key.map(|(_, sealed)| sealed.tail.clone()),
            }
        });
        Ok(statuses.collect())
    }

    /// Signs in with the tool itself, which opens the browser of this computer. What it says is
    /// never kept.
    ///
    /// # Errors
    ///
    /// Fails when a sign-in is already open, or this one does not finish in time.
    pub async fn connect(&self, engine: Engine) -> Result<(), CoreError> {
        let Ok(_alone) = self.inner.accounts.signing_in[slot(engine)].try_lock() else {
            return Err(CoreError::Invalid("a sign-in is already open"));
        };
        let mut launch = self.tool(engine);
        for name in DESKTOP {
            if let Some(value) = env::var_os(name) {
                launch.env.push((name.into(), value));
            }
        }
        let args: &[&str] = match engine {
            Engine::Claude => &["auth", "login"],
            Engine::Codex => &["login"],
        };
        let ended = run_tool(&launch, args, SIGN_IN).await;
        *self.inner.accounts.probes.lock().await = None;
        // The next turn starts over, with the account there is now.
        self.inner.engines.discard(engine).await;
        match ended {
            Ok(output) if output.success => Ok(()),
            Err(EngineError::Spawn { .. }) => Err(CoreError::NotInstalled),
            _ => Err(CoreError::NotSignedIn),
        }
    }

    /// Asks Codex which models it has, once. Until it answers, and if it cannot, there are none.
    pub async fn learn_codex_models(&self) {
        let asked = async {
            let server = self.inner.engines.codex().await?;
            server.models().await
        };
        match timeout(LOOK, asked).await {
            Ok(Ok(models)) => {
                if self.inner.accounts.codex_models.set(models).is_ok() {
                    self.inner.tell(Event::Workspace);
                }
            }
            Ok(Err(error)) => tracing::debug!(%error, "Codex did not say which models it has"),
            Err(_) => tracing::debug!("Codex took too long to say which models it has"),
        }
    }

    #[must_use]
    pub fn models(&self) -> Models {
        Models {
            claude: &CLAUDE_MODELS,
            codex: self
                .inner
                .accounts
                .codex_models
                .get()
                .cloned()
                .unwrap_or_default(),
        }
    }

    /// The tool of an engine, run outside any project.
    fn tool(&self, engine: Engine) -> Launch {
        let programs = &self.inner.engines.programs;
        let program: &PathBuf = match engine {
            Engine::Claude => &programs.claude,
            Engine::Codex => &programs.codex,
        };
        Launch::new(program, env::temp_dir())
    }

    async fn probe(&self, engine: Engine) -> Probe {
        let launch = self.tool(engine);
        let ask = async |args: &[&str]| run_tool(&launch, args, LOOK).await.ok();
        let Some(ToolOutput {
            success: true,
            stdout,
        }) = ask(&["--version"]).await
        else {
            return Probe::default();
        };
        let signed_in = match engine {
            Engine::Claude => ask(&["auth", "status"])
                .await
                .is_some_and(|output| claude_signed_in(&output.stdout)),
            Engine::Codex => ask(&["login", "status"])
                .await
                .is_some_and(|output| output.success),
        };
        Probe {
            installed: true,
            version: version(&stdout),
            signed_in,
        }
    }
}

fn slot(engine: Engine) -> usize {
    match engine {
        Engine::Claude => 0,
        Engine::Codex => 1,
    }
}

/// What a key is sealed under. No secret can have it: theirs begin otherwise.
fn key_id(engine: Engine) -> &'static str {
    match engine {
        Engine::Claude => "key:claude",
        Engine::Codex => "key:codex",
    }
}

/// The first word that is a number, as in `codex-cli 1.2.3` and `1.2.3 (Claude Code)`.
fn version(said: &str) -> Option<String> {
    said.split_whitespace()
        .find(|word| word.starts_with(|first: char| first.is_ascii_digit()))
        .map(str::to_owned)
}

/// Only this is read of what Claude Code says: the rest names the person.
fn claude_signed_in(said: &str) -> bool {
    serde_json::from_str::<ClaudeStatus>(said).is_ok_and(|status| status.logged_in)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClaudeStatus {
    logged_in: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_tools_say() {
        assert_eq!(
            version("2.1.354 (Claude Code)\n").as_deref(),
            Some("2.1.354")
        );
        assert_eq!(version("codex-cli 0.179.0\n").as_deref(), Some("0.179.0"));
        assert_eq!(version("no number"), None);
        assert!(claude_signed_in(
            "{\n \"loggedIn\": true, \"email\": \"a@b\"\n}"
        ));
        assert!(!claude_signed_in("{\"loggedIn\": false}"));
        assert!(!claude_signed_in("not json"));
    }
}
