//! Asks a server on this machine how it is, for whoever watches over it.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpStream},
    time::Duration,
};

use anyhow::{Context, Result, bail};

use crate::{entry::CERTIFICATE, http::HEALTH};

const PATIENCE: Duration = Duration::from_secs(5);
/// More than the headers of the answer.
const LONGEST: u64 = 4096;

/// How the certificate of the server is, when it serves HTTPS itself.
///
/// # Errors
///
/// Fails when no healthy server answers on this port.
pub fn check(port: u16) -> Result<Option<String>> {
    let address = (Ipv4Addr::LOCALHOST, port);
    let mut stream = TcpStream::connect(address).context("no server is listening")?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    write!(
        stream,
        "GET {HEALTH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )?;
    let mut answer = String::new();
    stream
        .take(LONGEST)
        .read_to_string(&mut answer)
        .context("no answer")?;
    if !answer.starts_with("HTTP/1.1 204") {
        bail!("the server is not well");
    }
    let certificate = answer.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case(CERTIFICATE)
            .then(|| value.trim().to_owned())
    });
    Ok(certificate)
}
