//! `anarchy-voice --data <folder>`: hears and speaks for the server that started it.

use std::process::ExitCode;

use anarchy_voice::{Installed, program};

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    program("anarchy-voice", |data| Installed::new(data.join("voice"))).await
}
