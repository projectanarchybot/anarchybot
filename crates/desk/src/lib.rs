//! The program on the computer of the person: its window, with no tabs nor address, and its icon
//! by the clock. Both live in one small program of their own beside the server, which hears from
//! it what to show and never asks on a timer.

mod choice;
// A system with no icon by the clock draws no menu.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
mod icons;
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
mod menu;
mod run;
pub mod talk;
mod tray;
mod window;
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
mod words;

pub use choice::Choice;
pub use run::{Failed, Program, VERB, launch, run};
