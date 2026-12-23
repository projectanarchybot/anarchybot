//! What a person does with an installed program, which has no window: start it, open it in the
//! browser, stop it. A system that has other ways for that offers none of these.

#[cfg_attr(unix, path = "desktop/none.rs")]
#[cfg_attr(windows, path = "desktop/windows.rs")]
mod system;

pub(crate) use system::run;
