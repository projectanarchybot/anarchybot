//! What differs between Linux (with macOS) and Windows. Each system has the same modules with the
//! same names, and nothing above this crate has to ask where it runs.

#[cfg_attr(unix, path = "unix/mod.rs")]
#[cfg_attr(windows, path = "windows/mod.rs")]
mod system;

pub use system::{chromium, files, machine, process, program, signals};

pub use apart::{start_apart, start_outside_service};
pub use driven::Driven;
pub use listed::Listed;
pub use power::{Hold, Power, Remedy, of_this_computer};
pub use relayed::{PIPES_THROUGH, SETTINGS, relayed};

mod apart;
mod driven;
pub mod env;
mod listed;
pub mod local;
mod power;
mod relayed;
