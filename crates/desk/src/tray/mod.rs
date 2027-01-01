//! The icon by the clock. Each system has the same `Tray`: made with the words of the menu and
//! where to say what is picked, and shown with a state or taken away.

#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(any(target_os = "linux", windows)), path = "none.rs")]
mod system;

pub(crate) use system::Tray;
