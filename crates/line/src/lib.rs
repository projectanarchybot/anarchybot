//! The line between a home and the bridge: one connection the home opens, with many connections of
//! visitors inside it, and what tells each side who the other is. `docs/line.md` is the protocol
//! in words; this crate is that protocol, for both sides of it.

mod ask;
pub mod entry;
mod frame;
mod line;
mod message;
mod proof;
mod stream;
pub mod telegram;
mod ticket;
mod way;

pub use ask::{SiteAsk, is_this_computer};
pub use frame::{Frame, Kind, MAX_PAYLOAD};
pub use line::{Event, Limits, Line, run};
pub use message::{Join, Message, Peer, Refusal, is_challenge_value};
pub use proof::{Identity, Purpose, challenge, mark, verify, verify_certify};
pub use stream::{INITIAL_WINDOW, Stream};
pub use ticket::{Confirmation, ServerPass, Ticket};
pub use way::{Homes, Opened, OtherHome, WAY_ALPN, WAY_PORTS, answer, ask, asked};

/// The protocol spoken. A side that speaks another is told and let go.
pub const VERSION: u32 = 1;
/// The name the two sides give the protocol while they greet, in TLS.
pub const ALPN: &[u8] = b"anarchy-line/1";
/// What the home signs to say the line is its own, taken from the TLS session itself.
pub const EXPORTER: &[u8] = b"EXPORTER-anarchy-line";
/// Where a bridge may listen, in the order a home tries them: the second is of a machine whose
/// first is of other sites.
pub const PORTS: [u16; 2] = [443, 4443];

#[cfg(test)]
mod tests;
