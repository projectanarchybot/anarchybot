//! Talking and listening. The server asks, through [`Client`], a program of its own, which hears
//! and speaks with what was downloaded after the person said yes. Nothing listens on the
//! network: the two talk over the pipes of the program, which ends by itself when left alone.

mod archive;
mod catalogue;
mod client;
mod engine;
mod installed;
mod protocol;
mod serve;
mod speaking;
pub mod spoken;
mod wav;

#[cfg(feature = "sherpa")]
mod hearing;
#[cfg(feature = "sherpa")]
mod live;

pub use client::{Client, ClientError, Listening, Microphone, Speech};
pub use engine::Engine;
pub use installed::Installed;
pub use protocol::{
    Failure, HEARD_RATE, Heard, Language, Part, PartKind, SAMPLE_RATE, State, Status, Unable,
};
pub use serve::{IDLE, program, serve};
pub use wav::{Wav, WavError};
