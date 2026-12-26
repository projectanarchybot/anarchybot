//! `anarchy-bot service <options>`: the server as a service of Windows, which runs with nobody
//! signed in, and starting and stopping that service.

use std::{
    ffi::OsString,
    fs::File,
    process::{self, Command},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use anarchy_platform::{files::create_private_folder, signals};
use anyhow::{Context, Result, anyhow, ensure};
use tokio::runtime::{Builder, Runtime};

use crate::desktop;

const NAME: &str = "anarchy-bot";

pub(super) fn log_file(args: &[OsString]) -> Option<File> {
    let data = desktop::data_of(args).ok()?;
    create_private_folder(&data).ok()?;
    File::create(data.join(desktop::LOG)).ok()
}

pub(super) fn control(verb: &str) -> Result<()> {
    let done = Command::new("sc.exe").args([verb, NAME]).status()?;
    ensure!(done.success(), "Windows did not {verb} the service");
    Ok(())
}

/// Serves until Windows asks to stop. A server that ends for any other reason ends the whole
/// process with a failure, which Windows answers by starting it again.
pub(super) fn run(words: Vec<OsString>) -> Result<()> {
    let data = desktop::data_of(&words)?;
    let stopping = Arc::new(AtomicBool::new(false));
    let mut serving = None;
    windows_services::Service::new()
        .can_stop()
        .run(|_, command| match command {
            windows_services::Command::Start => {
                let (words, stopping) = (words.clone(), Arc::clone(&stopping));
                serving = Some(thread::spawn(move || serve(words, &stopping)));
            }
            windows_services::Command::Stop => {
                stopping.store(true, Ordering::SeqCst);
                let asked = runtime().and_then(|runtime| {
                    Ok(runtime.block_on(signals::ask_to_stop(&data))?)
                });
                if let Err(error) = asked {
                    tracing::error!(error = %format!("{error:#}"), "the server was not asked to stop");
                } else if let Some(serving) = serving.take() {
                    // The thread says by itself what went wrong.
                    let _ = serving.join();
                }
            }
            _ => {}
        })
        .map_err(|why| anyhow!(why))
}

fn runtime() -> Result<Runtime> {
    Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("could not start")
}

fn serve(words: Vec<OsString>, stopping: &AtomicBool) {
    let served = runtime().and_then(|runtime| runtime.block_on(crate::serve(words)));
    match served {
        Ok(None) if stopping.load(Ordering::SeqCst) => return,
        Ok(Some(again)) => again.hand_over(),
        Ok(None) => {}
        Err(error) => tracing::error!(error = %format!("{error:#}"), "the server ended"),
    }
    process::exit(1);
}
