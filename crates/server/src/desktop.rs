//! What a person does with a program left running with no window: `anarchy-bot start|open|stop|code`,
//! with the options the server takes. Those the person wants every time, such as serving the
//! other machines of the house, are written one on each line in `options.txt` in the data folder.
//! `autostart on|off` starts it, or no longer does, when the person signs in.

use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

use anarchy_platform::{files::create_private_folder, program, signals, start_apart};
use anarchy_server::{check, code, link};
use anyhow::{Context, Result, bail};

const OPTIONS: &str = "options.txt";
/// What the server started without a window says went wrong.
const LOG: &str = "server.log";
/// The folder under the home of the person where the agents work when not told.
const PROJECT: &str = "anarchy-bot";
/// How often it is asked whether it is up, and how many times.
const LOOK_EVERY: Duration = Duration::from_millis(100);
const LOOKS: u32 = 600;
/// What `stop` ends with when no server was running, which the installer asks.
const NONE_RUNNING: u8 = 2;

pub(crate) async fn run(args: &[OsString]) -> Option<ExitCode> {
    let (verb, given) = args.split_first()?;
    let done = match verb.to_str()? {
        "start" => asked(given)
            .and_then(|asked| start(&asked))
            .map(|()| ExitCode::SUCCESS),
        "open" => open(given).map(|()| ExitCode::SUCCESS),
        "stop" => stop(given).await,
        "code" => show_code(given).map(|()| ExitCode::SUCCESS),
        "autostart" => autostart(given).map(|()| ExitCode::SUCCESS),
        _ => return None,
    };
    Some(done.unwrap_or_else(|error| {
        eprintln!("anarchy-bot: {error:#}");
        ExitCode::FAILURE
    }))
}

/// What the server is to be started with, and what of it this needs to know.
struct Asked {
    args: Vec<OsString>,
    data: PathBuf,
    port: u16,
    address: Option<String>,
}

fn asked(given: &[OsString]) -> Result<Asked> {
    let mut args = written(&data_of(given)?.join(OPTIONS))?;
    args.extend_from_slice(given);
    // What is said last holds, as for the server itself.
    let value = |name: &str| value_of(&args, name);
    let port = match value("--port") {
        Some(port) => {
            let port = port.to_str().and_then(|port| port.parse().ok());
            port.context("the port is a number up to 65535")?
        }
        None => 4317,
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

fn data_of(args: &[OsString]) -> Result<PathBuf> {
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

/// Starts the server apart and waits until it answers. Nothing to do when one already does.
fn start(asked: &Asked) -> Result<()> {
    if check(asked.port).is_ok() {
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
            return Ok(());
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
    let asked = asked(given)?;
    if let Err(error) = start(&asked) {
        // With no window, the log is what there is to show.
        program::open_in_browser(&asked.data.join(LOG).to_string_lossy())?;
        return Err(error);
    }
    let address = match &asked.address {
        Some(address) => address.clone(),
        None => format!("http://127.0.0.1:{}", asked.port),
    };
    program::open_in_browser(&link(&asked.data, &address)?)?;
    Ok(())
}

/// Shows a code that does once what the one of the window does. With `--wait <words>`, for a window
/// opened only for it, it also says them and stays until Enter.
fn show_code(given: &[OsString]) -> Result<()> {
    println!("{}", code(&asked(given)?.data)?);
    if let Some(words) = value_of(given, "--wait") {
        println!("{}", words.to_string_lossy());
        std::io::stdin().read_line(&mut String::new())?;
    }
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
    let start: Vec<OsString> = [OsString::from("start")]
        .into_iter()
        .chain(options.iter().cloned())
        .collect();
    let stop: Vec<OsString> = [OsString::from("stop")]
        .into_iter()
        .chain(options.iter().cloned())
        .collect();
    program::autostart(on, &env::current_exe()?, &start, &stop)
        .context("could not change what starts with the computer")
}

async fn stop(given: &[OsString]) -> Result<ExitCode> {
    let data = asked(given)?.data;
    Ok(if signals::ask_to_stop(&data).await? {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(NONE_RUNNING)
    })
}
