//! The accounts of the tools: what each tool says of them, signing in, API keys and models.
//! A sign-in is done by the person in the tool itself, and nothing of it is ever read, copied or
//! shown here.

use std::{collections::HashMap, env, sync::OnceLock, time::Duration};

use anarchy_engine::{EngineError, Launch, ToolOutput, run_tool};
use anarchy_platform::program::command_line;
use anarchy_store::{Account, AccountId, Engine, Sealed, StoreError, Via};
use tokio::{
    sync::Mutex,
    task::JoinSet,
    time::{Instant, timeout},
};

use crate::{
    Core, CoreError, Event, Inner,
    engines::Access,
    named, providers,
    vault::{Secret, Vault},
};

/// The names Claude Code accepts for its models.
pub(crate) const CLAUDE_MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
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

/// How one account stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStatus {
    pub account: Account,
    pub installed: bool,
    pub version: Option<String>,
    pub signed_in: bool,
    /// What the person types in a terminal to sign this account in, when they may.
    pub command: Option<String>,
}

/// What can be chosen for an agent, besides the models of the services.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Models {
    pub claude: &'static [&'static str],
    pub codex: Vec<String>,
}

/// What a tool said about itself and one account.
#[derive(Debug, Clone, Default)]
pub(crate) struct Probe {
    version: Option<String>,
    installed: bool,
    pub(crate) signed_in: bool,
}

impl Probe {
    /// The included account needs no sign-in of the tool: it came with its token.
    fn of(mut self, id: &AccountId) -> Self {
        self.signed_in |= id.is_included();
        self
    }
}

#[derive(Debug, Default)]
pub(crate) struct Accounts {
    pub(crate) vault: Option<Vault>,
    /// What the command shown for signing in begins with, when the tools run somewhere else.
    sign_in_with: Option<String>,
    /// Signing in is not offered.
    keys_only: bool,
    /// Held while asking, so that all who ask together share the answer.
    probes: Mutex<HashMap<AccountId, (Instant, Probe)>>,
    /// One sign-in at a time for each engine.
    signing_in: [Mutex<()>; 2],
    pub(crate) codex_models: OnceLock<Vec<String>>,
}

impl Accounts {
    pub(crate) fn keys_only(&self) -> bool {
        self.keys_only
    }

    /// A line for the person to type where the tools run.
    pub(crate) fn typed(
        &self,
        variables: &[(&str, &str)],
        program: &str,
        words: &[&str],
    ) -> String {
        let line = command_line(variables, program, words);
        match &self.sign_in_with {
            Some(prefix) => {
                let with = if variables.is_empty() { "" } else { " env" };
                format!("{prefix}{with} {line}")
            }
            None => line,
        }
    }

    pub(crate) fn new(vault: Option<Vault>, sign_in_with: Option<String>, keys_only: bool) -> Self {
        Self {
            vault,
            sign_in_with,
            keys_only,
            ..Self::default()
        }
    }

    pub(crate) fn vault(&self) -> Result<&Vault, CoreError> {
        self.vault.as_ref().ok_or(CoreError::Crypto)
    }

    /// What was typed as a key, ready to be kept under `id`: nothing when nothing was given, and
    /// no key when it is empty.
    pub(crate) fn seal_typed(
        &self,
        id: &str,
        key: Option<&Secret>,
        longest: usize,
    ) -> Result<Option<Option<Sealed>>, CoreError> {
        let Some(key) = key else {
            return Ok(None);
        };
        let value = key.expose();
        if value.is_empty() {
            return Ok(Some(None));
        }
        if value.len() > longest || !value.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(CoreError::Invalid("this key cannot be used"));
        }
        Ok(Some(Some(self.vault()?.seal(id, key)?)))
    }
}

impl Inner {
    /// A key kept here. One that cannot be read is left out, and can be typed again.
    pub(crate) fn unsealed(&self, id: &str, sealed: Option<&Sealed>) -> Option<Secret> {
        let opened = self.accounts.vault.as_ref()?.unseal(id, sealed?);
        if opened.is_err() {
            tracing::warn!(id, "could not read a key that was kept");
        }
        opened.ok()
    }

