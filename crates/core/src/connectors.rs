//! The connectors the person adds, and what is kept in memory of each one that is on: its session
//! and the list of its tools, so that a turn never waits for one that does not answer.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use anarchy_engine::Action;
use anarchy_store::{Connector, ConnectorError, ConnectorId, ConnectorUse, PersonId, StoreError};
use anarchy_tools::{
    Address, ByKey, Challenge, Http, KeyedProblem, KeyedServer, McpError, McpServer, McpTool,
    Oauth, ProgramServer, ToolReply,
};
use serde_json::Value;
use tokio::{
    task::JoinSet,
    time::{Instant, timeout},
};
use zeroize::Zeroizing;

use crate::{
    Core, CoreError, Event, Inner, log, logins::Held, named, notices::Happened, now, signin::Flows,
    vault::Secret,
};

/// A connector that did not answer is tried again after this.
const RETRY_AFTER: Duration = Duration::from_secs(30);
/// How long a turn waits for a list that was never read.
const FIRST_LOOK: Duration = Duration::from_secs(3);
pub(crate) const LONGEST_KEY: usize = 4_000;

/// What is on the other side of a connector.
pub(crate) enum Server {
    Mcp(McpServer),
    /// A service that is only looked at, by its key.
    Keyed(KeyedServer),
    /// A program of this computer, spoken to by its input and output.
    Program(ProgramServer),
}

impl Server {
    pub(crate) fn challenge(&self) -> Option<Challenge> {
        match self {
            Self::Mcp(server) => server.challenge(),
            Self::Keyed(_) | Self::Program(_) => None,
        }
    }

    pub(crate) async fn tools(&self) -> Result<Vec<McpTool>, McpError> {
        match self {
            Self::Mcp(server) => server.tools().await,
            Self::Keyed(server) => Ok(server.tools()),
            Self::Program(server) => server.tools().await,
        }
    }

    pub(crate) fn only_looks(&self) -> bool {
        matches!(self, Self::Keyed(_))
    }
}

/// What a use of a tool of a connected app does, as the policy judges it.
fn action(only_looks: bool, connector: String, tool: String) -> Action {
    match only_looks {
        true => Action::Lookup { connector, tool },
        false => Action::Connector { connector, tool },
    }
}

/// A connector that is on.
pub(crate) struct Link {
    pub(crate) id: ConnectorId,
    pub(crate) name: String,
    /// Its key in the store and its address as written, which tell which service it is.
    pub(crate) service: Option<String>,
    pub(crate) written: String,
    /// None for a program.
    pub(crate) address: Option<Address>,
    pub(crate) server: Server,
    /// The person gave it a key, so it never signs in.
    pub(crate) typed_key: bool,
    pub(crate) held: Arc<Held>,
    /// Which tokens of `held` the server has.
    installed: AtomicU64,
    seen: Mutex<Seen>,
    asking: AtomicBool,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Link(..)")
    }
}

#[derive(Default)]
struct Seen {
    /// The last list read. It outlasts a moment of silence, so that a thread of Codex, which
    /// cannot change its tools, is not given up for it.
    tools: Option<Arc<[McpTool]>>,
    error: Option<ConnectorError>,
    at: Option<Instant>,
    failing_since: Option<Instant>,
}

impl Seen {
    /// The list to offer: none once the connector has been silent for `kept_for`.
    fn offered(&self, kept_for: Duration) -> Option<Arc<[McpTool]>> {
        let gone = self
            .failing_since
            .is_some_and(|since| since.elapsed() >= kept_for);
        self.tools.clone().filter(|_| !gone)
    }
}

impl Link {
    fn seen(&self) -> MutexGuard<'_, Seen> {
        // Nothing done under this lock can panic.
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives the server the token in use, when it has an older one. Returns which it is.
    pub(crate) async fn install(&self) -> u64 {
        let login = self.held.login.lock().await;
        let renewals = self.held.renewals();
        if self.installed.swap(renewals, Ordering::AcqRel) != renewals {
            let tokens = login.as_ref().and_then(|login| login.tokens.as_ref());
            let token = tokens.map(|tokens| Zeroizing::new(tokens.access.clone()));
            if let Server::Mcp(server) = &self.server {
                server.set_key(token);
            }
        }
        renewals
    }

