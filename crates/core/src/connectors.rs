//! The connectors the person adds, and what is kept in memory of each one that is on: its session
//! and the list of its tools, so that a turn never waits for one that does not answer.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_store::{Connector, ConnectorError, ConnectorId, StoreError};
use anarchy_tools::{Address, Http, McpError, McpServer, McpTool, text::is_hidden};
use tokio::{
    task::JoinSet,
    time::{Instant, timeout},
};
use zeroize::Zeroizing;

use crate::{Core, CoreError, Inner, log, vault::Secret};

/// A list older than this is asked for again, while the old one goes on being used.
const STALE_AFTER: Duration = Duration::from_secs(5 * 60);
/// A connector that did not answer is tried again after this.
const RETRY_AFTER: Duration = Duration::from_secs(30);
/// How long a turn waits for a list that was never read.
const FIRST_LOOK: Duration = Duration::from_secs(3);
const LONGEST_NAME: usize = 40;
const LONGEST_KEY: usize = 4_000;

/// A connector that is on.
pub(crate) struct Link {
    pub(crate) name: String,
    pub(crate) server: McpServer,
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
    /// Empty while the connector does not answer.
    tools: Option<Arc<[McpTool]>>,
    error: Option<ConnectorError>,
    at: Option<Instant>,
}

impl Link {
    fn new(name: String, server: McpServer) -> Self {
        Self {
            name,
            server,
            seen: Mutex::default(),
            asking: AtomicBool::new(false),
        }
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        // Nothing done under this lock can panic.
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks for the list and keeps what came of it.
    async fn ask(&self) -> Result<(), McpError> {
        let listed = self.server.tools().await;
        let mut seen = self.seen();
        seen.at = Some(Instant::now());
        match listed {
            Ok(tools) => {
                seen.tools = Some(tools.into());
                seen.error = None;
                Ok(())
            }
            Err(error) => {
                seen.tools = None;
                seen.error = Some(kind(error));
                Err(error)
            }
        }
    }
}

fn kind(error: McpError) -> ConnectorError {
    match error {
        McpError::Refused => ConnectorError::Refused,
        McpError::Offline | McpError::Unreadable => ConnectorError::Offline,
    }
}

/// The links, and what is being asked of them.
#[derive(Debug)]
pub(crate) struct Connectors {
    pub(crate) http: Http,
    links: Mutex<HashMap<ConnectorId, Arc<Link>>>,
    asking: Mutex<JoinSet<()>>,
}

impl Connectors {
    pub(crate) fn new(http: Http) -> Self {
        Self {
            http,
            links: Mutex::default(),
            asking: Mutex::default(),
        }
    }

    fn links(&self) -> MutexGuard<'_, HashMap<ConnectorId, Arc<Link>>> {
        // Nothing done under this lock can panic.
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, id: ConnectorId, link: Option<Arc<Link>>) {
        let mut links = self.links();
        match link {
            Some(link) => links.insert(id, link),
            None => links.remove(&id),
        };
    }

    /// Gives up what is being asked.
    pub(crate) async fn stop(&self) {
        let mut asking = {
            // Nothing done under this lock can panic.
            let mut asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *asking)
        };
        asking.shutdown().await;
    }
}

impl Inner {
    /// Links the connectors that are on and asks each for its tools, without waiting.
    pub(crate) async fn load_connectors(self: &Arc<Self>) -> Result<(), CoreError> {
        for connector in self.store.connectors().await? {
            if !connector.on {
                continue;
            }
            match self.link(&connector) {
                Ok(link) => {
                    self.connectors
                        .set(connector.id.clone(), Some(Arc::clone(&link)));
                    self.refresh(connector.id, link);
                }
                Err(error) => log("could not use a connector", &error),
            }
        }
        Ok(())
    }