    /// What a turn starts its tool with. None when its service of models or its tool is gone.
    pub(crate) fn access_of(&self, via: &Via) -> Option<Access> {
        match via {
            Via::Account(account) => Some(self.account_access(account)),
            Via::Provider(provider) => {
                let key = self.unsealed(&providers::key_id(&provider.id), provider.key.as_ref());
                Some(self.engines.service_access(provider, key))
            }
            Via::Tool(tool) => self.tool_access(tool),
            Via::Gone | Via::Off(_) => None,
        }
    }

    pub(crate) fn account_access(&self, account: &Account) -> Access {
        let key = self.unsealed(&key_id(&account.id), account.key.as_ref());
        self.engines
            .account_access(&account.id, account.engine, key)
    }

    /// Puts an account in use. What was started with the one before is ended.
    pub(crate) async fn choose(&self, id: AccountId) -> Result<(), CoreError> {
        let engine = self.engine_of(&id).await?;
        let before = self.store.chosen_account(engine).await?;
        self.store.choose_account(id.clone()).await?;
        // What the part kept for the person held may have room now.
        self.wake.notify_one();
        if before.id != id {
            self.engines.discard(engine, before.id.as_str()).await;
            self.tell(Event::Workspace);
        }
        Ok(())
    }

    pub(crate) async fn engine_of(&self, id: &AccountId) -> Result<Engine, CoreError> {
        let accounts = self.store.accounts().await?;
        accounts
            .into_iter()
            .find(|one| one.id == *id)
            .map(|one| one.engine)
            .ok_or_else(|| StoreError::NotFound("account").into())
    }

    /// What the tool says of an account, asked again.
    pub(crate) async fn probe_account(&self, account: &Account) -> Probe {
        let asked = probe(account.engine, self.probe_launch(account)).await;
        let asked = asked.of(&account.id);
        let mut kept = self.accounts.probes.lock().await;
        kept.insert(account.id.clone(), (Instant::now(), asked.clone()));
        asked
    }

    /// The tool of an account, run outside any project. Its folder has to be there.
    fn probe_launch(&self, account: &Account) -> Launch {
        let access = self
            .engines
            .account_access(&account.id, account.engine, None);
        if let Err(error) = self.engines.prepare(&access) {
            tracing::warn!(%error, "could not make the folder of an account");
        }
        self.engines.launch(&access, env::temp_dir())
    }

    /// What the tools say of these accounts. They are asked again when `ask_again`, or when what
    /// they said is old.
    async fn probes(&self, accounts: &[Account], ask_again: bool) -> Vec<Probe> {
        let mut kept = self.accounts.probes.lock().await;
        let mut asking = JoinSet::new();
        for account in accounts {
            let fresh = kept
                .get(&account.id)
                .is_some_and(|(at, _)| at.elapsed() < FRESH_FOR);
            if ask_again || !fresh {
                let (id, engine) = (account.id.clone(), account.engine);
                let launch = self.probe_launch(account);
                asking.spawn(async move { (id, probe(engine, launch).await) });
            }
        }
        while let Some(asked) = asking.join_next().await {
            // One that did not end said nothing.
            if let Ok((id, said)) = asked {
                kept.insert(id, (Instant::now(), said));
            }
        }
        let said = |account: &Account| kept.get(&account.id).map(|(_, probe)| probe.clone());
        accounts
            .iter()
            .map(|account| said(account).unwrap_or_default().of(&account.id))
            .collect()
    }

    /// The command that signs an account in, for the person to run.
    fn sign_in_command(&self, account: &Account) -> String {
        let engines = &self.engines;
        let (variable, login): (_, &[&str]) = match account.engine {
            Engine::Claude => ("CLAUDE_CONFIG_DIR", &["auth", "login"]),
            Engine::Codex => ("CODEX_HOME", &["login"]),
            // No account is of the other tools.
            Engine::Acp => return String::new(),
        };
        let program = engines.program(account.engine);
        let folder = engines
            .own_folder(&account.id, account.engine)
            .map(|folder| folder.to_string_lossy().into_owned());
        let variables: Vec<_> = folder
            .as_deref()
            .map(|folder| (variable, folder))
            .into_iter()
            .collect();
        let path = program.to_string_lossy();
        // Where the tools run elsewhere, they are known there by their names.
        let program = match self.accounts.sign_in_with {
            Some(_) => account.engine.name(),
            None => &path,
        };
        self.accounts.typed(&variables, program, login)
    }
}