    pub(crate) fn action(&self, tool: &str) -> Action {
        let only_looks = self.server.only_looks();
        action(only_looks, self.name.clone(), tool.to_owned())
    }

    /// Of a service read by its key, whose tools are known without asking: what was last seen of
    /// it. `false` for one that has to be asked.
    fn known(&self, error: Option<ConnectorError>) -> bool {
        let Server::Keyed(server) = &self.server else {
            return false;
        };
        let mut seen = self.seen();
        seen.tools = Some(server.tools().into());
        seen.error = error;
        seen.at = Some(Instant::now());
        true
    }

    /// Whether it asks the person to sign in.
    pub(crate) fn needs_sign_in(&self) -> bool {
        matches!(
            self.seen().error,
            Some(ConnectorError::SignIn | ConnectorError::SignInAgain)
        )
    }
}

fn kind(error: McpError) -> ConnectorError {
    match error {
        McpError::Unauthorized | McpError::Refused => ConnectorError::Refused,
        McpError::Offline | McpError::Unreadable => ConnectorError::Offline,
    }
}

/// The links, and what is being asked of them.
#[derive(Debug)]
pub(crate) struct Connectors {
    pub(crate) http: Http,
    links: Mutex<HashMap<ConnectorId, Arc<Link>>>,
    /// For the addresses of documents of others, when signing in.
    pub(crate) guarded: Http,
    /// For services read by their key: a name only leads to the web.
    pub(crate) public: Http,
    /// See [`crate::Settings::keyed_origin`].
    pub(crate) keyed_origin: Option<String>,
    logins: Mutex<HashMap<ConnectorId, Arc<Held>>>,
    pub(crate) flows: Mutex<Flows>,
    pub(crate) sign_in_lasts: Duration,
    asking: Mutex<JoinSet<()>>,
    /// Held from reading which link is current to having written what it or a new one said.
    saving: tokio::sync::Mutex<()>,
    stale_after: Duration,
    kept_for: Duration,
}

impl Connectors {
    pub(crate) fn new(
        http: Http,
        guarded: Http,
        public: Http,
        keyed_origin: Option<String>,
        stale_after: Duration,
        kept_for: Duration,
        sign_in_lasts: Duration,
    ) -> Self {
        Self {
            http,
            guarded,
            public,
            keyed_origin,
            logins: Mutex::default(),
            flows: Mutex::default(),
            sign_in_lasts,
            links: Mutex::default(),
            asking: Mutex::default(),
            saving: tokio::sync::Mutex::default(),
            stale_after,
            kept_for,
        }
    }

    fn links(&self) -> MutexGuard<'_, HashMap<ConnectorId, Arc<Link>>> {
        // Nothing done under this lock can panic.
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// [`Link::action`] of the one with this id. One that is not linked is taken to write.
    pub(crate) fn action_of(&self, id: &ConnectorId, tool: &str) -> Action {
        let link = self.links().get(id).cloned();
        link.map_or_else(
            || action(false, String::new(), tool.to_owned()),
            |link| link.action(tool),
        )
    }

    /// Forgets the link to one that was removed.
    pub(crate) fn forget(&self, id: &ConnectorId) {
        self.set(id.clone(), None);
    }

    /// Whether the service marks `tool` of the linked app `id` as only reading.
    pub(crate) fn marked_reading(&self, id: &ConnectorId, tool: &str) -> bool {
        let link = self.links().get(id).cloned();
        link.is_some_and(|link| {
            let seen = link.seen();
            let tools = seen.tools.as_deref().unwrap_or_default();
            tools.iter().any(|one| one.reads && one.name == tool)
        })
    }

    /// What a linked app says its tool costs, by the last list read of it.
    pub(crate) fn charges_of(&self, id: &ConnectorId, tool: &str) -> Option<String> {
        let tools = self.links().get(id).cloned()?.seen().tools.clone()?;
        let found = tools.iter().find(|one| one.name == tool)?;
        found.charges.clone()
    }

    /// The tools of a linked app, by the last list read of it: none when it was never read.
    pub(crate) fn listed(&self, id: &ConnectorId) -> Vec<McpTool> {
        let link = self.links().get(id).cloned();
        let tools = link.and_then(|link| link.seen().tools.clone());
        tools.map(|tools| tools.to_vec()).unwrap_or_default()
    }

