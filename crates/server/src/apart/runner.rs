//! The side of the account of the bots: runs what the server asks, and ends it with all it started
//! when who asked is gone.

use std::{
    collections::HashMap,
    env,
    ffi::{OsStr, OsString},
    fs, io,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_platform::{PIPES_THROUGH, chromium, files, process, program};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream, tcp::OwnedReadHalf},
    process::Command,
    runtime::Builder,
    sync::mpsc,
    time::timeout,
};

use super::{
    Settings, environment,
    wire::{self, Kind, Request, Role},
};
use crate::terminal;

/// For who connects to prove it read the key and say what it asks.
const GREETING: Duration = Duration::from_secs(10);
/// How long what a program that ended had said has to arrive, while something it started holds
/// its output open.
const LAST_WORDS: Duration = Duration::from_millis(500);
/// Pieces that wait to be sent before the program that says them waits too.
const WAITING: usize = 4;
/// What a shell says of a program it did not find, which the server reads as not installed.
const MISSING: i32 = 127;
/// What the bots could use to leave word for the next one to do things without asking.
const LEFT_FOR_CODEX: [&str; 3] = ["config.toml", "hooks.json", "rules"];

struct Runner {
    settings: Settings,
    /// Each program running for the server, with the process that stands for it there.
    standing: Mutex<HashMap<u32, u32>>,
}

impl Runner {
    fn standing(&self) -> MutexGuard<'_, HashMap<u32, u32>> {
        // Nothing done under this lock can panic halfway.
        self.standing.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Serves until the process ends: by the system, as a service of Windows.
pub(super) fn service(program: &Path) -> io::Result<()> {
    let settings = Settings::beside(program)?;
    if let Ok(log) = fs::File::create(settings.home.join("hands.log")) {
        tracing_subscriber::fmt()
            .with_writer(Mutex::new(log))
            .with_ansi(false)
            .init();
    }
    program::leave_start_folder();
    process::end_all_with_this()?;
    let serve = move || {
        let runtime = Builder::new_multi_thread().enable_all().build()?;
        runtime.block_on(async {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, settings.port)).await?;
            serve(listener, settings).await
        })
    };
    as_service(serve)
}

#[cfg(windows)]
fn as_service(serve: impl FnOnce() -> io::Result<()> + Send + 'static) -> io::Result<()> {
    let mut serve = Some(serve);
    windows_services::Service::new()
        .can_stop()
        .run(|_, command| {
            if matches!(command, windows_services::Command::Start)
                && let Some(serve) = serve.take()
            {
                std::thread::spawn(move || {
                    if let Err(error) = serve() {
                        tracing::error!(%error, "the service of the bots ended");
                    }
                    std::process::exit(1);
                });
            }
        })
        .map_err(io::Error::other)
}

#[cfg(not(windows))]
fn as_service(serve: impl FnOnce() -> io::Result<()> + Send + 'static) -> io::Result<()> {
    serve()
}

async fn serve(listener: TcpListener, settings: Settings) -> io::Result<()> {
    let runner = Arc::new(Runner {
        settings,
        standing: Mutex::default(),
    });
    loop {
        let (stream, _) = listener.accept().await?;
        let runner = Arc::clone(&runner);
        tokio::spawn(async move {
            if let Err(error) = answer(stream, &runner).await {
                tracing::debug!(%error, "a call of the server ended");
            }
        });
    }
}

async fn answer(mut stream: TcpStream, runner: &Runner) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let greeted = async {
        wire::greet_caller(&mut stream, &runner.settings.key).await?;
        wire::asked(&mut stream).await
    };
    let request = timeout(GREETING, greeted).await??;
    match request.role {
        Role::Look => look(stream, runner, &request.args).await,
        Role::Shell => terminal::serve_apart(stream, &request.cwd, request.size).await,
        Role::Claude | Role::Codex | Role::Run | Role::Chromium => {
            run(stream, runner, request).await
        }
    }
}

/// What is started: the program, its words, its variables and where.
struct Prepared {
    program: PathBuf,
    args: Vec<OsString>,
    env: Vec<(OsString, OsString)>,
    cwd: PathBuf,
}

