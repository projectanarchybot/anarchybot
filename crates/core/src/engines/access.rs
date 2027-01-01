//! What an engine is started with: the folder of an account, its key, or a service of models.
//! A key is given only to the process that uses it, never in its command line or in a file.

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use tokio::process::Command;

use anarchy_engine::{
    EngineError, Launch,
    acp::AcpOptions,
    codex::{CodexProvider, CodexServer, PROVIDER_KEY, clean_home, private_home},
};
use anarchy_platform::files;
use anarchy_store::{AccountId, Engine, Provider, model_of, remove_folder};
use anarchy_tools::{Address, Http, Translator};

use super::Engines;
use crate::vault::Secret;

/// The variable Claude Code takes a key from.
const CLAUDE_KEY: &str = "ANTHROPIC_API_KEY";
/// Those it takes another address from, and the token that address asks for.
/// <https://code.claude.com/docs/en/llm-gateway-connect>
const CLAUDE_ADDRESS: &str = "ANTHROPIC_BASE_URL";
const CLAUDE_TOKEN: &str = "ANTHROPIC_AUTH_TOKEN";

/// Where the accounts added by the person keep what their tool keeps.
#[derive(Debug, Clone)]
pub struct AccountFolders {
    pub path: PathBuf,
    /// Whether the server makes and removes them. It does not when the tools run as another user,
    /// who is then the one to do it.
    pub owned: bool,
}

/// What one account, or one service, works with.
#[derive(Debug, Clone)]
pub(crate) struct Access {
    /// The account or service, which its processes and sessions belong to.
    pub(crate) id: String,
    pub(crate) engine: Engine,
    home: Home,
    pub(crate) key: Option<Secret>,
    pub(crate) provider: Option<CodexProvider>,
    /// Where Claude Code is sent instead of its own service, which the key is then for.
    gateway: Option<String>,
    /// The service has only Chat Completions, which is translated for Codex.
    translated: bool,
    /// Of another tool, how it is started.
    started: Option<Arc<Started>>,
}

/// How the program of another tool is started.
#[derive(Debug, Default)]
pub(crate) struct Started {
    pub(crate) program: PathBuf,
    pub(crate) args: Vec<String>,
    /// Where it keeps its things, and how it behaves.
    pub(crate) env: Vec<(OsString, OsString)>,
    /// It changed something without asking before.
    pub(crate) unasked: bool,
}

/// Variables of the server that are of the other programs, which another tool must not see.
const NOT_FOR_TOOLS: [&str; 3] = ["CLAUDE_CONFIG_DIR", "CODEX_HOME", CLAUDE_KEY];

#[derive(Debug, Clone)]
enum Home {
    /// Where the tool keeps things by itself: the first account of Claude Code.
    Inherited,
    /// A folder of our own that shares the sign-in of the person: the first account of Codex.
    Shared,
    /// A folder of its own.
    Own(PathBuf),
}

impl Engines {
    /// The folder of an account that has one of its own: every one but the first of each tool,
    /// and the first of Codex too where a sign-in cannot be shared.
    pub(crate) fn own_folder(&self, id: &AccountId, engine: Engine) -> Option<PathBuf> {
        if *id != AccountId::first(engine) {
            Some(self.folder_of(id.as_str()))
        } else {
            (engine == Engine::Codex && !files::SHARES_SIGN_INS).then(|| self.codex_home.clone())
        }
    }

    pub(crate) fn account_access(
        &self,
        id: &AccountId,
        engine: Engine,
        key: Option<Secret>,
    ) -> Access {
        let home = match self.own_folder(id, engine) {
            Some(folder) => Home::Own(folder),
            None if engine == Engine::Codex => Home::Shared,
            None => Home::Inherited,
        };
        let included = self.included().filter(|_| id.is_included());
        let gateway = included.filter(|_| engine == Engine::Claude);
        let service = included.filter(|_| engine == Engine::Codex);
        Access {
            id: id.to_string(),
            engine,
            home,
            key: included.map(|one| one.token.clone()).or(key),
            provider: service.map(|one| CodexProvider {
                name: id.to_string(),
                base_url: format!("{}/v1", one.address),
                has_key: true,
            }),
            gateway: gateway.map(|one| one.address.clone()),
            translated: false,
            started: None,
        }
    }

    /// Another tool, which keeps its things in a folder of its own.
    pub(crate) fn tool_access(&self, id: &str, started: Started) -> Access {
        Access {
            id: id.to_owned(),
            engine: Engine::Acp,
            home: Home::Own(self.folder_of(id)),
            key: None,
            provider: None,
            gateway: None,
            translated: false,
            started: Some(Arc::new(started)),
        }
    }