    fn set(&self, id: ConnectorId, link: Option<Arc<Link>>) {
        let mut links = self.links();
        match link {
            Some(link) => links.insert(id, link),
            None => links.remove(&id),
        };
    }

    fn logins(&self) -> MutexGuard<'_, HashMap<ConnectorId, Arc<Held>>> {
        // Nothing done under this lock can panic.
        self.logins.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The login in use for this connector, unless it is one of another address.
    pub(crate) fn held(&self, id: &ConnectorId, address: &str) -> Option<Arc<Held>> {
        let held = self.logins().get(id).cloned();
        held.filter(|held| held.address == address)
    }

    /// Takes `held` for the login of the connector, unless another did meanwhile.
    pub(crate) fn hold(&self, id: &ConnectorId, held: Arc<Held>) -> Arc<Held> {
        let mut logins = self.logins();
        let kept = logins
            .entry(id.clone())
            .or_insert_with(|| Arc::clone(&held));
        if kept.address != held.address {
            *kept = held;
        }
        Arc::clone(kept)
    }

    pub(crate) fn let_go(&self, id: &ConnectorId) -> Option<Arc<Held>> {
        self.logins().remove(id)
    }

    /// Runs `work` while the program runs.
    pub(crate) fn spawn(&self, work: impl Future<Output = ()> + Send + 'static) {
        // Nothing done under this lock can panic.
        let mut asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        while asking.try_join_next().is_some() {}
        asking.spawn(work);
    }

    /// Gives up what is being asked.
    pub(crate) async fn stop(&self) {
        let mut asking = {
            // Nothing done under this lock can panic.
            let mut asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *asking)
        };
        asking.shutdown().await;
        // The programs of the person end with this one.
        let links: Vec<_> = self.links().values().cloned().collect();
        for link in links {
            if let Server::Program(program) = &link.server {
                program.stop().await;
            }
        }
    }
}

impl Inner {
    /// Links the connectors that are on and asks each for its tools, without waiting.
    pub(crate) async fn load_connectors(self: &Arc<Self>) -> Result<(), CoreError> {
        for connector in self.store.connectors().await? {
            if !connector.on {
                continue;
            }
            match self.link_of(&connector).await {
                Ok(link) => {
                    self.connectors
                        .set(connector.id.clone(), Some(Arc::clone(&link)));
                    if !link.known(connector.error) {
                        self.refresh(connector.id, link);
                    }
                }
                Err(error) => log("could not use a connector", &error),
            }
        }
        Ok(())
    }

    /// The link to a connector that is on, or a new one.
    pub(crate) async fn link_of(&self, connector: &Connector) -> Result<Arc<Link>, CoreError> {
        let current = self.connectors.links().get(&connector.id).cloned();
        if let Some(current) = current {
            return Ok(current);
        }
        let held = self.held(&connector.id, &connector.address).await;
        self.link(connector, held).await
    }

    async fn link(&self, connector: &Connector, held: Arc<Held>) -> Result<Arc<Link>, CoreError> {
        let key = match &connector.key {
            Some(sealed) => {
                let vault = self.accounts.vault()?;
                Some(vault.unseal(&key_id(&connector.id), sealed)?)
            }
            None => None,
        };
        let typed_key = key.is_some();
        let address = match connector.program {
            Some(_) => None,
            None => Some(address(&connector.address)?),
        };
        let server = match (&connector.program, &connector.by_key) {
            (Some(program), _) => Server::Program(self.program_server(&connector.id, program)?),
            (None, Some(by_key)) => {
                let by_key: ByKey = serde_json::from_str(by_key)
                    .map_err(|_| CoreError::Invalid("what may be read of it cannot be used"))?;
                Server::Keyed(self.keyed_server(&connector.address, by_key, key.as_ref())?)
            }
            (None, None) => {
                let key = key.map(|key| Zeroizing::new(key.expose().to_owned()));
                let http = self.connectors.http.clone();
                let address = self::address(&connector.address)?;
                Server::Mcp(McpServer::new(http, address, key))
            }
        };
        let link = Arc::new(Link {
            id: connector.id.clone(),
            name: connector.name.clone(),
            service: connector.service.clone(),
            written: connector.address.clone(),
            address,
            server,
            typed_key,
            held,
            // None of the tokens yet.
            installed: AtomicU64::new(u64::MAX),
            seen: Mutex::default(),
            asking: AtomicBool::new(false),
        });
        if !typed_key {
            link.install().await;
        }
        Ok(link)
    }

