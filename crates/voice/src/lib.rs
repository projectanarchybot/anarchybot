//! Talking and listening. The server asks, through [`Client`], a program of its own, which hears
//! and speaks with what was downloaded after the person said yes. Nothing listens on the
//! network: the two talk over the pipes of the program, which ends by itself when left alone.

mod catalogue;
mod client;
mod engine;
mod installed;
mod pace;
mod protocol;
mod recording;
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
    Failure, HEARD_RATE, Heard, Language, NORMAL_SPEED, Part, PartKind, Pause, SAMPLE_RATE, State,
    Status, Unable,
};
pub use recording::recording;
pub use serve::{IDLE, program, serve};
pub use wav::{Wav, WavError, join, wav_file, wav_header};

/// The processors a model that hears is given. Two of what a machine tells of are most often one
/// real processor, and a model that asks for all of them waits for itself: on a machine that told
/// of four, the same speech took 0.7 s with two and 3 s with four.
#[cfg(feature = "sherpa")]
fn model_threads() -> i32 {
    const MOST: usize = 2;
    let there = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    i32::try_from((there / 2).clamp(1, MOST)).unwrap_or(1)
}