    fn link(&self, connector: &Connector) -> Result<Arc<Link>, CoreError> {
        let key = match &connector.key {
            Some(sealed) => {
                let vault = self.accounts.vault()?;
                Some(vault.unseal(&key_id(&connector.id), sealed)?)
            }
            None => None,
        };
        let address = address(&connector.address)?;
        let key = key.map(|key| Zeroizing::new(key.expose().to_owned()));
        let server = McpServer::new(self.connectors.http.clone(), address, key);
        Ok(Arc::new(Link::new(connector.name.clone(), server)))
    }

    /// Asks a connector for its tools in the background, unless that is being done.
    fn refresh(self: &Arc<Self>, id: ConnectorId, link: Arc<Link>) {
        if link.asking.swap(true, Ordering::AcqRel) {
            return;
        }
        let inner = Arc::clone(self);
        let mut asking = self
            .connectors
            .asking
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        while asking.try_join_next().is_some() {}
        asking.spawn(async move {
            // What went wrong is kept with the link.
            let _ = link.ask().await;
            link.asking.store(false, Ordering::Release);
            inner.note(id, &link).await;
        });
    }

    async fn note(&self, id: ConnectorId, link: &Link) {
        let (tools, error) = {
            let seen = link.seen();
            let tools = seen.tools.as_ref();
            (tools.map(|tools| count(tools)), seen.error)
        };
        if let Err(error) = self.store.note_connector(id, tools, error).await {
            log("could not note what a connector said", &error);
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
        let (tools, age, failed) = {
            let seen = link.seen();
            let age = seen.at.map(|at| at.elapsed());
            (seen.tools.clone(), age, seen.error.is_some())
        };
        let stale_after = if failed { RETRY_AFTER } else { STALE_AFTER };
        if age.is_some_and(|age| age >= stale_after) {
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
        let tools = link.seen().tools.clone()?;
        Some((link, tools))
    }
}

fn count(tools: &[McpTool]) -> u32 {
    u32::try_from(tools.len()).unwrap_or(u32::MAX)
}

/// What the key of a connector is sealed under. No secret nor engine key can have it.
fn key_id(id: &ConnectorId) -> String {
    format!("connector:{id}")
}

fn address(text: &str) -> Result<Address, CoreError> {
    Address::parse(text).map_err(|_| CoreError::Invalid("this address cannot be used"))
}

impl Core {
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
        let inner = &self.inner;
        let name = name.trim().to_owned();
        if !(1..=LONGEST_NAME).contains(&name.chars().count()) || name.contains(is_hidden) {
            return Err(CoreError::Invalid("this name cannot be used"));
        }
        let address = address.trim().to_owned();
        self::address(&address)?;
        let connectors = inner.store.connectors().await?;
        let taken = |one: &&Connector| one.id != id && one.name.eq_ignore_ascii_case(&name);
        if connectors.iter().any(|one| taken(&one)) {
            return Err(StoreError::Taken.into());
        }
        let kept = connectors
            .into_iter()
            .find(|one| one.id == id && one.address == address);
        let key = match key {
            Some(key) if !key.expose().is_empty() => {
                let value = key.expose();
                if value.len() > LONGEST_KEY || !value.bytes().all(|byte| byte.is_ascii_graphic()) {
                    return Err(CoreError::Invalid("this key cannot be used"));
                }
                Some(inner.accounts.vault()?.seal(&key_id(&id), &key)?)
            }
            _ => kept.as_ref().and_then(|kept| kept.key.clone()),
        };
        let mut connector = Connector {
            id: id.clone(),
            name,
            address,
            key,
            on,
            tools: kept.as_ref().and_then(|kept| kept.tools),
            error: kept.and_then(|kept| kept.error),
        };
        let link = if on {
            let link = inner.link(&connector)?;
            // Refusing the key is an answer, kept to be shown. Silence is not one.
            if link.ask().await.map_err(kind) == Err(ConnectorError::Offline) {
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
        inner.store.put_connector(connector).await?;
        inner.connectors.set(id, link);
        Ok(())
    }

    /// Removes a connector, also from the agents that used it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_connector(&self, id: ConnectorId) -> Result<(), CoreError> {
        self.inner.store.remove_connector(id.clone()).await?;
        self.inner.connectors.set(id, None);
        Ok(())
    }
}