    /// Asks for the list and keeps what came of it.
    async fn ask(self: &Arc<Self>, link: &Arc<Link>) -> Result<(), McpError> {
        let seen_token = self.authorize(link, None).await;
        let mut listed = link.server.tools().await;
        if listed == Err(McpError::Unauthorized) && link.held.has_token().await {
            self.authorize(link, Some(seen_token)).await;
            listed = link.server.tools().await;
        }
        let error = match listed {
            Err(McpError::Unauthorized) => Some(self.unauthorized(link).await),
            Err(error) => Some(kind(error)),
            Ok(_) => None,
        };
        let (changed, answer) = {
            let mut seen = link.seen();
            seen.at = Some(Instant::now());
            let changed = seen.error != error;
            seen.error = error;
            let answer = match listed {
                Ok(tools) => {
                    seen.tools = Some(tools.into());
                    seen.failing_since = None;
                    Ok(())
                }
                Err(failed) => {
                    // Refusing is not a moment that passes.
                    if error != Some(ConnectorError::Offline) {
                        seen.tools = None;
                    }
                    seen.failing_since.get_or_insert_with(Instant::now);
                    Err(failed)
                }
            };
            (changed, answer)
        };
        if changed {
            self.tell(Event::Connectors);
        }
        answer
    }

    /// What it means that a connector asks who is calling.
    async fn unauthorized(&self, link: &Link) -> ConnectorError {
        if link.typed_key {
            return ConnectorError::Refused;
        }
        match link.held.login.lock().await.as_ref() {
            // Whoever renews it is out: the sign-in stands, and the next use tries again.
            Some(login) if login.tokens.is_some() && link.held.unreached() => {
                return ConnectorError::Offline;
            }
            Some(login) if login.lost || login.tokens.is_some() => {
                return ConnectorError::SignInAgain;
            }
            // The person left it.
            Some(_) => return ConnectorError::SignIn,
            None => {}
        }
        // A program never asks who is calling.
        let Some(address) = link.address.clone() else {
            return ConnectorError::Refused;
        };
        let challenge = link.server.challenge();
        let oauth = Oauth::new(self.connectors.guarded.clone(), address);
        match oauth.discover(challenge.as_ref()).await {
            Ok(_) => ConnectorError::SignIn,
            Err(_) => ConnectorError::Refused,
        }
    }

    /// Uses a tool of a connector. What goes wrong is told as the answer of the tool.
    pub(crate) async fn use_tool(
        self: &Arc<Self>,
        link: &Arc<Link>,
        tool: &str,
        arguments: &Value,
    ) -> ToolReply {
        match self.store.use_connector(link.id.clone(), now()).await {
            Ok(true) => {}
            Ok(false) => {
                return ToolReply::failed(format!(
                    "{}: it was used as many times this month as the person allows.",
                    link.name
                ));
            }
            Err(error) => log("could not count the use of a connector", &error),
        }
        let server = match &link.server {
            Server::Mcp(server) => server,
            Server::Keyed(server) => return self.read_by_key(link, server, tool, arguments).await,
            Server::Program(server) => {
                let done = server.call(tool, arguments).await;
                return done.unwrap_or_else(|failed| {
                    ToolReply::failed(format!("{}: {failed}.", link.name))
                });
            }
        };
        let seen_token = self.authorize(link, None).await;
        let mut done = server.call(tool, arguments).await;
        // Nothing was done, so it is safe to ask again.
        if done == Err(McpError::Unauthorized) && link.held.has_token().await {
            self.authorize(link, Some(seen_token)).await;
            done = server.call(tool, arguments).await;
        }
        let failed = match done {
            Ok(reply) => return reply,
            Err(error) => error,
        };
        if failed == McpError::Unauthorized {
            let error = self.unauthorized(link).await;
            if matches!(error, ConnectorError::SignIn | ConnectorError::SignInAgain) {
                if let Err(error) = self.lost(link, error).await {
                    log("could not note what a connector said", &error);
                }
                return ToolReply::failed(signed_out_note(&link.name));
            }
        }
        ToolReply::failed(format!("{}: {failed}.", link.name))
    }

