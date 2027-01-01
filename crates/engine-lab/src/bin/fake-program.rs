//! Imitates the server in the first minutes of a new version, for whoever watches over it. The one
//! just put in place, which has the one it replaced beside it, behaves as the file `behaviour` of
//! the data says; the one of before is well. Each says in the data that it is up.

use std::{env, ffi::OsString, fs, path::PathBuf, process};

use anarchy_platform::signals;
use anarchy_server::Alive;
use anyhow::{Context, Result, bail};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::main]
async fn main() -> Result<()> {
    // `--data <folder>`, as the server is started.
    let data = PathBuf::from(env::args_os().nth(2).context("no data")?);
    let program = env::current_exe()?;
    let mut before = OsString::from(&program);
    before.push(".old");
    let new = PathBuf::from(before).exists();
    let behaviour = match new {
        true => fs::read_to_string(data.join("behaviour"))?,
        false => String::new(),
    };
    if behaviour == "ends" {
        bail!("it does not get up");
    }
    let mut stop = signals::Stop::listen(&data)?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let alive = Alive::begin(&data, listener.local_addr()?)?;
    if behaviour == "falls" {
        bail!("it falls");
    }
    let up = if new { "new-up" } else { "old-up" };
    fs::write(data.join(up), process::id().to_string())?;
    // Those of one that answers nothing are held open.
    let mut held = Vec::new();
    let answer = match behaviour.as_str() {
        // As a server whose database does not answer says.
        "sick" => "503 Service Unavailable",
        _ => "204 No Content",
    };
    loop {
        let (mut socket, _) = tokio::select! {
            asked = stop.asked() => break asked?,
            came = listener.accept() => came?,
        };
        if behaviour == "hangs" {
            held.push(socket);
            continue;
        }
        // The whole of what is asked, which may come in pieces: a connection closed with some
        // of it unread is cut, and the answer with it.
        let (mut asked, mut piece) = (Vec::new(), [0; 1024]);
        while !asked.ends_with(b"\r\n\r\n") {
            match socket.read(&mut piece).await? {
                0 => break,
                came => asked.extend_from_slice(&piece[..came]),
            }
        }
        if asked.is_empty() {
            continue;
        }
        let head = format!("HTTP/1.1 {answer}\r\nConnection: close\r\n\r\n");
        socket.write_all(head.as_bytes()).await?;
        socket.shutdown().await?;
    }
    alive.goodbye();
    stop.keep_until_exit();
    Ok(())
}
