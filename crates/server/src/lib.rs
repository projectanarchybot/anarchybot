//! Puts the team behind HTTP and a WebSocket, only for this machine.

mod access;
mod connection;
mod files;
mod http;
mod hub;
mod session;
mod wire;
mod workspace;

use std::{
    fs::DirBuilder,
    net::Ipv4Addr,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anarchy_core::{Core, Settings};
use anarchy_store::{Project, Store};
use anyhow::{Context, Result};
use axum::serve::ListenerExt;
use tokio::{net::TcpListener, task::JoinHandle, time::timeout};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

pub use anarchy_core::Programs;

use access::Access;
use hub::Hub;

pub const PING_EVERY: Duration = Duration::from_secs(20);
const DATABASE: &str = "anarchy.db";
/// Turns running together. Each one may hold a process of its own.
const TURNS_AT_ONCE: usize = 4;
/// How long the connections have to end when the server stops.
const GOODBYE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone)]
pub struct Config {
    /// 0 picks a free one.
    pub port: u16,
    /// Where the database and the access secret are kept.
    pub data: PathBuf,
    /// The folder the agents work in.
    pub project: PathBuf,
    /// The built files of the screen.
    pub web: PathBuf,
    pub programs: Programs,
    /// How often an open tab is asked for a sign of life. [`PING_EVERY`] unless testing.
    pub ping_every: Duration,
}

/// What the parts of a running server share.
pub(crate) struct App {
    core: Core,
    hub: Arc<Hub>,
    access: Access,
    project: Project,
    web: PathBuf,
    /// Tells this run of the server from any other.
    run: String,
    tabs: TaskTracker,
    ping_every: Duration,
}

/// A server that is listening. [`Server::shutdown`] stops it in order.
pub struct Server {
    app: Arc<App>,
    stop: CancellationToken,
    serving: JoinHandle<std::io::Result<()>>,
    background: [JoinHandle<()>; 2],
}

impl Server {
    /// # Errors
    ///
    /// Fails when the data folder, the database, the project or the port cannot be used.
    pub async fn start(config: Config) -> Result<Self> {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&config.data)
            .context("could not create the data folder")?;
        // Opened first: it also keeps a second server away from the same data.
        let store = Store::open(&config.data.join(DATABASE)).context("could not open the data")?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, config.port))
            .await
            .with_context(|| format!("could not listen on port {}", config.port))?;
        let access = Access::load(&config.data, listener.local_addr()?.port())?;
        let settings = Settings {
            programs: config.programs,
            turns_at_once: TURNS_AT_ONCE,
        };
        let (core, events) = Core::start_watched(store, settings).await?;
        let project = project(&core, &config.project).await?;

        let hub = Hub::new();
        let stop = CancellationToken::new();
        let changes = hub.changes();
        let following = tokio::spawn({
            let (hub, stop) = (Arc::clone(&hub), stop.clone());
            async move { hub.follow(events, stop).await }
        });
        let app = Arc::new(App {
            core,
            hub,
            access,
            project,
            web: config.web,
            run: uuid::Uuid::new_v4().simple().to_string(),
            tabs: TaskTracker::new(),
            ping_every: config.ping_every,
        });
        app.hub.show_workspace(workspace::read(&app).await?);
        let keeping = tokio::spawn(workspace::keep_current(
            Arc::clone(&app),
            changes,
            stop.clone(),
        ));

        let listener = listener.tap_io(|stream| {
            // Without it, small frames wait for one another.
            if let Err(error) = stream.set_nodelay(true) {
                tracing::warn!(%error, "could not turn off the delay of a connection");
            }
        });
        let serving = axum::serve(listener, http::router(Arc::clone(&app)))
            .with_graceful_shutdown(stop.clone().cancelled_owned());
        Ok(Self {
            app,
            stop,
            serving: tokio::spawn(async move { serving.await }),
            background: [following, keeping],
        })
    }

    /// What to open in the browser.
    #[must_use]
    pub fn link(&self) -> String {
        self.app.access.link()
    }

    /// Tells the open tabs to close, cuts the running turns and closes the database.
    pub async fn shutdown(mut self) {
        self.app.hub.close();
        self.app.tabs.close();
        self.stop.cancel();
        let ended = async {
            let _ = (&mut self.serving).await;
            self.app.tabs.wait().await;
        };
        if timeout(GOODBYE, ended).await.is_err() {
            tracing::warn!("some connections did not end in time");
            self.serving.abort();
        }
        for task in self.background {
            // Failing means it panicked, and then it holds nothing anymore.
            let _ = task.await;
        }
        if let Some(app) = Arc::into_inner(self.app) {
            app.core.shutdown().await;
        }
    }
}

/// The project of a folder, added when not known yet.
async fn project(core: &Core, folder: &Path) -> Result<Project> {
    let unusable = || format!("{} cannot be used as the project", folder.display());
    let path = tokio::fs::canonicalize(folder)
        .await
        .with_context(unusable)?
        .into_os_string()
        .into_string()
        .ok()
        .with_context(unusable)?;
    let known = core.projects().await?;
    match known.into_iter().find(|project| project.path == path) {
        Some(project) => Ok(project),
        None => core.add_project(&path).await.with_context(unusable),
    }
}
