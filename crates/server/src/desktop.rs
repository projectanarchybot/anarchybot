//! What a person does with a program left running with no window:
//! `anarchy-bot start|open|stop|code|setup`, with the options the server takes. Those the person
//! wants every time, such as serving the other machines of the house, are written one on each line
//! in `options.txt` in the data folder. `autostart on|off` starts it, or no longer does, when the
//! person signs in. When the usual port is taken by something else, `start` takes another and
//! writes it down among those options.

use std::{
    env,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::Write as _,
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{self, Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    time::Duration,
};

use anarchy_platform::{files::create_private_folder, program, signals, start_apart};
use anarchy_server::{Autostart, check, code, installer_run, link, running_since};
use anyhow::{Context, Result, bail};

use crate::{PORT, cli};

const OPTIONS: &str = "options.txt";
/// What the server started without a window says went wrong.
pub(crate) const LOG: &str = "server.log";
/// The folder under the home of the person where the agents work when not told.
const PROJECT: &str = "anarchy-bot";
/// How often it is asked whether it is up, and how many times.
const LOOK_EVERY: Duration = Duration::from_millis(100);
const LOOKS: u32 = 600;
/// What `stop` ends with when no server was running, which the installer asks.
const NONE_RUNNING: u8 = 2;
/// The options that take nothing, those that take a path, and those that take the name of a
/// program or its path.
const FLAGS: [&str; 4] = [
    "--no-browser-sandbox",
    "--keys-only",
    "--search-tools",
    "--managed",
];
const PATHS: [&str; 11] = [
    "--data",
    "--files",
    "--project",
    "--assistant",
    "--web",
    "--browser-data",
    "--certificate",
    "--certificate-key",
    "--tools",
    "--accounts",
    "--included-ai-token",
];
const PROGRAMS: [&str; 7] = [
    "--browser",
    "--voice",
    "--run-tools-with",
    "--shell",
    "--find",
    "--claude",
    "--codex",
];

pub(crate) async fn run(args: &[OsString]) -> Option<ExitCode> {
    let (verb, given) = args.split_first()?;
    let done = match verb.to_str()? {
        "start" => asked(given)
            .and_then(|mut asked| start(&mut asked))
            .map(|()| ExitCode::SUCCESS),
        "open" => open(given).map(|()| ExitCode::SUCCESS),
        "stop" => stop(given).await,
        "code" => show_code(given).map(|()| ExitCode::SUCCESS),
        "put-server" => put_server(given),
        "setup" => account(given).await.map(|()| ExitCode::SUCCESS),
        "welcome" => cli::welcome(given).await.map(|()| ExitCode::SUCCESS),
        "autostart" => autostart(given).map(|()| ExitCode::SUCCESS),
        _ => return None,
    };
    Some(done.unwrap_or_else(|error| crate::failed(&error)))
}

/// What the server is to be started with, and what of it this needs to know.
pub(crate) struct Asked {
    args: Vec<OsString>,
    pub(crate) data: PathBuf,
    pub(crate) port: u16,
    address: Option<String>,
}

impl Asked {
    /// The address this computer opens it at.
    pub(crate) fn address_here(&self) -> String {
        match &self.address {
            Some(address) => address.clone(),
            None => format!("http://127.0.0.1:{}", self.port),
        }
    }
}

pub(crate) fn asked(given: &[OsString]) -> Result<Asked> {
    let mut args = written(&data_of(given)?.join(OPTIONS))?;
    args.extend_from_slice(given);
    // What is said last holds, as for the server itself.
    let value = |name: &str| value_of(&args, name);
    let port = match value("--port") {
        Some(port) => {
            let port = port.to_str().and_then(|port| port.parse().ok());
            port.context("the port is a number up to 65535")?
        }
        None => PORT,
    };
    let address = value("--address").and_then(|address| address.to_str().map(str::to_owned));
    let data = data_of(&args)?;
    Ok(Asked {
        args,
        data,
        port,
        address,
    })
}

fn value_of(args: &[OsString], name: &str) -> Option<OsString> {
    let pairs = args.windows(2).rev();
    pairs
        .filter(|pair| pair[0] == name)
        .map(|pair| pair[1].clone())
        .next()
}

pub(crate) fn data_of(args: &[OsString]) -> Result<PathBuf> {
    value_of(args, "--data")
        .map(PathBuf::from)
        .or_else(program::default_data)
        .context("say where to keep the data with --data")
}

/// The options of the file, one on each line, with its value on the next when it takes one.
fn written(file: &Path) -> Result<Vec<OsString>> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(text
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(OsString::from)
            .collect()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).with_context(|| format!("could not read {}", file.display())),
    }
}

