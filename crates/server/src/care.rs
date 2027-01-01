//! What keeps the server well: what the owner asks about it, and what it looks at by itself.

use std::{
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use anarchy_core::{CopiesState, CoreError, Installed, ToolState, VoiceState, Who};
use anarchy_store::{
    AgentId, AppAsk, AppKey, CareAlone, ConnectorId, ConnectorUse, Engine, RestorePoint,
    StoreError, earliest,
};
use anarchy_tools::Address;
use serde::Serialize;
use tokio::time::{Instant, sleep};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    App,
    anywhere::Sensitive,
    apps, cards, carrying, checkup,
    elsewhere::{self, CopyKey, carried::Shut},
    errors, fixing, going_back,
    happened::{Mark, What},
    now, pulse, removal,
    session::Session,
    space,
    wire::{CareCommand, Payload},
};

/// How often the disk is looked at.
const LOOK_EVERY: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// Newer versions of the tools are asked for only once the server settled.
const SETTLED: Duration = Duration::from_secs(10 * 60);

/// What is answered to a [`CareCommand`].
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum Care {
    Space(space::Space),
    Moments(Moments),
    /// What going back to a moment leaves out, and who is using the server now.
    Ahead {
        /// The moment, or when the copy opened was made.
        at: i64,
        messages: i64,
        files: i64,
        /// When the first of what leaves was.
        first: Option<i64>,
        people: usize,
    },
    /// Why the file brought does not open.
    Shut {
        why: Shut,
    },
    Download {
        address: String,
    },
    ToolsInDay(ToolsInDay),
    Extras {
        extras: Vec<Installed>,
    },
    Alone {
        on: bool,
        space: bool,
    },
    Checkup(checkup::Checkup),
    Apps(Apps),
    /// The one time a key is shown.
    MadeKey {
        key: String,
        /// Where the app is to ask.
        address: String,
    },
    AppAsks {
        asks: Vec<Asked>,
    },
    ConnectorUses {
        uses: Vec<Used>,
    },
    Copies(CopiesState),
    CopiesThere(elsewhere::Found),
    Restore {
        #[serde(skip_serializing_if = "Option::is_none")]
        restore: Option<elsewhere::Restore>,
    },
    Figures {
        /// The one time it is shown, when the numbers were just turned on.
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        address: String,
    },
    Report {
        text: String,
    },
    Fixing(fixing::Run),
    Removal {
        removal: Option<removal::Shown>,
    },
    /// The newest first.
    Happened {
        marks: Vec<Mark>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Moments {
    points: Vec<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    earliest: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    went: Option<going_back::Went>,
}

#[derive(Debug, Serialize)]
struct Point {
    at: i64,
    name: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct ToolsInDay {
    on: bool,
    tools: Vec<Tool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Tool {
    engine: Engine,
    version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    changed_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    failed: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Apps {
    keys: Vec<Key>,
}

#[derive(Debug, Serialize)]
struct Key {
    id: String,
    name: String,
    bots: Vec<AgentId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Asked {
    number: i64,
    at: i64,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    conversation_id: Option<anarchy_store::ConversationId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bot: Option<AgentId>,
    refused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    took_ms: Option<i64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Used {
    id: ConnectorId,
    name: String,
    calls: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<u32>,
}

impl From<RestorePoint> for Point {
    fn from(point: RestorePoint) -> Self {
        Self {
            at: point.at,
            name: point.name,
        }
    }
}

impl From<ToolState> for Tool {
    fn from(tool: ToolState) -> Self {
        Self {
            engine: tool.engine,
            version: tool.version,
            changed_at: tool.changed_at,
            failed: tool.failed,
        }
    }
}

impl From<AppKey> for Key {
    fn from(key: AppKey) -> Self {
        Self {
            id: key.id,
            name: key.name,
            bots: key.bots,
            until: key.until,
        }
    }
}

impl From<AppAsk> for Asked {
    fn from(ask: AppAsk) -> Self {
        Self {
            number: ask.number,
            at: ask.at,
            text: ask.text,
            conversation_id: ask.conversation_id,
            bot: ask.bot,
            refused: ask.refused,
            took_ms: ask.took_ms,
        }
    }
}

impl From<ConnectorUse> for Used {
    fn from(used: ConnectorUse) -> Self {
        Self {
            id: used.id,
            name: used.name,
            calls: used.calls,
            limit: used.limit,
        }
    }
}

impl Session {
    /// Measuring and checking take a while.
    pub(crate) fn care(&self, request: u64, command: CareCommand) {
        // From outside the computer of the server, removing it takes entering again.
        if let CareCommand::RemoveServer { code, .. } = &command
            && let Err(refused) = self.prove(code.clone(), Sensitive::RemoveServer)
        {
            return self.answer(request, Err(refused));
        }
        self.later(request, |app, who| async move {
            asked(&app, &who, command).await.map(Payload::Care)
        });
    }
}

/// Does what was asked, and tells how things stand after it.
async fn asked(app: &Arc<App>, who: &Who, command: CareCommand) -> Result<Care, CoreError> {
    let core = &app.core;
    match command {
        CareCommand::Space => space_of(app).await,
        CareCommand::RemoveServer { name, copy, .. } => {
            removal::ask(app, &name, copy).await?;
            Ok(Care::Removal {
                removal: app.removal.shown(),
            })
        }
        CareCommand::GiveUpRemoval => {
            app.removal.give_up()?;
            app.hub.mark_changed();
            Ok(Care::Removal {
                removal: app.removal.shown(),
            })
        }
        CareCommand::Fix => Ok(Care::Fixing(fixing::begin(app))),
        CareCommand::Fixing => Ok(Care::Fixing(fixing::state(app).clone())),
        CareCommand::Happened => {
            let mut marks = app.history.read();
            marks.reverse();
            Ok(Care::Happened { marks })
        }
        CareCommand::CleanSpace => {
            checkup::repair(app, who, checkup::Check::Disk).await?;
            space_of(app).await
        }
        CareCommand::Moments => moments(app).await,
        CareCommand::GoBack { at } => {
            let copies = app.backups.folder().to_owned();
            let reached = tokio::task::spawn_blocking(move || earliest(&copies)).await;
            let reached = reached.map_err(|_| StoreError::Stopped)??;
            if reached.is_none_or(|earliest| at < earliest) || at > now() {
                return Err(CoreError::Invalid("nothing is kept of that moment"));
            }
            going_back::ask(&app.data, at).map_err(StoreError::from)?;
            // What runs is cut: the database it writes to is about to be another.
            app.restart(true);
            moments(app).await
        }
        CareCommand::Ahead { at } => ahead(app, at).await,
        CareCommand::DownloadCopy { password } => Ok(Care::Download {
            address: app.carrying.address(who.browser.clone(), password)?,
        }),
        CareCommand::OpenCopy { password } => match carrying::open(app, password).await? {
            Ok(at) => ahead(app, at).await,
            Err(why) => Ok(Care::Shut { why }),
        },
        CareCommand::GoBackOpened => {
            if !app.data.join(going_back::OPENED).is_dir() {
                return Err(CoreError::Invalid("open the copy first"));
            }
            going_back::ask_for_opened(&app.data).map_err(StoreError::from)?;
            app.restart(true);
            moments(app).await
        }
        CareCommand::ToolsInDay => tools(app).await,
        CareCommand::AnswerCard { id, yes } => {
            cards::answer(app, who, id, yes).await?;
            Ok(extras(app))
        }
        CareCommand::RemoveExtra { key } => {
            core.remove_extra(&key)?;
            Ok(extras(app))
        }
        CareCommand::CareAlone => alone_said(app).await,
        CareCommand::SetCareAlone { on, space } => {
            core.set_care_alone(CareAlone { on, space }).await?;
            app.alone.begin_again();
            alone_said(app).await
        }
        CareCommand::SetToolsInDay { on } => {
            core.set_tools_in_day(on).await?;
            tools(app).await
        }
        CareCommand::Checkup => checked(app, who).await,
        CareCommand::Repair { check } => {
            checkup::repair(app, who, check).await?;
            checked(app, who).await
        }
        CareCommand::SetAwayAddress { address } => {
            let address = address.map(|written| written.trim().to_owned());
            let address = address.filter(|written| !written.is_empty());
            if let Some(written) = &address {
                let tested = app.tested_origin.as_deref();
                let may =
                    Address::parse(written).is_ok_and(|address| pulse::may_call(&address, tested));
                if !may {
                    return Err(CoreError::Invalid("give a public address of the web"));
                }
            }
            core.set_away_address(address).await?;
            app.pulse.unanswered.store(false, Ordering::Relaxed);
            app.pulse.changed.notify_one();
            checked(app, who).await
        }
        CareCommand::SetFigures { on } => {
            let made = if on {
                Some(apps::new_key().map_err(|_| CoreError::Crypto)?)
            } else {
                None
            };
            let (key, hash) = made.unzip();
            core.set_figures_key(hash).await?;
            app.figures.turn(on);
            Ok(Care::Figures {
                key,
                address: format!("{}/figures", app.access.address()),
            })
        }
        CareCommand::Report => {
            let mut about = vec![format!("started {}", errors::when(app.pulse.started))];
            about.extend(app.pulse.fall.map(|fall| {
                let (from, to) = (errors::when(fall.from), errors::when(fall.to));
                format!("last fall {from} to {to}")
            }));
            Ok(Care::Report {
                text: errors::report(&about),
            })
        }
        CareCommand::AppKeys => keys(app).await,
        CareCommand::MakeAppKey { name, bots, until } => {
            let (key, hash) = apps::new_key().map_err(|_| CoreError::Crypto)?;
            let kept = AppKey {
                id: Uuid::new_v4().to_string(),
                name,
                person: who.person.clone(),
                bots,
                until,
            };
            core.add_app_key(kept, hash).await?;
            Ok(Care::MadeKey {
                key,
                address: format!("{}/mcp", app.access.address()),
            })
        }
        CareCommand::RemoveAppKey { id } => {
            core.remove_app_key(id).await?;
            keys(app).await
        }
        CareCommand::AppAsks { id } => {
            let asks = core.app_asks(id).await?;
            Ok(Care::AppAsks {
                asks: asks.into_iter().map(Into::into).collect(),
            })
        }
        CareCommand::ConnectorUses => uses(app, who).await,
        CareCommand::LimitConnector { id, limit } => {
            core.limit_connector(id, limit).await?;
            uses(app, who).await
        }
        CareCommand::Copies => copies(app).await,
        CareCommand::CopyKey => Ok(Care::MadeKey {
            key: CopyKey::new_text().map_err(|_| CoreError::Crypto)?,
            address: String::new(),
        }),
        CareCommand::SetCopies(to) => {
            let typed = to.locked_with.as_ref();
            if typed.is_some_and(|key| CopyKey::read(key.expose()).is_none()) {
                return Err(CoreError::Invalid("the key of the copies has 64 letters"));
            }
            core.send_copies(to).await?;
            app.copies.wake();
            copies(app).await
        }
        CareCommand::CopyToServer { server, confirmed } => {
            elsewhere::choose(app, &server, confirmed).await?;
            copies(app).await
        }
        CareCommand::ShowCopiesKey { kept } => {
            let key = core.copies_key(kept).await?;
            let key = key.ok_or(CoreError::Invalid("there is no key of the copies here"))?;
            Ok(Care::MadeKey {
                key: key.expose().to_owned(),
                address: String::new(),
            })
        }
        CareCommand::StopCopies => {
            core.stop_copies().await?;
            app.copies.wake();
            copies(app).await
        }
        CareCommand::StopTakingCopies => {
            core.stop_taking_copies().await?;
            copies(app).await
        }
        CareCommand::LookForCopies => Ok(Care::CopiesThere(elsewhere::look_for(app).await?)),
        CareCommand::RestoreCopy { server } => {
            elsewhere::start(app, &server).await?;
            Ok(restore_state(app))
        }
        CareCommand::RestoreState => Ok(restore_state(app)),
        CareCommand::StopRestore => {
            app.copies.restoring.stop();
            Ok(restore_state(app))
        }
        CareCommand::AnswerCopyAsk { id, yes } => {
            elsewhere::answer(app, &id, yes)?;
            copies(app).await
        }
    }
}

fn extras(app: &App) -> Care {
    Care::Extras {
        extras: app.core.extras(),
    }
}

async fn alone_said(app: &App) -> Result<Care, CoreError> {
    let CareAlone { on, space } = app.core.care_alone().await?;
    Ok(Care::Alone { on, space })
}

async fn copies(app: &App) -> Result<Care, CoreError> {
    Ok(Care::Copies(app.core.copies_state().await?))
}

fn restore_state(app: &App) -> Care {
    Care::Restore {
        restore: app.copies.restoring.shown(),
    }
}

async fn checked(app: &App, who: &Who) -> Result<Care, CoreError> {
    Ok(Care::Checkup(checkup::look(app, who, now()).await?))
}

/// What may be removed besides the caches of the browsers: each one named, and only what is
/// downloaded or made again. A file, a conversation, a copy, a memory or a sign-in of anyone is
/// never among them.
pub(crate) async fn left_over(app: &App) -> Result<Vec<PathBuf>, CoreError> {
    let mut old = app.core.old_tool_versions();
    old.extend(app.core.removed_tool_folders().await?);
    old.extend(app.program.leftovers());
    let voice = app.core.voice_status().await;
    if !matches!(voice, Ok(status) if matches!(status.state, VoiceState::Installing { .. })) {
        old.extend(space::halves(&app.folders.voice));
    }
    Ok(old)
}

/// Removes what may be removed, off the threads that answer.
pub(crate) async fn clean(app: &App) -> Result<(), CoreError> {
    let (folders, old) = (app.folders.clone(), left_over(app).await?);
    let cleaned = tokio::task::spawn_blocking(move || folders.clean(&old)).await;
    cleaned
        .map_err(|_| StoreError::Stopped)?
        .map_err(StoreError::from)?;
    Ok(())
}

async fn space_of(app: &App) -> Result<Care, CoreError> {
    let (folders, old) = (app.folders.clone(), left_over(app).await?);
    let said = app.core.said_by_bot().await?;
    let measured = tokio::task::spawn_blocking(move || folders.measure(&old, &said)).await;
    let measured = measured.map_err(|_| StoreError::Stopped)?;
    let mut measured = measured.map_err(StoreError::from)?;
    measured.extras = app.core.extras();
    Ok(Care::Space(measured))
}

async fn ahead(app: &App, at: i64) -> Result<Care, CoreError> {
    let since = app.core.said_since(at).await?;
    Ok(Care::Ahead {
        at,
        messages: since.messages,
        files: since.files,
        first: since.first,
        people: app.hub.present().len(),
    })
}

async fn moments(app: &App) -> Result<Care, CoreError> {
    let copies = app.backups.folder().to_owned();
    let reached = tokio::task::spawn_blocking(move || earliest(&copies)).await;
    let points = app.core.restore_points().await?;
    Ok(Care::Moments(Moments {
        points: points.into_iter().map(Into::into).collect(),
        earliest: reached.map_err(|_| StoreError::Stopped)??,
        went: app.went,
    }))
}

async fn tools(app: &App) -> Result<Care, CoreError> {
    let (on, tools) = app.core.tools_in_day().await?;
    Ok(Care::ToolsInDay(ToolsInDay {
        on,
        tools: tools.into_iter().map(Into::into).collect(),
    }))
}

async fn keys(app: &App) -> Result<Care, CoreError> {
    let keys = app.core.app_keys().await?;
    Ok(Care::Apps(Apps {
        keys: keys.into_iter().map(Into::into).collect(),
    }))
}

async fn uses(app: &App, who: &Who) -> Result<Care, CoreError> {
    let uses = app.core.connector_uses(who.person.clone()).await?;
    Ok(Care::ConnectorUses {
        uses: uses.into_iter().map(Into::into).collect(),
    })
}

/// Tells once when the disk gets full, and once a day looks for newer versions of the tools,
/// until told to stop.
pub(crate) async fn watch(app: Arc<App>, stop: CancellationToken) {
    let mut told = false;
    let mut looked: Option<Instant> = None;
    let mut wait = SETTLED;
    loop {
        tokio::select! {
            () = stop.cancelled() => break,
            () = sleep(wait) => {}
        }
        wait = LOOK_EVERY;
        match space::disk(&app.folders.data) {
            Ok((used, total)) => {
                let full = space::is_full(used, total);
                if full && !told {
                    app.core.disk_is_filling();
                    app.history.note(What::DiskShort);
                }
                told = full;
            }
            Err(error) => tracing::warn!(%error, "could not look at the disk"),
        }
        if looked.is_none_or(|at| at.elapsed() >= DAY) {
            looked = Some(Instant::now());
            if let Err(error) = keep_in_day(&app).await {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "could not keep the tools in day"
                );
            }
        }
    }
}

/// Keeps the tools in day, and says in what happened each one that changed.
async fn keep_in_day(app: &App) -> Result<(), CoreError> {
    let (_, before) = app.core.tools_in_day().await?;
    app.core.keep_tools_in_day().await?;
    let (_, after) = app.core.tools_in_day().await?;
    for tool in after {
        let was = before.iter().find(|one| one.engine == tool.engine);
        if was.is_some_and(|was| was.version != tool.version) {
            app.history.note(What::ToolUpdated {
                tool: tool.engine.name().to_owned(),
                version: tool.version,
            });
        }
    }
    Ok(())
}
