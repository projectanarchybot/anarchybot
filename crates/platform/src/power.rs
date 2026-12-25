//! Keeping the computer from sleeping for lack of use, for as long as something is held. The
//! screen still turns off, and nothing is written in the computer: what holds ends with this
//! program, however it ends.

use std::{fmt, io, sync::Arc};

use crate::system::power::System;

/// What is asked of the computer about its sleep.
pub trait Power: fmt::Debug + Send + Sync {
    /// Whether it now runs out of a battery. Asking takes a moment on some systems.
    fn on_battery(&self) -> bool;

    /// Keeps it awake until what is returned is dropped.
    ///
    /// # Errors
    ///
    /// Fails when the system does not take it.
    fn hold(&self) -> io::Result<Box<dyn Hold>>;
}

/// The computer kept awake, let go when dropped.
pub trait Hold: Send {
    /// Whether it still holds, taking up again what was not there yet when it began.
    fn holds(&mut self) -> bool;
}

/// The sleep of this computer, or nothing where it is not for the program to hold: a server that
/// no person is signed in to.
#[must_use]
pub fn of_this_computer() -> Option<Arc<dyn Power>> {
    System::here().map(|system| Arc::new(system) as Arc<dyn Power>)
}