/// A port nobody has, when the usual one is taken and none was asked for.
fn another_port(args: &[OsString]) -> Result<Option<u16>> {
    let taken = |port: u16| {
        let here = (Ipv4Addr::LOCALHOST, port);
        TcpStream::connect(here).is_ok() || TcpListener::bind(here).is_err()
    };
    if value_of(args, "--port").is_some() || !taken(PORT) {
        return Ok(None);
    }
    // Two apart, so that the one after it is left for the preview.
    let free = (PORT + 2..PORT + 200).step_by(2).find(|port| !taken(*port));
    free.map(Some).context("no port is free")
}

/// Keeps the port for the next times, with the other options the person wants every time.
fn keep_port(data: &Path, port: u16) -> Result<()> {
    let mut options = OpenOptions::new()
        .append(true)
        .create(true)
        .open(data.join(OPTIONS))?;
    write!(options, "\n--port\n{port}\n")?;
    Ok(())
}

/// Starts the server apart and waits until it answers. Nothing to do when one already does.
fn start(asked: &mut Asked) -> Result<()> {
    // With this data already at work, whatever holds the port is that server.
    let running = running_since(&asked.data).is_some();
    let moved = if running {
        None
    } else {
        another_port(&asked.args)?
    };
    if let Some(port) = moved {
        asked.port = port;
        asked
            .args
            .extend(["--port".into(), port.to_string().into()]);
    } else if check(asked.port).is_ok() {
        return Ok(());
    }
    create_private_folder(&asked.data)?;
    let log = asked.data.join(LOG);
    let errors = File::create(&log)?;
    let mut args = asked.args.clone();
    if value_of(&args, "--project").is_none() {
        // Never wherever this was started from, which may be the folder of the program.
        let home = program::home_folder().context("say where to work with --project")?;
        let project = home.join(PROJECT);
        fs::create_dir_all(&project)?;
        args.extend(["--project".into(), project.into()]);
    }
    let mut server = start_apart(&env::current_exe()?, &args, errors)?;
    for _ in 0..LOOKS {
        if check(asked.port).is_ok() {
            // Only once it answers there.
            return moved.map_or(Ok(()), |port| keep_port(&asked.data, port));
        }
        if server.try_wait()?.is_some() {
            break;
        }
        std::thread::sleep(LOOK_EVERY);
    }
    bail!("it did not start: see {}", log.display())
}

/// Starts it when needed, and opens the browser with a link that enters it once.
fn open(given: &[OsString]) -> Result<()> {
    let mut asked = asked(given)?;
    // A package of the system cannot set up, as root, what starts for each person: the first
    // opening does, as the setups of the other systems do at their end.
    let first =
        !asked.data.exists() && cli::installed::note().is_some_and(|note| note.package.is_some());
    if let Err(error) = start(&mut asked) {
        // With no window, the log is what there is to show.
        program::open_in_browser(&asked.data.join(LOG).to_string_lossy())?;
        return Err(error);
    }
    program::open_in_browser(&link(&asked.data, &asked.address_here())?)?;
    // Where the system has no services of the person, it still opens from the menu.
    if first && let Err(error) = autostart(&["on".into()]) {
        tracing::warn!(%error, "it will not start by itself");
    }
    Ok(())
}

