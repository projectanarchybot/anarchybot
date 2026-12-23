//! The general settings: what is shown of them to each person, and the changes of them.

use std::sync::{Arc, atomic::Ordering};

use anarchy_core::{CoreError, Who};
use anarchy_store::{Looking, Role};

use crate::{
    App,
    wire::{AtWork, General, GeneralCommand, PaceState, RunningProgram, TimeState},
};

/// What a person is shown of the general settings: all of them to who takes care of the
/// installation, and their own clock to anyone.
pub(crate) async fn read(app: &Arc<App>, who: &Who) -> Result<General, CoreError> {
    let time = app.core.person_time(who.person.clone()).await?;
    let time = TimeState {
        fixed: time.fixed,
        zone: time.zone,
    };
    if who.role != Role::Owner {
        return Ok(General {
            time,
            program: None,
            pace: None,
            defaults: None,
            at_work: Vec::new(),
            running: Vec::new(),
        });
    }
    let looking = app.core.looking().await?;
    let pace = PaceState {
        pace: app.core.pace().await?,
        automatic: app.core.automatic_at_once(),
    };
    let at_work = app.core.at_work().await?;
    // Asking the system what runs takes a while.
    let running = tokio::task::spawn_blocking(anarchy_engine::programs).await;
    let running = match running {
        Ok(Ok(programs)) => programs,
        Ok(Err(error)) => {
            tracing::warn!(%error, "could not see what runs");
            Vec::new()
        }
        Err(_) => Vec::new(),
    };
    Ok(General {
        time,
        program: Some(app.program.report(looking)),
        pace: Some(pace),
        defaults: Some(app.core.bot_defaults().await?),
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
    })
}

/// Does what a command about the general settings asks. Every one answers with what there is.
pub(crate) async fn change(
    app: &Arc<App>,
    who: &Who,
    command: GeneralCommand,
) -> Result<General, CoreError> {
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
            app.look_for_program();
        }
        GeneralCommand::UpdateProgram => {
            if !app.update_program() {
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
        GeneralCommand::Restart { at_once } => app.restart(at_once),
        GeneralCommand::StopProgram { pid } => {
            let stopped = tokio::task::spawn_blocking(move || anarchy_engine::stop(pid)).await;
            if let Ok(Err(error)) = stopped {
                tracing::warn!(%error, "could not stop a program");
            }
        }
        GeneralCommand::SetBotDefault { way, agents } => {
            app.core.set_bot_default(way, agents).await?;
        }
        GeneralCommand::UndoBotDefault => app.core.undo_bot_default().await?,
        GeneralCommand::Read => {}
    }
    read(app, who).await
}