    /// Reads a service by its key. A key refused is kept to be shown, until it is taken again.
    async fn read_by_key(
        self: &Arc<Self>,
        link: &Arc<Link>,
        server: &KeyedServer,
        tool: &str,
        arguments: &Value,
    ) -> ToolReply {
        let (mut reply, problem) = server.call(tool, arguments).await;
        if reply.ok || problem.is_some_and(KeyedProblem::is_of_the_key) {
            let error = (!reply.ok).then_some(ConnectorError::Refused);
            let changed = std::mem::replace(&mut link.seen().error, error) != error;
            if changed {
                self.note(link.id.clone(), link).await;
                self.tell(Event::Connectors);
            }
        }
        if !reply.ok {
            reply.text = format!("{}: {}", link.name, reply.text);
        }
        reply
    }

    /// Takes the tools away from a link that has to be signed in again.
    async fn lost(
        self: &Arc<Self>,
        link: &Arc<Link>,
        error: ConnectorError,
    ) -> Result<(), CoreError> {
        {
            let mut seen = link.seen();
            seen.error = Some(error);
            seen.tools = None;
            seen.at = Some(Instant::now());
            seen.failing_since.get_or_insert_with(Instant::now);
        }
        self.note(link.id.clone(), link).await;
        self.tell(Event::Connectors);
        Ok(())
    }

    /// Notes that the person left, or was never in.
    pub(crate) async fn signed_out(
        self: &Arc<Self>,
        id: &ConnectorId,
        error: ConnectorError,
    ) -> Result<(), CoreError> {
        let link = self.connectors.links().get(id).cloned();
        match link {
            Some(link) => {
                link.install().await;
                self.lost(&link, error).await
            }
            None => {
                self.store
                    .note_connector(id.clone(), None, Some(error))
                    .await?;
                Ok(())
            }
        }
    }

    /// Asks a connector the person just signed in to for its tools.
    pub(crate) async fn signed_in(
        self: &Arc<Self>,
        connector: &Connector,
    ) -> Result<(), CoreError> {
        if !connector.on {
            self.store
                .note_connector(connector.id.clone(), None, None)
                .await?;
            return Ok(());
        }
        let link = self.link_of(connector).await?;
        self.connectors
            .set(connector.id.clone(), Some(Arc::clone(&link)));
        link.install().await;
        // What went wrong is kept with the link, and shown.
        let _ = self.ask(&link).await;
        self.note(connector.id.clone(), &link).await;
        Ok(())
    }

    /// What the agents are told of a connector they have that needs the person to sign in.
    pub(crate) fn signed_out_brief(&self, id: &ConnectorId) -> Option<String> {
        let link = self.connectors.links().get(id).cloned()?;
        link.needs_sign_in()
            .then(|| format!("\n\n{}", signed_out_note(&link.name)))
    }

    /// Asks a connector for its tools in the background, unless that is being done.
    fn refresh(self: &Arc<Self>, id: ConnectorId, link: Arc<Link>) {
        if link.asking.swap(true, Ordering::AcqRel) {
            return;
        }
        let inner = Arc::clone(self);
        self.connectors.spawn(async move {
            // What went wrong is kept with the link.
            let _ = inner.ask(&link).await;
            link.asking.store(false, Ordering::Release);
            inner.note(id, &link).await;
        });
    }

    /// Writes what a link saw, unless the connector was changed or removed meanwhile.
    pub(crate) async fn note(self: &Arc<Self>, id: ConnectorId, link: &Arc<Link>) {
        let _saving = self.connectors.saving.lock().await;
        let current = self.connectors.links().get(&id).cloned();
        if !current.is_some_and(|current| Arc::ptr_eq(&current, link)) {
            return;
        }
        let (tools, error) = {
            let seen = link.seen();
            // With an error, the settings show that and not a number.
            let tools = seen.tools.as_ref().filter(|_| seen.error.is_none());
            (tools.map(|tools| count(tools)), seen.error)
        };
        match self.store.note_connector(id.clone(), tools, error).await {
            Ok(before) => self.tell_of_an_ended_entry(id, link, before, error),
            Err(error) => log("could not note what a connector said", &error),
        }
    }