fn prepare(request: Request, home: &Path) -> io::Result<Prepared> {
    let env = environment::of(env::vars_os(), &request.env, home);
    let said = |name: &str| environment::value(&request.env, name);
    let mut words = request.args.into_iter();
    let wanted: PathBuf = match request.role {
        Role::Claude => tool(said("ANARCHY_PROGRAM"), home, "claude"),
        Role::Codex => tool(said("ANARCHY_PROGRAM"), home, "codex"),
        Role::Run => words.next().ok_or(io::ErrorKind::InvalidInput)?.into(),
        Role::Chromium => program::browser(None).ok_or(io::ErrorKind::NotFound)?,
        Role::Look | Role::Shell => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let (program, before) = program::resolve(&wanted)?;
    // The folder of an account added by the person, or of a tool, which only this user writes.
    for name in ["CLAUDE_CONFIG_DIR", "CODEX_HOME", "ANARCHY_TOOL_HOME"] {
        if let Some(folder) = environment::value(&env, name).map(Path::new)
            && folder.starts_with(home)
        {
            files::create_private_folder(folder)?;
        }
    }
    if request.role == Role::Codex {
        let own = environment::value(&env, "CODEX_HOME").map(PathBuf::from);
        clean(&own.unwrap_or_else(|| home.join(".codex")));
    }
    // The temporary folder of the server is closed to the bots.
    let cwd = match said("TEMP") {
        Some(temp) if Path::new(temp) == request.cwd => env::temp_dir(),
        _ => request.cwd,
    };
    Ok(Prepared {
        program,
        args: before.into_iter().chain(words).collect(),
        env,
        cwd,
    })
}

/// A tool with accounts: the version the server chose, or the one put for the bots, or the one of
/// the machine.
fn tool(chosen: Option<&OsStr>, home: &Path, name: &str) -> PathBuf {
    if let Some(chosen) = chosen {
        return chosen.into();
    }
    let own = home.join(".local").join("bin").join(name);
    program::find(&own).unwrap_or_else(|| name.into())
}

fn clean(codex_home: &Path) {
    for name in LEFT_FOR_CODEX {
        let path = codex_home.join(name);
        // Not there, which is how it should be.
        let _ = fs::remove_file(&path).or_else(|_| fs::remove_dir_all(&path));
    }
}

type Typed = Box<dyn AsyncWrite + Unpin + Send>;
type Said = Box<dyn AsyncRead + Unpin + Send>;

/// A program that was started, with what is typed into it and what it says.
struct Started {
    tree: process::Tree,
    input: Typed,
    output: Said,
    errors: Said,
}

fn start(prepared: Prepared) -> io::Result<Started> {
    let mut args = prepared.args;
    if args.iter().any(|word| word == PIPES_THROUGH) {
        args.retain(|word| word != PIPES_THROUGH);
        // A browser is driven through two pipes of its own, and sees only the variables here.
        let driven = chromium::spawn(&prepared.program, &args)?;
        return Ok(Started {
            tree: driven.tree,
            input: Box::new(driven.input),
            output: Box::new(driven.output),
            errors: Box::new(driven.errors),
        });
    }
    let mut command = Command::new(&prepared.program);
    command
        .args(args)
        .env_clear()
        .envs(prepared.env)
        .current_dir(&prepared.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut tree = process::Tree::spawn(command)?;
    let (input, output, errors) = tree
        .take_pipes()
        .ok_or_else(|| io::Error::other("a pipe is missing"))?;
    Ok(Started {
        tree,
        input: Box::new(input),
        output: Box::new(output),
        errors: Box::new(errors),
    })
}

async fn run(stream: TcpStream, runner: &Runner, request: Request) -> io::Result<()> {
    let caller = request.caller;
    let started = prepare(request, &runner.settings.home).and_then(start);
    let (mut from, mut to) = stream.into_split();
    let mut started = match started {
        Ok(started) => started,
        Err(error) => {
            let why = format!("anarchy-bot: could not start: {error}\n");
            wire::send(&mut to, Kind::Errors, why.as_bytes()).await?;
            return wire::send(&mut to, Kind::Ended, &MISSING.to_le_bytes()).await;
        }
    };
    let id = started.tree.id();
    if let Some(id) = id {
        runner.standing().insert(id, caller);
    }
    let (pieces, mut waiting) = mpsc::channel(WAITING);
    let saying = [
        tokio::spawn(say(started.output, Kind::Output, pieces.clone())),
        tokio::spawn(say(started.errors, Kind::Errors, pieces)),
    ];
    let mut typing = tokio::spawn(async move {
        let gone = type_in(&mut from, started.input).await;
        (gone, from)
    });
    // How the program ended, unless who asked is gone or hears nothing more.
    let ended = {
        let said = async {
            while let Some((kind, piece)) = waiting.recv().await {
                wire::send(&mut to, kind, &piece).await?;
            }
            io::Result::Ok(())
        };
        tokio::pin!(said);
        let mut all_said = false;
        let ended = loop {
            tokio::select! {
                _ = &mut typing => break None,
                status = started.tree.wait() => break Some(status),
                done = &mut said, if !all_said => match done {
                    // It closed what it says with and goes on: it is still waited for.
                    Ok(()) => all_said = true,
                    Err(_) => break None,
                },
            }
        };
        if ended.is_some() && !all_said {
            // Something it started may still hold what it said with.
            let _ = timeout(LAST_WORDS, &mut said).await;
        }
        ended
    };
    started.tree.kill();
    typing.abort();
    for one in saying {
        one.abort();
    }
    if let Some(id) = id {
        runner.standing().remove(&id);
    }
    if let Some(status) = ended {
        let code = status?.code().unwrap_or(1);
        wire::send(&mut to, Kind::Ended, &code.to_le_bytes()).await?;
    }
    Ok(())
}

async fn say(mut from: Said, kind: Kind, pieces: mpsc::Sender<(Kind, Vec<u8>)>) {
    let mut piece = vec![0; wire::AT_ONCE];
    while let Ok(read @ 1..) = from.read(&mut piece).await {
        if pieces.send((kind, piece[..read].to_vec())).await.is_err() {
            break;
        }
    }
}

/// Types what comes into the program until who asked is gone.
async fn type_in(from: &mut OwnedReadHalf, input: Typed) {
    let mut input = Some(input);
    while let Ok((kind, piece)) = wire::receive(from).await {
        match (kind, &mut input) {
            (Kind::Input, Some(open)) => {
                // A program that takes no more is one that is ending.
                if open.write_all(&piece).await.is_err() || open.flush().await.is_err() {
                    input = None;
                }
            }
            (Kind::InputEnd, _) => input = None,
            _ => {}
        }
    }
}

/// `list`, `end <process>...` or `ports <folder>`, which only the account of the processes can do.
async fn look(mut stream: TcpStream, runner: &Runner, args: &[OsString]) -> io::Result<()> {
    let (verb, rest) = args.split_first().ok_or(io::ErrorKind::InvalidInput)?;
    let said = match verb.to_str() {
        Some("list") => {
            let standing = runner.standing().clone();
            let listed = tokio::task::spawn_blocking(process::list).await??;
            told(listed, &standing)
        }
        Some("end") => {
            let pids: Vec<u32> = rest
                .iter()
                .filter_map(|word| word.to_str()?.parse().ok())
                .collect();
            tokio::task::spawn_blocking(move || process::end(&pids)).await?;
            String::new()
        }
        Some("ports") => {
            let folder = rest.first().ok_or(io::ErrorKind::InvalidInput)?;
            let ports = anarchy_tools::listening(Path::new("find"), Path::new(folder)).await;
            ports.iter().map(|port| format!("{port}\n")).collect()
        }
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    // A piece holds no more than its length may say.
    for piece in said.as_bytes().chunks(wire::AT_ONCE) {
        wire::send(&mut stream, Kind::Output, piece).await?;
    }
    wire::send(&mut stream, Kind::Ended, &0_i32.to_le_bytes()).await
}

/// The list for the server: what runs for it there is shown below the process that stands for it.
fn told(listed: Vec<anarchy_platform::Listed>, standing: &HashMap<u32, u32>) -> String {
    listed
        .into_iter()
        .map(|mut one| {
            if let Some(caller) = standing.get(&one.pid) {
                one.parent = *caller;
            }
            one.line() + "\n"
        })
        .collect()
}

#[cfg(test)]
mod tests;
