//! The line between a home and the bridge: one connection the home opens, with many connections of
//! visitors inside it, and what tells each side who the other is. `docs/line.md` is the protocol
//! in words; this crate is that protocol, for both sides of it.

mod frame;
mod line;
mod message;
mod proof;
mod stream;
mod ticket;

pub use frame::{Frame, Kind, MAX_PAYLOAD};
pub use line::{Event, Limits, Line, run};
pub use message::{Message, Refusal};
pub use proof::{Identity, Purpose, mark, verify};
pub use stream::{INITIAL_WINDOW, Stream};
pub use ticket::Ticket;

/// The protocol spoken. A side that speaks another is told and let go.
pub const VERSION: u32 = 1;
/// The name the two sides give the protocol while they greet, in TLS.
pub const ALPN: &[u8] = b"anarchy-line/1";
/// What the home signs to say the line is its own, taken from the TLS session itself.
pub const EXPORTER: &[u8] = b"EXPORTER-anarchy-line";

#[cfg(test)]
mod tests;
