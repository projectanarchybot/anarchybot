//! The sleep of Windows, held by the request the system has for it. The request is of the thread
//! that makes it, so one thread keeps it until it is let go, and Windows drops it with the
//! program, however it ends.

use std::{
    io,
    sync::mpsc,
    thread::{self, JoinHandle},
};

use windows::System::Power::{BatteryStatus, PowerManager};

use crate::{Hold, Power, Remedy, program};

#[derive(Debug)]
pub(crate) struct System;

impl System {
    pub(crate) fn here() -> Option<Self> {
        Some(Self)
    }
}

impl Power for System {
    fn on_battery(&self) -> bool {
        // A computer with no battery says it is not there.
        PowerManager::BatteryStatus().is_ok_and(|status| status == BatteryStatus::Discharging)
    }

    fn hold(&self) -> io::Result<Box<dyn Hold>> {
        let (release, released) = mpsc::channel::<()>();
        let (answer, answered) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("awake".to_owned())
            .spawn(move || {
                // Only the sleep for lack of use: the screen still turns off.
                let asked = keepawake::Builder::default().idle(true).create();
                let (kept, said) = match asked {
                    Ok(kept) => (Some(kept), Ok(())),
                    Err(error) => (None, Err(io::Error::other(error.to_string()))),
                };
                let _ = answer.send(said);
                // Until the other end is dropped.
                let _ = released.recv();
                drop(kept);
            })?;
        let held = Held {
            release: Some(release),
            thread: Some(thread),
        };
        answered.recv().map_err(io::Error::other)??;
        Ok(Box::new(held))
    }

    fn remedy(&self) -> Option<Remedy> {
        Some(Remedy::Settings)
    }

    fn apply(&self) -> io::Result<()> {
        program::open_in_browser("ms-settings:powersleep")
    }
}

struct Held {
    release: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Hold for Held {
    fn holds(&mut self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.release = None;
        if let Some(thread) = self.thread.take() {
            // Failing means it panicked, and then it holds nothing anymore.
            let _ = thread.join();
        }
    }
}