impl Core {
    /// Keeps an API key for the first account of an engine, or removes it. The next turn works
    /// with it.
    ///
    /// # Errors
    ///
    /// Fails when it does not look like a key, or cannot be saved.
    pub async fn set_api_key(&self, engine: Engine, key: Option<Secret>) -> Result<(), CoreError> {
        if key.as_ref().is_some_and(|key| key.expose().is_empty()) {
            return Err(CoreError::Invalid("this key cannot be used"));
        }
        let id = AccountId::first(engine);
        let key = key.unwrap_or_else(|| Secret::new(String::new()));
        self.save_account(id, engine, None, Some(key)).await
    }

    /// Creates or changes an account. Without a name or a key, keeps what it has; an empty key
    /// removes it.
    ///
    /// # Errors
    ///
    /// Fails when the name or key cannot be used, or another account has the name.
    pub async fn put_account(
        &self,
        id: AccountId,
        engine: Engine,
        name: &str,
        key: Option<Secret>,
    ) -> Result<(), CoreError> {
        let name = named(name)?;
        let accounts = self.inner.store.accounts().await?;
        let taken = |one: &Account| {
            one.id != id && one.engine == engine && one.name.to_lowercase() == name.to_lowercase()
        };
        if accounts.iter().any(taken) {
            return Err(StoreError::Taken.into());
        }
        if accounts
            .iter()
            .any(|one| one.id == id && one.engine != engine)
        {
            return Err(CoreError::Invalid("an account cannot change its tool"));
        }
        self.save_account(id, engine, Some(name), key).await
    }

    async fn save_account(
        &self,
        id: AccountId,
        engine: Engine,
        name: Option<String>,
        key: Option<Secret>,
    ) -> Result<(), CoreError> {
        slot(engine)?;
        of_the_person(&id)?;
        let inner = &self.inner;
        let given = key.as_ref().map(|key| !key.expose().is_empty());
        let sealed = inner
            .accounts
            .seal_typed(&key_id(&id), key.as_ref(), LONGEST_KEY)?;
        inner
            .store
            .put_account(id.clone(), engine, name, sealed)
            .await?;
        if key.is_some() {
            inner.engines.discard(engine, id.as_str()).await;
            inner.quotas.forget(&id);
        }
        match given {
            Some(true) => {
                inner.own_first(engine, &id).await?;
                inner.signed_in_again(id).await;
            }
            Some(false) => inner.fall_back(engine).await?,
            None => {}
        }
        inner.tell(Event::Workspace);
        Ok(())
    }

    /// Puts an account in use, in the place of the other one of its engine.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account.
    pub async fn use_account(&self, id: AccountId) -> Result<(), CoreError> {
        self.inner.choose(id).await
    }

    /// Takes away an account other than the first of its engine, signing its tool out.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account, or it is the first of its engine.
    pub async fn remove_account(&self, id: AccountId) -> Result<(), CoreError> {
        of_the_person(&id)?;
        let inner = &self.inner;
        let engine = inner.store.remove_account(id.clone()).await?;
        inner.engines.discard(engine, id.as_str()).await;
        inner.accounts.probes.lock().await.remove(&id);
        inner.quotas.forget(&id);
        let access = inner.engines.account_access(&id, engine, None);
        let launch = inner.engines.launch(&access, env::temp_dir());
        let args: &[&str] = match engine {
            Engine::Claude => &["auth", "logout"],
            Engine::Codex | Engine::Acp => &["logout"],
        };
        // The folder goes anyway: one that was never signed in has nothing to leave.
        if let Err(error) = run_tool(&launch, args, LOOK).await {
            tracing::debug!(%error, "could not sign an account out");
        }
        inner
            .engines
            .remove_folder(&inner.engines.folder_of(id.as_str()))?;
        inner.fall_back(engine).await?;
        inner.tell(Event::Workspace);
        Ok(())
    }