/// Shows a code that does once what the one of the window does.
fn show_code(given: &[OsString]) -> Result<()> {
    println!("{}", code(&asked(given)?.data)?);
    Ok(())
}

/// For the setup of Windows, which runs this through `anarchy-botw`: puts a server with the
/// installer beside this program. There is no console at all for a terminal of the system to show,
/// which one only hidden would still have.
fn put_server(given: &[OsString]) -> Result<ExitCode> {
    let installer = env::current_exe()?.with_file_name("install.ps1");
    let mut words: Vec<OsString> = ["install", "--server", "--yes"].map(Into::into).to_vec();
    words.extend_from_slice(given);
    let (shell, args) = installer_run(&installer, &words);
    // Nothing is there to be asked: what would wait for an answer is told there is none.
    let ended = Command::new(shell)
        .args(args)
        .stdin(Stdio::null())
        .status()?;
    Ok(if ended.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// For a computer with no browser: starts the server when needed and says where to sign in, on
/// the site of the accounts, to join it to one. Nothing on a server started without accounts.
async fn account(given: &[OsString]) -> Result<()> {
    let mut asked = asked(given)?;
    start(&mut asked)?;
    cli::sign_in_page(&asked.data, None).await?;
    Ok(())
}

/// `autostart on|off`, with the options the server is to have then.
fn autostart(given: &[OsString]) -> Result<()> {
    let (word, options) = given.split_first().context("say on or off")?;
    let on = match word.to_str() {
        Some("on") => true,
        Some("off") => false,
        _ => bail!("say on or off"),
    };
    let kept = Autostart {
        program: env::current_exe()?,
        options: options.to_vec(),
    };
    kept.turn(on)
        .context("could not change what starts with the computer")
}

/// The options the server runs with, as starting with the computer keeps them: what holds from
/// any folder, without what `start` says by itself.
pub(crate) fn kept_options(given: &[OsString]) -> Result<Vec<OsString>> {
    let written = said(&written(&data_of(given)?.join(OPTIONS))?);
    let default_data = program::default_data();
    let default_project = program::home_folder().map(|home| home.join(PROJECT));
    let mut kept = Vec::new();
    for (name, value) in said(given) {
        let option = name.to_str().unwrap_or_default();
        // The data folder is where the options file is, so it is said whenever it is not the
        // usual one.
        let repeated = written.contains(&(name.clone(), value.clone()));
        if repeated && option != "--data" {
            continue;
        }
        let Some(mut value) = value else {
            kept.push(name);
            continue;
        };
        let names_a_path = PATHS.contains(&option)
            || PROGRAMS.contains(&option) && Path::new(&value).components().count() > 1;
        if names_a_path {
            value = path::absolute(&value)?.into_os_string();
        }
        let usual = match option {
            "--data" => default_data.as_deref(),
            "--project" => default_project.as_deref(),
            _ => None,
        };
        if usual != Some(Path::new(&value)) {
            kept.extend([name, value]);
        }
    }
    Ok(kept)
}

/// Each option with what it was last said to be. The ones that take nothing have none.
fn said(args: &[OsString]) -> Vec<(OsString, Option<OsString>)> {
    let mut said: Vec<(OsString, Option<OsString>)> = Vec::new();
    let mut args = args.iter();
    while let Some(name) = args.next() {
        let alone = FLAGS.iter().any(|flag| name == flag);
        let value = if alone { None } else { args.next().cloned() };
        said.retain(|(earlier, _)| earlier != name);
        said.push((name.clone(), value));
    }
    said
}

async fn stop(given: &[OsString]) -> Result<ExitCode> {
    let data = asked(given)?.data;
    Ok(if signals::ask_to_stop(&data).await? {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(NONE_RUNNING)
    })
}
