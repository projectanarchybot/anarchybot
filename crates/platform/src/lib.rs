//! What differs between Linux (with macOS) and Windows. Each system has the same modules with the
//! same names, and nothing above this crate has to ask where it runs.

#[cfg_attr(unix, path = "unix/mod.rs")]
#[cfg_attr(windows, path = "windows/mod.rs")]
mod system;

pub use system::{files, process, program, signals};

pub mod env;
