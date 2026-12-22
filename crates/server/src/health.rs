//! Asks a server on this machine how it is, for whoever watches over it.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpStream},
    time::Duration,
};

use anyhow::{Context, Result, bail};

use crate::http::HEALTH;

const PATIENCE: Duration = Duration::from_secs(5);

/// # Errors
///
/// Fails when no healthy server answers on this port.
pub fn check(port: u16) -> Result<()> {
    let address = (Ipv4Addr::LOCALHOST, port);
    let mut stream = TcpStream::connect(address).context("no server is listening")?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    write!(
        stream,
        "GET {HEALTH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )?;
    let mut start = [0; 12];
    stream.read_exact(&mut start).context("no answer")?;
    if start != *b"HTTP/1.1 204" {
        bail!("the server is not well");
    }
    Ok(())
}
