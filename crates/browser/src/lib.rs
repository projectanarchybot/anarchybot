//! A browser an agent uses, that the person watches and can take over: the Chromium of the
//! machine, spoken to through a pipe, behind a wall that keeps its pages out of what is private.

mod act;
mod address;
mod adverts;
mod bill;
mod cdp;
mod certificate;
mod cookies;
mod dom;
mod fill;
mod forbidden;
mod given;
mod hush;
mod last;
mod lend;
mod money;
mod page;
mod pool;
mod process;
mod profile;
mod proof;
mod read;
mod signed;
mod sites;
mod surface;
mod teach;
#[cfg(test)]
mod tests;
mod tools;
mod unseen;
mod use_of;
mod video;
mod viewer;
mod wall;
mod window;

pub use act::{Area, Done, Intent, without_secrets};
pub use anarchy_platform::program::browser as find;
pub use cdp::{Cdp, Event};
pub use certificate::{
    FileError, Holder, Identity, LARGEST_FILE as LARGEST_CERTIFICATE, Opened,
    open as open_certificate,
};
pub use fill::{Details, Fill, Filled, Survey, Unfilled, Want, site_of_address};
pub use forbidden::{forbidden, unlearnable};
pub use given::{Ask, Ending, Gift, Tab, Wanted};
pub use lend::{NotLent, OffLimits, lend};
pub use money::money_of;
pub use page::{Frame, Input, MouseButton, MouseKind, Place, Size, TabSeen};
pub use pool::{AT_ONCE, Browsers, IDLE, Launch, Own, Room, Setup};
pub use profile::{HomeWay, Profile, Proxy, Reached, Stream, proxy_address};
pub use proof::ProofBox;
pub use signed::SignedIn;
pub use sites::{allows_site, site_named};
pub use teach::{Step, Target};
pub use tools::{Direction, Field, Request, browser_tools};
pub use use_of::{Paid, Use};
pub use video::{Sound, clock};
pub use viewer::Viewer;
pub use wall::{LocalPorts, Missed, Through};
pub use window::{Did, Replay, Replaying, Seen, View, Waiting};

/// Why the browser could not do what was asked.
#[derive(Debug, thiserror::Error)]
pub enum BrowserError {
    #[error("there is no browser on this machine")]
    Missing,
    #[error("the browser is being downloaded for the first time; try again in a minute")]
    Coming,
    #[error("the browser did not start")]
    NoStart,
    #[error("as many browsers as may run are in use")]
    Busy,
    #[error("the browser closed")]
    Gone,
    #[error("the browser did not answer")]
    Silent,
    #[error("the browser refused: {0}")]
    Refused(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
