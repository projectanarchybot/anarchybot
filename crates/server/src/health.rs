//! Asks a server on this machine how it is, for whoever watches over it.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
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
    check_at(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
}

/// The same for a server that listens at another address of this machine.
pub(crate) fn check_at(address: SocketAddr) -> Result<Option<String>> {
    let mut stream =
        TcpStream::connect_timeout(&address, PATIENCE).context("no server is listening")?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    // By the name of this machine, which the server answers to wherever it listens.
    let host = SocketAddr::from((Ipv4Addr::LOCALHOST, address.port()));
    write!(
        stream,
        "GET {HEALTH} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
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
