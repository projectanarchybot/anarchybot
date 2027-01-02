//! What the preparing of the server and the settings ask about its computer: what it has, and
//! what keeps the program running on it.

use std::{env, ffi::OsString, io, iter, path::Path, path::PathBuf, sync::Arc, time::Duration};

use anarchy_core::CoreError;
use anarchy_desk::{Choice, VERB};
use anarchy_platform::{Remedy, machine, program};
use serde::Serialize;
use tokio::{
    net::TcpStream,
    task::{JoinSet, spawn_blocking},
    time::timeout,
};

use crate::{
    App,
    anywhere::Sensitive,
    awake::{self, Keeper},
    by_the_clock,
    desk::Refused,
    session::{Session, reply},
    wire::{Command, Payload, Reason},
};

/// What is reached to tell whether there is internet: where the accounts are. Nothing is sent.
pub const INTERNET: [&str; 2] = ["api.anthropic.com:443", "api.openai.com:443"];
const REACH_IN: Duration = Duration::from_secs(4);

/// The program as it starts with the computer.
#[derive(Debug, Clone)]
pub struct Autostart {
    pub program: PathBuf,
    /// What it is run with, besides what it reads by itself.
    pub options: Vec<OsString>,
}

impl Autostart {
    /// Starts it when the person signs in, or no longer does.
    ///
    /// # Errors
    ///
    /// Fails when the system does not take it.
    pub fn turn(&self, on: bool) -> io::Result<()> {
        let told = |word: &str| -> Vec<OsString> {
            let options = self.options.iter().cloned();
            iter::once(word.into()).chain(options).collect()
        };
        let (start, stop, icon) = (told("start"), told("stop"), told(VERB));
        program::autostart(on, &self.program, &start, &stop, &icon)
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Computer {
    /// `linux`, `macos` or `windows`.
    system: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    memory: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    free: Option<u64>,
    internet: bool,
    /// The one the bots use.
    #[serde(skip_serializing_if = "Option::is_none")]
    browser: Option<&'static str>,
    /// A container, where what is of the computer is not the program's to change.
    contained: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Upkeep {
    /// Whether the program starts with the computer. Absent where it cannot be made to.
    #[serde(skip_serializing_if = "Option::is_none")]
    autostart: Option<bool>,
    /// Whether the computer is kept from sleeping. Absent where that is not for the program.
    #[serde(skip_serializing_if = "Option::is_none")]
    awake: Option<awake::State>,
    /// What one button does about a refusal: `allow` or `settings` at the computer of the
    /// server, `away` anywhere else.
    #[serde(rename = "awakeFix", skip_serializing_if = "Option::is_none")]
    awake_fix: Option<&'static str>,
    /// Where new bots work.
    folder: String,
    /// The window and the icon by the clock. Absent where there are none to choose.
    #[serde(skip_serializing_if = "Option::is_none")]
    opening: Option<by_the_clock::Opening>,
    /// Turning it off takes the code of the program.
    #[serde(rename = "needsCode")]
    needs_code: bool,
}

impl Session {
    pub(crate) async fn setup(&self, request: u64, command: Command) {
        // What was just changed of the computer, which is not asked again.
        let done = match command {
            Command::Computer | Command::Upkeep => return self.ask_computer(request, command),
            Command::SetAutostart { on, code } => {
                let turned = self.set_autostart(on, code).await;
                turned.map(|()| Some(Turned::Autostart(on)))
            }
            Command::SetAwake { fix: true, .. } => return self.fix_awake(request),
            Command::SetAwake { on, code, .. } => {
                let turned = self.set_awake(on, code).await;
                turned.map(|state| Some(Turned::Awake(state)))
            }
            Command::SetOpening { window, icon } => {
                let choice = Choice { window, icon };
                by_the_clock::choose(&self.app, choice).await.map(|()| None)
            }
            Command::ShutDown => return self.shut_down(request),
            Command::SetBotsFolder { path } => {
                let path = self.app.home.expand(&path);
                let chosen = self.app.core.set_bots_folder(&path).await;
                chosen.map(|()| None).map_err(Refused::from)
            }
            // The connection brings no other here.
            _ => return,
        };
        let done = match done {
            Ok(turned) => upkeep(&self.app, self.needs_code(), self.at.here, turned)
                .await
                .map_err(Refused::from),
            Err(refused) => Err(refused),
        };
        self.answer(request, done.map(|kept| Some(Payload::Upkeep(kept))));
    }

    /// Stops the server at the word of who is at its computer, and no other: nobody away from
    /// it could start it again.
    fn shut_down(&self, request: u64) {
        let done = if self.at.here && self.app.autostart.is_some() {
            self.app.clock.quit();
            Ok(None)
        } else {
            let why = "it is only stopped from its own computer";
            Err(Refused::As(Reason::Invalid, why))
        };
        self.answer(request, done);
    }

    /// Reaching the internet and asking the system take a while, and the tab goes on meanwhile.
    fn ask_computer(&self, request: u64, command: Command) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        let (needs_code, here) = (self.needs_code(), self.at.here);
        self.app.spawn(async move {
            let done = match command {
                Command::Upkeep => {
                    let kept = upkeep(&app, needs_code, here, None).await;
                    kept.map(Payload::Upkeep)
                }
                _ => Ok(Payload::Computer(computer(&app).await)),
            };
            sender.send(reply(request, done.map(Some)));
        });
    }

    /// What the button beside a refusal does, at the computer only: the person answers there
    /// what the system asks, which takes as long as they take.
    fn fix_awake(&self, request: u64) {
        let remedy = self.app.awake.as_ref().and_then(Keeper::remedy);
        let Some(remedy) = remedy.filter(|_| self.at.here) else {
            let why = "the sleep of this computer is not for this page to allow";
            return self.answer(request, Err(Refused::As(Reason::Invalid, why)));
        };
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        let needs_code = self.needs_code();
        self.app.spawn(async move {
            let done = remedied(&app, remedy, needs_code).await;
            sender.send(reply(request, done.map(|kept| Some(Payload::Upkeep(kept)))));
        });
    }

    async fn set_awake(&self, on: bool, code: Option<String>) -> Result<awake::State, Refused> {
        self.allowed_to_turn(on, code, Sensitive::SetAwake)?;
        let Some(keeper) = &self.app.awake else {
            let why = "the sleep of this computer is not for the program to hold";
            return Err(Refused::As(Reason::Invalid, why));
        };
        Ok(turn_awake(&self.app, keeper, on).await?)
    }

    async fn set_autostart(&self, on: bool, code: Option<String>) -> Result<(), Refused> {
        self.allowed_to_turn(on, code, Sensitive::SetAutostart)?;
        let Some(autostart) = self.app.autostart.clone() else {
            let why = "it cannot start with this computer";
            return Err(Refused::As(Reason::Invalid, why));
        };
        let turned = spawn_blocking(move || autostart.turn(on)).await;
        let turned = turned.unwrap_or_else(|stopped| Err(stopped.into()));
        turned.map_err(|error| {
            let why = "could not change what starts with the computer";
            tracing::error!(%error, "{why}");
            Refused::As(Reason::Server, why)
        })
    }
}

/// One the system does not take when asked is not kept, so that nothing is left asked for.
async fn turn_awake(app: &App, keeper: &Keeper, on: bool) -> Result<awake::State, CoreError> {
    app.core.set_keep_awake(on).await?;
    let state = keeper.settle(&app.core).await?;
    if state == awake::State::Refused {
        app.core.set_keep_awake(false).await?;
    }
    Ok(state)
}

async fn remedied(app: &App, remedy: Remedy, needs_code: bool) -> Result<Upkeep, CoreError> {
    let Some(keeper) = &app.awake else {
        return upkeep(app, needs_code, true, None).await;
    };
    // Settings that open change nothing by themselves, and the refusal stays said.
    let state = if keeper.apply().await && remedy == Remedy::Allow {
        turn_awake(app, keeper, true).await?
    } else {
        awake::State::Refused
    };
    upkeep(app, needs_code, true, Some(Turned::Awake(state))).await
}

/// What a change of the upkeep just did.
enum Turned {
    Autostart(bool),
    Awake(awake::State),
}

/// `turned` is what was just done, which the computer is not asked again: on Windows each question
/// starts a program, and takes seconds on a busy one.
async fn upkeep(
    app: &App,
    needs_code: bool,
    here: bool,
    turned: Option<Turned>,
) -> Result<Upkeep, CoreError> {
    let autostart = match (&turned, &app.autostart) {
        (Some(Turned::Autostart(on)), _) => Some(*on),
        (_, Some(_)) => {
            let told = spawn_blocking(program::starts_with_computer).await;
            told.ok().and_then(Result::ok)
        }
        (_, None) => None,
    };
    let awake = match (turned, &app.awake) {
        (Some(Turned::Awake(state)), _) => Some(state),
        (_, Some(keeper)) => Some(keeper.settle(&app.core).await?),
        (_, None) => None,
    };
    let awake_fix = match awake {
        Some(awake::State::Refused) if !here => Some("away"),
        Some(awake::State::Refused) => {
            let remedy = app.awake.as_ref().and_then(Keeper::remedy);
            remedy.map(|remedy| match remedy {
                Remedy::Allow => "allow",
                Remedy::Settings => "settings",
            })
        }
        _ => None,
    };
    let folder = app.core.bots_folder().await?;
    Ok(Upkeep {
        autostart,
        awake,
        awake_fix,
        folder: app.home.shorten(&folder),
        opening: by_the_clock::opening(app),
        needs_code,
    })
}

async fn computer(app: &App) -> Computer {
    let data = app.data.clone();
    let (internet, free) = tokio::join!(
        reaches(&app.internet),
        spawn_blocking(move || machine::free_space(&data).ok()),
    );
    Computer {
        system: env::consts::OS,
        memory: machine::memory(),
        free: free.ok().flatten(),
        internet,
        browser: app.browser.as_deref().map(browser_name),
        contained: app.contained,
    }
}

/// Whether any of these answers.
pub(crate) async fn reaches(hosts: &[String]) -> bool {
    let mut tries = JoinSet::new();
    for host in hosts {
        tries.spawn(timeout(REACH_IN, TcpStream::connect(host.clone())));
    }
    while let Some(tried) = tries.join_next().await {
        if matches!(tried, Ok(Ok(Ok(_)))) {
            return true;
        }
    }
    false
}

/// The browser of the bots by the name people know it by.
fn browser_name(program: &Path) -> &'static str {
    let name = program.file_stem().unwrap_or_default();
    let name = name.to_string_lossy().to_ascii_lowercase();
    if name.contains("edge") {
        "Edge"
    } else if name.contains("chromium") {
        "Chromium"
    } else {
        "Chrome"
    }
}
