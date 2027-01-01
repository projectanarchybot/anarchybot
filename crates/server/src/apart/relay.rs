//! The side of the server: what a copy of the program does while it stands for another. It passes
//! on what it is told and what it hears, and ends as the program ended. When it is ended, the
//! connection closes and the other side ends the program with all it started.

use std::{env, io, net::Ipv4Addr, path::Path, time::Duration};

use anarchy_platform::program;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    runtime::Builder,
    time::sleep,
};

use super::{
    Settings,
    wire::{self, Kind, Request, Role},
};

/// For the service of the bots to start, as after the machine did.
const TRIES: u32 = 100;
const BETWEEN: Duration = Duration::from_millis(100);

fn role_of(name: &str) -> Option<Role> {
    match name {
        "claude" => Some(Role::Claude),
        "codex" => Some(Role::Codex),
        "run" => Some(Role::Run),
        "chromium" => Some(Role::Chromium),
        "look" => Some(Role::Look),
        _ => None,
    }
}

/// Stands for `name` until it ends, and says with what.
pub(super) fn stand_for(program: &Path, name: &str) -> io::Result<i32> {
    let role = role_of(name).ok_or_else(|| io::Error::other("this stands for nothing"))?;
    let settings = Settings::beside(program)?;
    let request = Request {
        role,
        args: env::args_os().skip(1).collect(),
        // Who starts this gives it only what the program may see.
        env: env::vars_os().collect(),
        cwd: env::current_dir()?,
        caller: std::process::id(),
        size: (0, 0),
    };
    // Windows would look for libraries where an agent writes.
    program::leave_start_folder();
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let ended = runtime.block_on(async {
        let stream = call(&settings).await?;
        pass(
            stream,
            &request,
            tokio::io::stdin(),
            tokio::io::stdout(),
            tokio::io::stderr(),
        )
        .await
    });
    // What reads the keyboard may wait for a line that never comes, and dropping would wait for it.
    runtime.shutdown_background();
    ended
}

/// A connection with the service of the bots, each side proved to the other.
pub(crate) async fn call(settings: &Settings) -> io::Result<TcpStream> {
    let mut left = TRIES;
    let mut stream = loop {
        match TcpStream::connect((Ipv4Addr::LOCALHOST, settings.port)).await {
            Ok(stream) => break stream,
            Err(_) if left > 0 => left -= 1,
            Err(error) => return Err(error),
        }
        sleep(BETWEEN).await;
    };
    stream.set_nodelay(true)?;
    wire::greet_runner(&mut stream, &settings.key).await?;
    Ok(stream)
}

/// Asks for `request` and passes on what is typed and what is said, until it ends.
pub(super) async fn pass(
    stream: TcpStream,
    request: &Request,
    mut typed: impl AsyncRead + Unpin + Send + 'static,
    mut output: impl AsyncWrite + Unpin,
    mut errors: impl AsyncWrite + Unpin,
) -> io::Result<i32> {
    let (mut from, mut to) = stream.into_split();
    wire::ask(&mut to, request).await?;
    let typing = tokio::spawn(async move {
        let mut piece = vec![0; wire::AT_ONCE];
        while let Ok(read @ 1..) = typed.read(&mut piece).await {
            wire::send(&mut to, Kind::Input, &piece[..read]).await?;
        }
        wire::send(&mut to, Kind::InputEnd, &[]).await?;
        // Kept open: closing it would say that nobody waits for the program any more.
        Ok::<_, io::Error>(to)
    });
    let code = loop {
        let (kind, piece) = wire::receive(&mut from).await?;
        match kind {
            Kind::Output => {
                output.write_all(&piece).await?;
                output.flush().await?;
            }
            Kind::Errors => {
                errors.write_all(&piece).await?;
                errors.flush().await?;
            }
            Kind::Ended => {
                let code = piece.as_slice().try_into().map_err(io::Error::other)?;
                break i32::from_le_bytes(code);
            }
            Kind::Input | Kind::InputEnd | Kind::Size => {}
        }
    };
    typing.abort();
    Ok(code)
}