    /// Tells once, to whoever may enter again, that an entry ended.
    fn tell_of_an_ended_entry(
        self: &Arc<Self>,
        id: ConnectorId,
        link: &Link,
        before: Option<ConnectorError>,
        now: Option<ConnectorError>,
    ) {
        let was_in = !matches!(
            before,
            Some(ConnectorError::SignIn | ConnectorError::SignInAgain)
        );
        if now == Some(ConnectorError::SignInAgain) && was_in {
            let inner = Arc::clone(self);
            let name = link.name.clone();
            self.connectors.spawn(async move {
                match inner.connector(&id).await {
                    Ok(connector) => inner.notices.happened(Happened::SignInEnded {
                        name,
                        person: connector.owner.unwrap_or_else(PersonId::owner),
                    }),
                    Err(error) => log("could not tell of an entry that ended", &error),
                }
            });
        }
    }

    /// The tools of a connector for a turn that begins. None when it is off or does not answer.
    /// Only a list never read is waited for, and only when `wait`.
    pub(crate) async fn tools_of(
        self: &Arc<Self>,
        id: &ConnectorId,
        wait: bool,
    ) -> Option<(Arc<Link>, Arc<[McpTool]>)> {
        let link = self.connectors.links().get(id).cloned()?;
        let kept_for = self.connectors.kept_for;
        let (tools, age, failed) = {
            let seen = link.seen();
            let age = seen.at.map(|at| at.elapsed());
            (seen.offered(kept_for), age, seen.error.is_some())
        };
        let mut stale_after = self.connectors.stale_after;
        if failed {
            stale_after = stale_after.min(RETRY_AFTER);
        }
        if !link.server.only_looks() && age.is_some_and(|age| age >= stale_after) {
            self.refresh(id.clone(), Arc::clone(&link));
        }
        if let Some(tools) = tools {
            return Some((link, tools));
        }
        if age.is_some() || !wait {
            return None;
        }
        // Not given up when the turn stops waiting, so that the next one has it.
        self.refresh(id.clone(), Arc::clone(&link));
        let listed = async {
            while link.asking.load(Ordering::Acquire) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let _ = timeout(FIRST_LOOK, listed).await;
        let tools = link.seen().offered(kept_for)?;
        Some((link, tools))
    }
}

fn signed_out_note(name: &str) -> String {
    format!(
        "The connector {name} is not signed in, so its tools are not available. Only the person \
         can sign in, in the store."
    )
}

fn count(tools: &[McpTool]) -> u32 {
    u32::try_from(tools.len()).unwrap_or(u32::MAX)
}

/// What the key of a connector is sealed under. No secret nor engine key can have it.
pub(crate) fn key_id(id: &ConnectorId) -> String {
    format!("connector:{id}")
}

pub(crate) fn address(text: &str) -> Result<Address, CoreError> {
    Address::parse(text).map_err(|_| CoreError::Invalid("this address cannot be used"))
}

/// Whose a new connector is and where it came from. One already there keeps both.
#[derive(Debug, Default)]
pub(crate) struct Whose {
    pub(crate) owner: Option<PersonId>,
    pub(crate) service: Option<String>,
}

impl Core {
    /// Every linked app `person` sees with how often it was used this month, and its limit.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connector_uses(&self, person: PersonId) -> Result<Vec<ConnectorUse>, CoreError> {
        Ok(self.inner.store.connector_uses(person, now()).await?)
    }

    /// The most times a month a linked app is to be used, or any number.
    ///
    /// # Errors
    ///
    /// Fails when there is no such app.
    pub async fn limit_connector(
        &self,
        id: ConnectorId,
        limit: Option<u32>,
    ) -> Result<(), CoreError> {
        self.inner.of_the_owners(&id).await?;
        Ok(self.inner.store.limit_connector(id, limit).await?)
    }

