//! The general settings: what is shown of them to each person, and the changes of them.

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_core::{CoreError, Who};
use anarchy_engine::Program;
use anarchy_store::{Looking, Role};
use tokio::time::timeout;

use crate::{
    App,
    updating::By,
    wire::{AtWork, General, GeneralCommand, PaceState, RunningProgram, TimeState},
};

/// How long what runs is waited for. Some systems take seconds to tell, and the rest of the
/// settings does not wait for them.
const LOOK_WITHIN: Duration = Duration::from_millis(500);

/// The programs of the bots, as last seen.
#[derive(Default)]
pub(crate) struct Seen {
    programs: Mutex<Vec<Program>>,
    looking: AtomicBool,
}

impl Seen {
    fn programs(&self) -> std::sync::MutexGuard<'_, Vec<Program>> {
        self.programs.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What runs now, or what was last seen when the system is slow to tell.
async fn running(app: &Arc<App>) -> Vec<Program> {
    if !app.seen.looking.swap(true, Ordering::Relaxed) {
        let looked = Arc::clone(app);
        let look = tokio::task::spawn_blocking(move || {
            match anarchy_engine::programs() {
                Ok(programs) => *looked.seen.programs() = programs,
                Err(error) => tracing::warn!(%error, "could not see what runs"),
            }
            looked.seen.looking.store(false, Ordering::Relaxed);
        });
        // It goes on by itself when it takes longer.
        let _ = timeout(LOOK_WITHIN, look).await;
    }
    app.seen.programs().clone()
}

/// What a person is shown of the general settings: all of them to who takes care of the
/// installation, how the bots work to an administrator, and their own clock to anyone.
pub(crate) async fn read(app: &Arc<App>, who: &Who) -> Result<General, CoreError> {
    let time = app.core.person_time(who.person.clone()).await?;
    let time = TimeState {
        fixed: time.fixed,
        zone: time.zone,
    };
    let visits = who.role == Role::Visitor;
    if !visits && who.role < Role::Admin {
        return Ok(General {
            time,
            program: None,
            pace: None,
            defaults: None,
            at_work: Vec::new(),
            running: Vec::new(),
            map: None,
        });
    }
    let pace = PaceState {
        pace: app.core.pace().await?,
        automatic: app.core.automatic_at_once(),
    };
    let defaults = app.core.bot_defaults().await?;
    // Whether the server says that it exists is not for whoever visits to choose.
    let map = match visits {
        true => None,
        false => app.usage_map.state(app.core.usage_map().await?),
    };
    // The program and the computer it runs on are of who holds them.
    if who.role < Role::Owner {
        return Ok(General {
            time,
            program: None,
            pace: Some(pace),
            defaults: Some(defaults),
            at_work: Vec::new(),
            running: Vec::new(),
            map,
        });
    }
    let at_work = app.core.at_work(Some(who.person.clone())).await?;
    let running = running(app).await;
    Ok(General {
        time,
        program: Some(app.program.report(&app.core).await?),
        pace: Some(pace),
        defaults: Some(defaults),
        at_work: at_work
            .into_iter()
            .map(|(agent_id, title)| AtWork { agent_id, title })
            .collect(),
        running: running
            .into_iter()
            .map(|program| RunningProgram {
                pid: program.pid,
                agent_id: program.bot.and_then(|bot| bot.parse().ok()),
                seconds: program.seconds,
                command: program.command,
            })
            .collect(),
        map,
    })
}

/// Does what a command about the general settings asks. Every one answers with what there is.
pub(crate) async fn change(
    app: &Arc<App>,
    who: &Who,
    command: GeneralCommand,
) -> Result<General, CoreError> {
    // What a visit changes goes to the history of the house.
    let help = match command {
        GeneralCommand::SetPace { .. } => Some("helpPace"),
        GeneralCommand::SetBotDefault { .. } => Some("helpDefaults"),
        GeneralCommand::UndoBotDefault => Some("helpDefaultsUndone"),
        _ => None,
    };
    match command {
        GeneralCommand::SetPace { pace } => {
            app.core.set_pace(pace).await?;
            app.loads_outside
                .store(!pace.outside_on_touch, Ordering::Relaxed);
        }
        GeneralCommand::SetTimeZone { zone } => {
            app.core.set_time_zone(who.person.clone(), zone).await?;
        }
        GeneralCommand::LookProgram => {
            app.look_for_program(By::Person);
        }
        GeneralCommand::UpdateProgram => {
            if !app.update_program(By::Person, Some(who.person.clone())) {
                return Err(CoreError::Busy);
            }
        }
        GeneralCommand::SetSelfUpdate { on } => {
            let looking = app.core.looking().await?;
            app.core
                .set_looking(Looking {
                    self_update: on,
                    ..looking
                })
                .await?;
        }
        GeneralCommand::SetUpdates { at_night, test } => app.set_updates(at_night, test).await?,
        GeneralCommand::SetUsageMap { on } => app.core.set_usage_map(on).await?,
        GeneralCommand::SetServerName { name } => app.core.set_server_name(&name).await?,
        GeneralCommand::SetBotsPaused { paused: true } => app.core.pause_all().await?,
        GeneralCommand::SetBotsPaused { paused: false } => app.core.resume_all().await?,
        GeneralCommand::Restart { at_once } => {
            app.restart_as(at_once, false, Some(who.person.clone()));
        }
        GeneralCommand::PostponeRestart => app.postpone_restart(),
        GeneralCommand::StopProgram { pid } => {
            let stopped = tokio::task::spawn_blocking(move || anarchy_engine::stop(pid)).await;
            match stopped {
                Ok(Ok(true)) => app.seen.programs().retain(|program| program.pid != pid),
                Ok(Err(error)) => tracing::warn!(%error, "could not stop a program"),
                _ => {}
            }
        }
        GeneralCommand::SetBotDefault { way, agents } => {
            app.core.set_bot_default(way, agents).await?;
        }
        GeneralCommand::UndoBotDefault => app.core.undo_bot_default().await?,
        GeneralCommand::Read => {}
    }
    if let Some(help) = help.filter(|_| who.role == Role::Visitor) {
        app.core.keep_help(help).await?;
    }
    read(app, who).await
}
