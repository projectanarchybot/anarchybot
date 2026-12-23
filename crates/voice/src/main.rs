//! `anarchy-voice --data <folder>`: hears and speaks for the server that started it.

use std::{env, path::PathBuf, process::ExitCode, sync::Arc};

use anarchy_voice::{IDLE, Installed, serve};

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let mut args = env::args_os().skip(1);
    let (Some(option), Some(data), None) = (args.next(), args.next(), args.next()) else {
        eprintln!("usage: anarchy-voice --data <folder>");
        return ExitCode::FAILURE;
    };
    if option != "--data" {
        eprintln!("usage: anarchy-voice --data <folder>");
        return ExitCode::FAILURE;
    }
    let engine = Arc::new(Installed::new(PathBuf::from(data).join("voice")));
    match serve(engine, tokio::io::stdin(), tokio::io::stdout(), IDLE).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("anarchy-voice: {error}");
            ExitCode::FAILURE
        }
    }
}