    /// Whether the tools run as another user, who is kept apart from what the server keeps.
    pub(crate) fn is_held(&self) -> bool {
        !self.accounts.owned
    }

    /// The tools run somewhere this program does not look after, as in a container.
    pub(crate) fn run_elsewhere(&self) -> bool {
        self.is_held() || self.runner.is_some()
    }

    /// A service of models runs through Codex, in a folder that holds nobody's sign-in: none may
    /// ever be sent to a third party.
    pub(crate) fn service_access(&self, service: &Provider, key: Option<Secret>) -> Access {
        let id = service.id.as_str();
        Access {
            id: id.to_owned(),
            engine: Engine::Codex,
            home: Home::Own(self.folder_of(id)),
            provider: Some(CodexProvider {
                name: service.name.clone(),
                base_url: service.address.clone(),
                has_key: key.is_some(),
            }),
            gateway: None,
            translated: service.chat_only,
            key,
            started: None,
        }
    }

    /// The service Codex is pointed at: one that is translated, by way of the translator of this
    /// machine, started when first needed.
    pub(crate) async fn provider_of(
        &self,
        access: &Access,
    ) -> Result<Option<CodexProvider>, EngineError> {
        let Some(mut provider) = access.provider.clone() else {
            return Ok(None);
        };
        if access.translated {
            let start =
                || async { Translator::start(Http::new().map_err(io::Error::other)?).await };
            let translator = self.translator.get_or_try_init(start).await?;
            let address = Address::parse(&provider.base_url).map_err(io::Error::other)?;
            provider.base_url = translator.address_for(&access.id, address);
        }
        Ok(Some(provider))
    }

    pub(crate) fn folder_of(&self, id: &str) -> PathBuf {
        self.accounts.path.join(id)
    }

    /// Makes the folder of an account ready, when that is for the server to do.
    pub(crate) fn prepare(&self, access: &Access) -> io::Result<()> {
        match &access.home {
            Home::Shared => private_home(&self.codex_home),
            Home::Own(folder) if self.accounts.owned => {
                files::create_private_folder(folder)?;
                match access.engine {
                    Engine::Codex => clean_home(folder),
                    Engine::Claude | Engine::Acp => Ok(()),
                }
            }
            Home::Own(_) | Home::Inherited => Ok(()),
        }
    }

    /// The tool of an account, pointed at its folder.
    pub(crate) fn launch(&self, access: &Access, cwd: impl Into<PathBuf>) -> Launch {
        let variable = match access.engine {
            Engine::Claude => "CLAUDE_CONFIG_DIR",
            Engine::Codex => "CODEX_HOME",
            Engine::Acp => return self.tool_launch(access, cwd.into()),
        };
        let mut launch = self.start_of(access.engine, self.installed(access.engine), cwd);
        let folder = match &access.home {
            Home::Own(folder) => Some(folder),
            Home::Inherited => self.claude_home.as_ref(),
            Home::Shared => None,
        };
        if let Some(folder) = folder {
            launch.env.push((variable.into(), folder.clone().into()));
        }
        launch
    }

    /// Where the program of another tool starts: by the runner, where tools run as another user.
    fn tool_launch(&self, access: &Access, cwd: PathBuf) -> Launch {
        let program = access.started.as_ref().map(|started| &started.program);
        let program = program.map_or(Path::new(""), PathBuf::as_path);
        let mut launch = Launch::new(self.runner.as_deref().unwrap_or(program), cwd);
        launch.without = &NOT_FOR_TOOLS;
        let env = access.started.iter().flat_map(|started| &started.env);
        launch.env.extend(env.cloned());
        launch
    }

    /// The words given to what starts another tool: its program comes first of them where a
    /// runner is what starts it.
    pub(crate) fn tool_words(
        &self,
        access: &Access,
        words: impl IntoIterator<Item = String>,
    ) -> Vec<String> {
        let started = access.started.as_deref();
        let program = started.filter(|_| self.runner.is_some());
        let program = program.map(|started| started.program.to_string_lossy().into_owned());
        program.into_iter().chain(words).collect()
    }

