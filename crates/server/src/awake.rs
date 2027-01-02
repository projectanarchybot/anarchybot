//! The computer of the server kept from sleeping, while the person asks for it and it is not on
//! its battery.

use std::{sync::Arc, time::Duration};

use anarchy_core::{Core, CoreError};
use anarchy_platform::{Hold, Power, Remedy};
use serde::Serialize;
use tokio::{sync::Mutex, task::spawn_blocking, time::sleep};

use crate::App;

/// How often the battery and what holds are looked at.
pub const LOOK_EVERY: Duration = Duration::from_secs(60);

/// What is kept about the sleep of the computer, where it can be held.
#[derive(Debug, Clone)]
pub struct Awake {
    pub power: Arc<dyn Power>,
    pub every: Duration,
}

impl Awake {
    /// That of this computer, or nothing where it is not for the program to hold.
    #[must_use]
    pub fn of_this_computer() -> Option<Self> {
        let power = anarchy_platform::of_this_computer()?;
        Some(Self {
            power,
            every: LOOK_EVERY,
        })
    }
}

/// How it is, which may not be how it was asked to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    Off,
    /// Kept awake now.
    Held,
    /// Let go while it runs out of its battery.
    Battery,
    /// The system did not take it.
    Refused,
}

pub(crate) struct Keeper {
    awake: Awake,
    /// Also what takes the looks one at a time, so that none acts on what was asked before.
    held: Arc<Mutex<Option<Box<dyn Hold>>>>,
}

impl Keeper {
    pub(crate) fn new(awake: Awake) -> Self {
        Self {
            awake,
            held: Arc::default(),
        }
    }

    /// What one button does where the computer does not take it.
    pub(crate) fn remedy(&self) -> Option<Remedy> {
        self.awake.power.remedy()
    }

    /// Does it, waiting for the person where the system asks them; whether it was done.
    pub(crate) async fn apply(&self) -> bool {
        let power = Arc::clone(&self.awake.power);
        match spawn_blocking(move || power.apply()).await {
            Ok(Ok(())) => true,
            Ok(Err(error)) => {
                tracing::warn!(%error, "the sleep of the computer was not allowed");
                false
            }
            Err(_) => false,
        }
    }

    /// Holds or lets go, as it is asked to and as the computer is now supplied.
    pub(crate) async fn settle(&self, core: &Core) -> Result<State, CoreError> {
        let mut held = Arc::clone(&self.held).lock_owned().await;
        let wanted = core.keep_awake().await?;
        let power = Arc::clone(&self.awake.power);
        let settled = spawn_blocking(move || {
            if !wanted || power.on_battery() {
                *held = None;
                return if wanted { State::Battery } else { State::Off };
            }
            if held.as_mut().is_some_and(|hold| hold.holds()) {
                return State::Held;
            }
            match power.hold() {
                Ok(hold) => {
                    *held = Some(hold);
                    State::Held
                }
                Err(error) => {
                    *held = None;
                    tracing::warn!(%error, "the computer was not kept from sleeping");
                    State::Refused
                }
            }
        });
        // It only fails when asking the system panicked, and then nothing is held.
        Ok(settled.await.unwrap_or(State::Refused))
    }
}

/// Looks now and again for as long as the server runs, which is what takes it up after a start,
/// lets go on battery and holds again on power.
pub(crate) async fn keep(app: Arc<App>) {
    let Some(keeper) = &app.awake else {
        return;
    };
    loop {
        if let Err(error) = keeper.settle(&app.core).await {
            tracing::warn!(%error, "could not read whether to stay awake");
        }
        sleep(keeper.awake.every).await;
    }
}