    /// How each account stands. The tools are asked again when `ask_again`, or when what they
    /// said is old.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn account_statuses(&self, ask_again: bool) -> Result<Vec<AccountStatus>, CoreError> {
        let inner = &self.inner;
        let accounts = inner.store.accounts().await?;
        let probes = inner.probes(&accounts, ask_again).await;
        // One signed in outside the program is found when the person looks.
        if ask_again {
            for (account, _) in accounts
                .iter()
                .zip(&probes)
                .filter(|(_, one)| one.signed_in)
            {
                inner.signed_in_again(account.id.clone()).await;
            }
        }
        let statuses = accounts.into_iter().zip(probes).map(|(account, probe)| {
            let signs_in = !inner.accounts.keys_only && !account.id.is_included();
            let command = signs_in.then(|| inner.sign_in_command(&account));
            AccountStatus {
                account,
                installed: probe.installed,
                version: probe.version,
                signed_in: probe.signed_in,
                command,
            }
        });
        Ok(statuses.collect())
    }

    /// Signs in with the tool itself, which opens the browser of this computer. What it says is
    /// never kept.
    ///
    /// # Errors
    ///
    /// Fails when signing in is not offered, one is already open, or this one does not finish in
    /// time.
    pub async fn connect(&self, engine: Engine) -> Result<(), CoreError> {
        if self.inner.accounts.keys_only {
            return Err(CoreError::Invalid("only API keys are taken here"));
        }
        let Ok(_alone) = self.inner.accounts.signing_in[slot(engine)?].try_lock() else {
            return Err(CoreError::Invalid("a sign-in is already open"));
        };
        let first = AccountId::first(engine);
        let access = self.inner.engines.account_access(&first, engine, None);
        let mut launch = self.inner.engines.launch(&access, env::temp_dir());
        for name in DESKTOP {
            if let Some(value) = env::var_os(name) {
                launch.env.push((name.into(), value));
            }
        }
        let args: &[&str] = match engine {
            Engine::Claude => &["auth", "login"],
            Engine::Codex | Engine::Acp => &["login"],
        };
        let ended = run_tool(&launch, args, SIGN_IN).await;
        self.inner.accounts.probes.lock().await.remove(&first);
        self.inner.quotas.forget(&first);
        // The next turn starts over, with the account there is now.
        self.inner.engines.discard(engine, first.as_str()).await;
        match ended {
            Ok(output) if output.success => {
                self.inner.own_first(engine, &first).await?;
                self.inner.signed_in_again(first).await;
                Ok(())
            }
            Err(EngineError::Spawn { .. }) => Err(CoreError::NotInstalled),
            _ => Err(CoreError::NotSignedIn),
        }
    }

    /// Asks Codex which models it has, once. Until it answers, and if it cannot, there are none.
    pub async fn learn_codex_models(&self) {
        let account = match self.inner.store.chosen_account(Engine::Codex).await {
            Ok(account) => account,
            Err(error) => {
                crate::log("could not read the account in use", &error);
                return;
            }
        };
        let off = self.inner.store.turned_off().await.unwrap_or_default();
        if off.contains(account.id.as_str()) {
            return;
        }
        let access = self.inner.account_access(&account);
        let asked = async {
            let server = self.inner.engines.codex(&access).await?;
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
}

async fn probe(engine: Engine, launch: Launch) -> Probe {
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
        Engine::Acp => false,
    };
    Probe {
        installed: true,
        version: version(&stdout),
        signed_in,
    }
}

/// The included account came with the server: it is neither changed nor taken away.
fn of_the_person(id: &AccountId) -> Result<(), CoreError> {
    if id.is_included() {
        return Err(CoreError::Invalid("this account comes with the server"));
    }
    Ok(())
}

/// Which of the two programs with accounts an engine is. The other tools have none.
fn slot(engine: Engine) -> Result<usize, CoreError> {
    match engine {
        Engine::Claude => Ok(0),
        Engine::Codex => Ok(1),
        Engine::Acp => Err(CoreError::Invalid("no account is of the other tools")),
    }
}

/// What the key of an account is sealed under. No secret can have it: theirs begin otherwise.
fn key_id(id: &AccountId) -> String {
    format!("key:{id}")
}

/// The first word that is a number, as in `codex-cli 1.2.3` and `1.2.3 (Claude Code)`.
pub(crate) fn version(said: &str) -> Option<String> {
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
