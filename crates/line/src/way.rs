//! The connection one home of an account opens to another, to go out by its internet: the list of
//! homes the service signs, which tells each the keys of the others, and what every connection
//! inside it begins with. It is a visit like any other, so that the bridge passes bytes it cannot
//! read, and inside it the frames of the line.

use std::io;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::{
    Identity, Purpose,
    frame::broken,
    ticket::{opened, signed},
};

/// The name of the protocol in the greeting of TLS. A home that does not speak it refuses the
/// greeting.
pub const WAY_ALPN: &[u8] = b"anarchy-way/1";
/// The only ports a home opens for another: those of the web.
pub const WAY_PORTS: [u16; 2] = [80, 443];
/// The longest list read: it goes in one message of the line.
const LARGEST: usize = 14 * 1024;
/// A name of the DNS, its port and the end of the line.
const LONGEST_ASKED: usize = 264;

/// One home of an account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherHome {
    pub key: String,
    pub name: String,
    /// Where the bridge takes the visitors of the name.
    pub port: u16,
    /// What the person calls this computer.
    pub label: String,
    /// Its person let the others go out by its internet.
    #[serde(default)]
    pub lends: bool,
}

/// The homes of an account, as the service tells one of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Homes {
    /// The public key of the home it is for.
    pub home: String,
    /// When it was made, in seconds since 1970, so that an old one is not taken again.
    pub made: i64,
    /// The others of the account.
    pub homes: Vec<OtherHome>,
}

impl Homes {
    #[must_use]
    pub fn sign(&self, key: &Identity) -> String {
        signed(self, Purpose::Homes, key)
    }

    /// The list for `home` signed by the holder of `key`, made no earlier than `since`.
    #[must_use]
    pub fn read(written: &str, key: &str, home: &str, since: i64) -> Option<Self> {
        let list: Self = opened(written, Purpose::Homes, key, LARGEST)?;
        (list.home == home && list.made >= since).then_some(list)
    }
}

/// What a home answers a connection asked of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    Done,
    /// This home opens no such place.
    Forbidden,
    /// The place did not answer.
    Unreachable,
    /// What is lent a month is used up.
    Over,
}

impl Opened {
    fn byte(self) -> u8 {
        match self {
            Self::Done => 0,
            Self::Forbidden => 1,
            Self::Unreachable => 2,
            Self::Over => 3,
        }
    }

    fn of(byte: u8) -> Option<Self> {
        [Self::Done, Self::Forbidden, Self::Unreachable, Self::Over]
            .into_iter()
            .find(|one| one.byte() == byte)
    }
}

/// Asks, on a connection just opened, for it to be connected to `host` and `port`.
///
/// # Errors
///
/// Fails when the connection is gone or answers what is no answer.
pub async fn ask(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    host: &str,
    port: u16,
) -> io::Result<Opened> {
    let wanted = format!("{host}:{port}\n");
    stream.write_all(wanted.as_bytes()).await?;
    Opened::of(stream.read_u8().await?).ok_or_else(|| broken("an answer that is none"))
}

/// What a connection just taken asks for: a host, as it is written in an address, and a port.
///
/// # Errors
///
/// Fails when the connection is gone or asks for nothing that is written so.
pub async fn asked(stream: &mut (impl AsyncRead + Unpin)) -> io::Result<(String, u16)> {
    let mut written = Vec::new();
    // A byte at a time: what comes after is of the place asked for.
    loop {
        match stream.read_u8().await? {
            b'\n' => break,
            byte if written.len() < LONGEST_ASKED => written.push(byte),
            _ => return Err(broken("too long a place")),
        }
    }
    let written = String::from_utf8(written).map_err(|_| broken("a place that is not one"))?;
    let (host, port) = written
        .rsplit_once(':')
        .filter(|(host, _)| !host.is_empty())
        .ok_or_else(|| broken("a place with no port"))?;
    let port = port.parse().map_err(|_| broken("a port that is not one"))?;
    Ok((host.to_owned(), port))
}

/// # Errors
///
/// Fails when the connection is gone.
pub async fn answer(stream: &mut (impl AsyncWrite + Unpin), opened: Opened) -> io::Result<()> {
    stream.write_u8(opened.byte()).await
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn list(home: &str) -> Homes {
        Homes {
            home: home.to_owned(),
            made: 100,
            homes: vec![OtherHome {
                key: "another".to_owned(),
                name: "a.example.org".to_owned(),
                port: 443,
                label: "Casa".to_owned(),
                lends: true,
            }],
        }
    }

    /// Catches a list a bridge made up, one of another home, and an old one brought back.
    #[test]
    fn a_list_of_homes_is_only_the_one_the_service_signed_for_this_home() -> Result<()> {
        let (service, _) = Identity::make()?;
        let written = list("mine").sign(&service);
        let read = |home: &str, since| Homes::read(&written, &service.public(), home, since);

        assert_eq!(read("mine", 100), Some(list("mine")));
        assert_eq!(read("theirs", 0), None);
        assert_eq!(read("mine", 101), None, "older than one already taken");
        let another = Identity::make()?.0.public();
        assert_eq!(Homes::read(&written, &another, "mine", 0), None);
        let (ticket_of_it, _) = Identity::make()?;
        let forged = list("mine").sign(&ticket_of_it);
        assert_eq!(Homes::read(&forged, &service.public(), "mine", 0), None);
        Ok(())
    }

    /// Catches a place read short or long, which would send bytes to another.
    #[tokio::test]
    async fn a_place_is_asked_for_and_read_as_written() -> Result<()> {
        let (mut asking, mut home) = tokio::io::duplex(1024);
        let heard = tokio::spawn(async move {
            let place = asked(&mut home).await?;
            answer(&mut home, Opened::Forbidden).await?;
            io::Result::Ok(place)
        });
        let told = ask(&mut asking, "[2001:db8::1]", 443).await?;

        assert_eq!(told, Opened::Forbidden);
        let place = heard.await.context("the home stopped")??;
        assert_eq!(place, ("[2001:db8::1]".to_owned(), 443));
        for nothing in [&b"nothing\n"[..], b":80\n", b"a:x\n", b"a:70000\n"] {
            assert!(asked(&mut &nothing[..]).await.is_err());
        }
        let long = vec![b'a'; LONGEST_ASKED + 2];
        assert!(asked(&mut &long[..]).await.is_err());
        Ok(())
    }
}