    /// How a conversation in another tool is started.
    pub(crate) fn acp_options(&self, access: &Access, cwd: &str, model: &str) -> AcpOptions {
        let started = access.started.as_deref();
        let args = started.into_iter().flat_map(|started| started.args.clone());
        AcpOptions {
            launch: self.tool_launch(access, cwd.into()),
            args: self.tool_words(access, args),
            bridge: self.bridge.clone(),
            offered: Arc::default(),
            instructions: String::new(),
            resume: None,
            model: model_of(model).1.to_owned(),
            read_only: !self.is_held() && started.is_some_and(|started| started.unasked),
            // Where tools run as another user, the server cannot write what they can.
            serve_client: !self.is_held(),
        }
    }

    /// Where a Claude Code turn starts, with the key when there is one.
    pub(crate) fn claude_launch(&self, access: &Access, folder: &str) -> Launch {
        let mut launch = self.launch(access, folder);
        if let Some(key) = &access.key {
            let variable = match &access.gateway {
                Some(address) => {
                    launch.env.push((CLAUDE_ADDRESS.into(), address.into()));
                    CLAUDE_TOKEN
                }
                None => CLAUDE_KEY,
            };
            launch
                .env
                .push((variable.into(), key.expose().to_owned().into()));
        }
        launch
    }

    /// The Codex process of an account, started when first needed and again if it ended.
    pub(crate) async fn codex(&self, access: &Access) -> Result<Arc<CodexServer>, EngineError> {
        // Held while it starts, so that two turns never start two of them.
        let mut servers = self.codex.lock().await;
        if let Some(server) = servers.get(&access.id)
            && server.is_running()
        {
            return Ok(Arc::clone(server));
        }
        let server = Arc::new(self.start_codex(access).await?);
        servers.insert(access.id.clone(), Arc::clone(&server));
        Ok(server)
    }

    /// Codex does not read a key of its own service from its environment here: it is told over
    /// its own protocol, and keeps it in memory only. That of another service it reads there.
    async fn start_codex(&self, access: &Access) -> Result<CodexServer, EngineError> {
        self.prepare(access)
            .map_err(|error| self.not_started(access.engine, error))?;
        let mut launch = self.launch(access, std::env::temp_dir());
        if matches!(access.home, Home::Shared) {
            let home = self.codex_home.clone();
            launch.env.push(("CODEX_HOME".into(), home.into()));
        }
        match &access.key {
            Some(key) if access.provider.is_some() => {
                let value = key.expose().to_owned();
                launch.env.push((PROVIDER_KEY.into(), value.into()));
                CodexServer::start(&launch).await
            }
            Some(key) => CodexServer::start_with_key(&launch, key.expose()).await,
            None => CodexServer::start(&launch).await,
        }
    }

    /// Ends the processes of an account that are waiting, so that the next turn starts with what
    /// there is now. The ones in a turn end with it.
    pub(crate) async fn discard(&self, engine: Engine, id: &str) {
        match engine {
            Engine::Claude => self.claude.clear(),
            Engine::Codex => drop(self.codex.lock().await.remove(id)),
            Engine::Acp => self.discard_tools(),
        }
    }

    /// Ends the process of a service that was changed or removed.
    pub(crate) async fn discard_service(&self, id: &str) {
        self.discard(Engine::Codex, id).await;
    }

    /// Ends every waiting process of another tool.
    pub(crate) fn discard_tools(&self) {
        self.acp.clear();
    }

    /// Removes what a tool kept, by the runner where the server cannot.
    pub(crate) async fn remove_tool_folder(&self, id: &str) -> io::Result<()> {
        let folder = self.folder_of(id);
        match &self.runner {
            Some(runner) if !self.accounts.owned && cfg!(unix) => {
                let removed = Command::new(runner)
                    .args(["rm", "-rf"])
                    .arg(folder)
                    .kill_on_drop(true)
                    .status()
                    .await?;
                removed
                    .success()
                    .then_some(())
                    .ok_or_else(|| io::Error::other("could not remove what a tool kept"))
            }
            // Windows has no `rm` to hand this to, and there the server may do it.
            _ if self.is_held() && cfg!(windows) => remove_folder(&folder),
            _ => self.remove_folder(&folder),
        }
    }

    /// Removes the folder of an account, when that is for the server to do.
    pub(crate) fn remove_folder(&self, folder: &Path) -> io::Result<()> {
        if !self.accounts.owned {
            return Ok(());
        }
        remove_folder(folder)
    }

    /// Where something is tried with no request: a temporary folder the tools may write, which on
    /// a server of Windows is among their accounts, since that of the server is closed to them.
    pub(crate) fn trial_folder(&self, name: &str) -> PathBuf {
        if self.is_held() && cfg!(windows) {
            self.accounts.path.join(name)
        } else {
            std::env::temp_dir().join(name)
        }
    }
}