    /// Every connector, as last seen.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connectors(&self) -> Result<Vec<Connector>, CoreError> {
        Ok(self.inner.store.connectors().await?)
    }

    /// Creates or changes a connector. Without a key, keeps the one it has, unless the address
    /// changed: a key never goes to another place. One that is turned on is asked first.
    ///
    /// # Errors
    ///
    /// Fails when the name, address or key cannot be used, the name is taken or the address does
    /// not answer.
    pub async fn put_connector(
        &self,
        id: ConnectorId,
        name: &str,
        address: &str,
        key: Option<Secret>,
        on: bool,
    ) -> Result<(), CoreError> {
        self.put_by_owner(id, name, address, key, on, None).await
    }

    /// [`Core::put_connector`] of a service that is only looked at, by its key. One that has no
    /// `by_key` keeps the kind it was.
    ///
    /// # Errors
    ///
    /// As [`Core::put_connector`], and when the address is not one of the web over https, there
    /// is no key, or something of what may be read cannot be used.
    pub async fn put_keyed_connector(
        &self,
        id: ConnectorId,
        name: &str,
        address: &str,
        key: Option<Secret>,
        on: bool,
        by_key: ByKey,
    ) -> Result<(), CoreError> {
        by_key.check().map_err(CoreError::Invalid)?;
        let by_key = serde_json::to_string(&by_key)
            .map_err(|_| CoreError::Invalid("what may be read of it cannot be used"))?;
        self.put_by_owner(id, name, address, key, on, Some(by_key))
            .await
    }

    /// A connector added by its address: the house's, which only the owner puts.
    async fn put_by_owner(
        &self,
        id: ConnectorId,
        name: &str,
        address: &str,
        key: Option<Secret>,
        on: bool,
        by_key: Option<String>,
    ) -> Result<(), CoreError> {
        self.inner.of_the_owners(&id).await?;
        let keyed = by_key.is_some();
        let asked = Asked {
            key,
            on,
            by_key,
            ..Asked::default()
        };
        let connectors = self.inner.store.connectors().await?;
        let program = connectors
            .iter()
            .any(|one| one.id == id && one.program.is_some());
        // Its site is looked at once, and again only when it leads elsewhere. One read by its key
        // is asked for nothing but what the person declared.
        let spared = connectors.iter().any(|one| {
            one.id == id && (one.by_key.is_some() || one.address == address.trim() && one.icon)
        });
        self.write_connector(id.clone(), name, address, asked)
            .await?;
        if !keyed && !program && !spared {
            self.inner.fetch_icon(id, address.trim().to_owned());
        }
        Ok(())
    }

    /// Creates or changes a connector of the store, which is on and signs in.
    pub(crate) async fn keep_connector(
        &self,
        id: ConnectorId,
        name: &str,
        address: &str,
        key: Option<Secret>,
        whose: Whose,
    ) -> Result<(), CoreError> {
        let asked = Asked {
            key,
            on: true,
            whose,
            ..Asked::default()
        };
        self.write_connector(id, name, address, asked).await
    }

    async fn write_connector(
        &self,
        id: ConnectorId,
        name: &str,
        address: &str,
        asked: Asked,
    ) -> Result<(), CoreError> {
        let Asked {
            key,
            on,
            by_key,
            program,
            whose,
        } = asked;
        let inner = &self.inner;
        let name = named(name)?;
        let address = address.trim().to_owned();
        let connectors = inner.store.connectors().await?;
        let before = connectors.iter().find(|one| one.id == id).cloned();
        let Whose { owner, service } = match &before {
            Some(one) => Whose {
                owner: one.owner.clone(),
                service: one.service.clone(),
            },
            None => whose,
        };
        let taken = |one: &Connector| {
            one.id != id && one.owner == owner && one.name.eq_ignore_ascii_case(&name)
        };
        if connectors.iter().any(taken) {
            return Err(StoreError::Taken.into());
        }
        let program = program.or_else(|| before.as_ref().and_then(|one| one.program.clone()));
        // A program leads nowhere, and takes no key.
        let parsed = match program {
            Some(_) if address.is_empty() && key.is_none() => None,
            Some(_) => return Err(CoreError::Invalid("a program has no address and no key")),
            None => Some(self::address(&address)?),
        };
        let kept = before.clone().filter(|one| one.address == address);
        let typed = inner
            .accounts
            .seal_typed(&key_id(&id), key.as_ref(), LONGEST_KEY)?;
        // An empty one keeps what there is.
        let key = typed
            .flatten()
            .or_else(|| kept.as_ref().and_then(|kept| kept.key.clone()));
        if key.is_some() && parsed.is_some_and(|parsed| !parsed.may_carry_a_key()) {
            return Err(CoreError::Invalid(
                "a key only goes over https, or to this machine or a private network",
            ));
        }
        // A token is only good at the address it was made for, and a key takes its place.
        let keeps_login = kept.is_some() && key.is_none();
        let held = if keeps_login {
            inner.held(&id, &address).await
        } else {
            Arc::new(Held::new(address.clone(), None))
        };
        let mut connector = Connector {
            id: id.clone(),
            name,
            address,
            key,
            on,
            tools: kept.as_ref().and_then(|kept| kept.tools),
            error: kept.as_ref().and_then(|kept| kept.error),
            signed_in: false,
            by_key: by_key.or_else(|| before.as_ref().and_then(|one| one.by_key.clone())),
            owner,
            service,
            icon: false,
            program,
        };
        // Of a service read by its key, one that is off is checked all the same.
        let link = match on || connector.by_key.is_some() {
            true => Some(inner.link(&connector, Arc::clone(&held)).await?),
            false => None,
        };
        let link = if let Some(link) = link.filter(|_| on) {
            // Refusing is an answer, kept to be shown. Silence is not one.
            let silent = match &link.server {
                Server::Keyed(server) => {
                    let tried = server.check().await;
                    let problem = tried.first().and_then(|(_, problem)| *problem);
                    let refused = problem.is_some_and(KeyedProblem::is_of_the_key);
                    link.known(refused.then_some(ConnectorError::Refused));
                    matches!(problem, Some(KeyedProblem::Offline | KeyedProblem::Slow))
                }
                Server::Mcp(_) | Server::Program(_) => {
                    inner.ask(&link).await.map_err(kind) == Err(ConnectorError::Offline)
                }
            };
            if silent {
                return Err(CoreError::Offline);
            }
            let seen = link.seen();
            connector.tools = seen.tools.as_ref().map(|tools| count(tools));
            connector.error = seen.error;
            drop(seen);
            Some(link)
        } else {
            None
        };
        if before.is_some() && !keeps_login {
            inner.forget_login(&id).await?;
        }
        inner.connectors.hold(&id, held);
        let _saving = inner.connectors.saving.lock().await;
        inner.store.put_connector(connector).await?;
        inner.connectors.set(id, link);
        Ok(())
    }

    /// A program of this computer, which only the owner puts.
    pub(crate) async fn put_program(
        &self,
        id: ConnectorId,
        name: &str,
        written: String,
        on: bool,
    ) -> Result<(), CoreError> {
        self.inner.of_the_owners(&id).await?;
        let asked = Asked {
            on,
            program: Some(written),
            ..Asked::default()
        };
        self.write_connector(id, name, "", asked).await
    }

    /// Removes a connector, also from the agents that used it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_connector(&self, id: ConnectorId) -> Result<(), CoreError> {
        self.inner.of_the_owners(&id).await?;
        self.drop_connector(id).await
    }

    pub(crate) async fn drop_connector(&self, id: ConnectorId) -> Result<(), CoreError> {
        self.inner.forget_login(&id).await?;
        let _saving = self.inner.connectors.saving.lock().await;
        self.inner.store.remove_connector(id.clone()).await?;
        self.inner.connectors.forget(&id);
        Ok(())
    }
}

/// What a connector is to be.
#[derive(Default)]
struct Asked {
    key: Option<Secret>,
    on: bool,
    by_key: Option<String>,
    program: Option<String>,
    whose: Whose,
}

impl Inner {
    /// Refuses the account of somebody else, which the owner neither sees nor changes.
    pub(crate) async fn of_the_owners(&self, id: &ConnectorId) -> Result<(), CoreError> {
        let owner = PersonId::owner();
        let connectors = self.store.connectors().await?;
        let found = connectors.iter().find(|one| one.id == *id);
        match found.is_none_or(|one| one.reached_by(&owner)) {
            true => Ok(()),
            false => Err(StoreError::NotFound("connector").into()),
        }
    }
}
