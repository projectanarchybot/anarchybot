//! `anarchy-bot`: starts the server and prints the link to open.

use std::{
    env,
    ffi::{OsStr, OsString},
    net::{IpAddr, Ipv4Addr},
    path::{self, Path, PathBuf},
    process::ExitCode,
};

use anarchy_platform::{files, program, signals};
use anarchy_server::{Config, PING_EVERY, Programs, Server, check, restore};
use anyhow::{Context, Result, bail};

const USAGE: &str = "usage: anarchy-bot [--port 4317] [--data <folder>] [--project <folder>] \
    [--claude <program>] [--codex <program>]
                   [--files <folder>] [--listen 127.0.0.1] [--address https://team.example.com] [--web <folder>]
                   [--preview-port 4318] [--preview-address https://preview.example.com]
                   [--shell <program>] [--find <program>]
                   [--accounts <folder>] [--sign-in-with <command>]
                   [--browser <program>] [--browser-data <folder>] [--no-browser-sandbox]
       anarchy-bot health [--port 4317]
       anarchy-bot restore <backup> [--data <folder>] [--files <folder>]";
const PORT: u16 = 4317;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        // The whole chain of causes, in the one line a person reads.
        Err(error) => {
            eprintln!("anarchy-bot: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<()> {
    let mut args = env::args_os().skip(1).peekable();
    if args.next_if(|first| first == "restore").is_some() {
        return put_back(args);
    }
    if args.next_if(|first| first == "health").is_some() {
        return match (args.next(), args.next(), args.next()) {
            (None, ..) => check(PORT),
            (Some(option), Some(value), None) if option == "--port" => check(port(&value)?),
            _ => bail!("{USAGE}"),
        };
    }
    let config = config(args)?;
    program::leave_start_folder();
    let chosen =
        Some(config.data.clone()).filter(|data| program::default_data().as_ref() != Some(data));
    let server = Server::start(config).await?;
    if let Some(data) = chosen {
        warn_of_readers(&data);
    }
    println!("Open {}", server.link());
    println!("or enter the code {}", server.code());
    signals::stop_asked().await?;
    server.shutdown().await;
    Ok(())
}

/// `restore <backup> [--data <folder>] [--files <folder>]`, with the server stopped.
fn put_back(mut args: impl Iterator<Item = OsString>) -> Result<()> {
    let file = PathBuf::from(args.next().context(USAGE)?);
    let mut data = None;
    let mut files: Option<PathBuf> = None;
    while let Some(option) = args.next() {
        let value = args.next().context(USAGE)?;
        match option.to_str() {
            Some("--data") => data = Some(PathBuf::from(value)),
            Some("--files") => files = Some(value.into()),
            _ => bail!("{USAGE}"),
        }
    }
    let data = match data {
        Some(data) => data,
        None => default_data()?,
    };
    match restore(&data, files.as_deref(), &file)? {
        Some(aside) => println!("Restored. What was there is at {}", aside.display()),
        None => println!("Restored."),
    }
    Ok(())
}

fn config(mut args: impl Iterator<Item = OsString>) -> Result<Config> {
    let mut at = PORT;
    let mut listen = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut address = None;
    let mut preview_port = None;
    let mut preview_address = None;
    let mut shell = program::default_shell();
    let mut find = PathBuf::from("find");
    let mut data = None;
    let mut kept = None;
    let mut project = PathBuf::from(".");
    let mut web = None;
    let mut claude = PathBuf::from("claude");
    let mut codex = PathBuf::from("codex");
    let mut accounts = None;
    let mut sign_in_with = None;
    let mut browser = None;
    let mut browser_data = None;
    let mut browser_sandbox = true;
    while let Some(option) = args.next() {
        if option == "--no-browser-sandbox" {
            if !in_a_container() {
                bail!("--no-browser-sandbox is only for inside a container");
            }
            browser_sandbox = false;
            continue;
        }
        let Some(value) = args.next() else {
            bail!("{USAGE}");
        };
        match option.to_str() {
            Some("--browser") => browser = Some(named(value)?),
            Some("--browser-data") => browser_data = Some(path::absolute(value)?),
            Some("--port") => at = port(&value)?,
            Some("--listen") => {
                let given = value.to_str().and_then(|value| value.parse().ok());
                listen = given.context("--listen takes an address like 0.0.0.0")?;
            }
            Some("--address") => address = Some(text("--address", value)?),
            Some("--preview-port") => preview_port = Some(port(&value)?),
            Some("--preview-address") => {
                preview_address = Some(text("--preview-address", value)?);
            }
            Some("--shell") => shell = named(value)?,
            Some("--find") => find = named(value)?,
            // Whole, since the program may not stay in the folder it was started in.
            Some("--data") => data = Some(path::absolute(value)?),
            Some("--files") => kept = Some(path::absolute(value)?),
            Some("--project") => project = value.into(),
            Some("--web") => web = Some(path::absolute(value)?),
            Some("--claude") => claude = named(value)?,
            Some("--codex") => codex = named(value)?,
            Some("--accounts") => accounts = Some(path::absolute(value)?),
            Some("--sign-in-with") => sign_in_with = Some(text("--sign-in-with", value)?),
            _ => bail!("{USAGE}"),
        }
    }
    let found = anarchy_browser::find(browser.as_deref());
    if browser.is_some() && found.is_none() {
        bail!("there is no program at what --browser names");
    }
    Ok(Config {
        browser: found,
        browser_data,
        browser_sandbox,
        port: at,
        listen,
        address,
        preview_port,
        preview_address,
        shell,
        find,
        data: match data {
            Some(data) => data,
            None => default_data()?,
        },
        files: kept,
        project: path::absolute(project)?,
        home: program::home_folder(),
        web,
        programs: Programs { claude, codex },
        accounts,
        sign_in_with,
        ping_every: PING_EVERY,
        telegram_api: None,
        push_service: None,
    })
}

/// Docker and Podman leave one of these.
fn in_a_container() -> bool {
    ["/.dockerenv", "/run/.containerenv"]
        .iter()
        .any(|mark| Path::new(mark).exists())
}

fn port(value: &OsStr) -> Result<u16> {
    let port = value.to_str().and_then(|port| port.parse().ok());
    port.context("the port is a number up to 65535")
}

fn text(option: &str, value: OsString) -> Result<String> {
    value
        .into_string()
        .ok()
        .with_context(|| format!("{option} takes text"))
}

/// A folder of the person's choosing may be open to others, who would read what is in it.
fn warn_of_readers(data: &Path) {
    if let Some(others) = files::others_who_read(data) {
        eprintln!("warning: {} may be read by {others}", data.display());
    }
}

/// A name is looked for in `PATH`. A path has to hold from any folder, since agents run in theirs.
fn named(value: OsString) -> Result<PathBuf> {
    let program = PathBuf::from(value);
    if program.components().count() > 1 {
        Ok(path::absolute(program)?)
    } else {
        Ok(program)
    }
}

fn default_data() -> Result<PathBuf> {
    program::default_data().context("say where to keep the data with --data")
}
