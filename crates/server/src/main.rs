//! `anarchy-bot`: starts the server and prints the link to open.

use std::{
    env,
    ffi::OsString,
    path::{self, PathBuf},
};

use anarchy_server::{Config, PING_EVERY, Programs, Server};
use anyhow::{Context, Result, bail};
use tokio::signal::unix::{SignalKind, signal};

const USAGE: &str = "usage: anarchy-bot [--port 4317] [--data <folder>] [--project <folder>] \
    [--web <folder>] [--claude <program>] [--codex <program>]";

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let server = Server::start(config(env::args_os().skip(1))?).await?;
    println!("Open {}", server.link());
    let mut terminate = signal(SignalKind::terminate())?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => result?,
        _ = terminate.recv() => {}
    }
    server.shutdown().await;
    Ok(())
}

fn config(mut args: impl Iterator<Item = OsString>) -> Result<Config> {
    let mut port = 4317;
    let mut data = None;
    let mut project = PathBuf::from(".");
    let mut web = PathBuf::from("web/dist");
    let mut claude = PathBuf::from("claude");
    let mut codex = PathBuf::from("codex");
    while let Some(option) = args.next() {
        let Some(value) = args.next() else {
            bail!("{USAGE}");
        };
        match option.to_str() {
            Some("--port") => {
                port = value
                    .to_str()
                    .and_then(|port| port.parse().ok())
                    .context("the port is a number up to 65535")?;
            }
            Some("--data") => data = Some(value.into()),
            Some("--project") => project = value.into(),
            Some("--web") => web = value.into(),
            Some("--claude") => claude = program(value)?,
            Some("--codex") => codex = program(value)?,
            _ => bail!("{USAGE}"),
        }
    }
    Ok(Config {
        port,
        data: match data {
            Some(data) => data,
            None => default_data()?,
        },
        project,
        web,
        programs: Programs { claude, codex },
        ping_every: PING_EVERY,
    })
}

/// A name is looked for in `PATH`. A path has to hold from any folder, since agents run in theirs.
fn program(value: OsString) -> Result<PathBuf> {
    let program = PathBuf::from(value);
    if program.components().count() > 1 {
        Ok(path::absolute(program)?)
    } else {
        Ok(program)
    }
}

fn default_data() -> Result<PathBuf> {
    let folder = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let base = folder("XDG_DATA_HOME")
        .or_else(|| folder("HOME").map(|home| home.join(".local/share")))
        .context("say where to keep the data with --data")?;
    Ok(base.join("anarchy-bot"))
}
