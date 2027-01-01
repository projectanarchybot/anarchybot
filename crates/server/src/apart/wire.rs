//! What is said between the server and the service of the account of the bots. Each proves to the
//! other that it read the key before anything else is said: a program that took the place of
//! either, on the same machine, gets nothing and is given nothing. After it, what is asked, and
//! then pieces in both directions.

use std::{ffi::OsString, io, path::PathBuf};

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::access;

const NONCE: usize = 32;
const TAG: usize = 32;
const CALLER: &[u8] = b"anarchy-bot caller";
const RUNNER: &[u8] = b"anarchy-bot runner";
/// The words and variables of one program, long prompts among them.
const LONGEST_REQUEST: u32 = 4 * 1024 * 1024;
const LONGEST_PIECE: u32 = 1024 * 1024;
/// Read at once of what is passed on.
pub(super) const AT_ONCE: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Role {
    Claude,
    Codex,
    /// A program named by the first word.
    Run,
    Chromium,
    /// The processes of the bots, told and ended.
    Look,
    /// A terminal of the person.
    Shell,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Request {
    pub(crate) role: Role,
    pub(crate) args: Vec<OsString>,
    pub(crate) env: Vec<(OsString, OsString)>,
    pub(crate) cwd: PathBuf,
    /// The process that stands for the program, in the list of the server.
    pub(crate) caller: u32,
    /// Columns and rows of a terminal.
    pub(crate) size: (u16, u16),
}

/// What a piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Input,
    InputEnd,
    Size,
    Output,
    Errors,
    /// How the program ended, in four bytes.
    Ended,
}

impl Kind {
    const ALL: [Self; 6] = [
        Self::Input,
        Self::InputEnd,
        Self::Size,
        Self::Output,
        Self::Errors,
        Self::Ended,
    ];
}

fn tag(key: &[u8], side: &[u8], runner: &[u8], caller: &[u8]) -> io::Result<Hmac<Sha256>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(io::Error::other)?;
    for part in [side, runner, caller] {
        mac.update(part);
    }
    Ok(mac)
}

fn nonce() -> io::Result<[u8; NONCE]> {
    access::random().map_err(io::Error::other)
}

fn refused() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "the other side has no key")
}

/// The side of the service, which says its number first and gives nothing before it was answered.
pub(crate) async fn greet_caller(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    key: &[u8],
) -> io::Result<()> {
    let mine = nonce()?;
    stream.write_all(&mine).await?;
    let mut said = [0; NONCE + TAG];
    stream.read_exact(&mut said).await?;
    let (theirs, proof) = said.split_at(NONCE);
    tag(key, CALLER, &mine, theirs)?
        .verify_slice(proof)
        .map_err(|_| refused())?;
    let proof = tag(key, RUNNER, &mine, theirs)?.finalize().into_bytes();
    stream.write_all(&proof).await
}

pub(crate) async fn greet_runner(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    key: &[u8],
) -> io::Result<()> {
    let mut theirs = [0; NONCE];
    stream.read_exact(&mut theirs).await?;
    let mine = nonce()?;
    let mut said = mine.to_vec();
    said.extend_from_slice(&tag(key, CALLER, &theirs, &mine)?.finalize().into_bytes());
    stream.write_all(&said).await?;
    let mut proof = [0; TAG];
    stream.read_exact(&mut proof).await?;
    tag(key, RUNNER, &theirs, &mine)?
        .verify_slice(&proof)
        .map_err(|_| refused())
}

pub(crate) async fn ask(to: &mut (impl AsyncWrite + Unpin), request: &Request) -> io::Result<()> {
    let said = serde_json::to_vec(request).map_err(io::Error::other)?;
    let length = u32::try_from(said.len())
        .ok()
        .filter(|length| *length <= LONGEST_REQUEST)
        .ok_or_else(|| io::Error::other("too much was asked"))?;
    to.write_all(&length.to_le_bytes()).await?;
    to.write_all(&said).await
}

pub(crate) async fn asked(from: &mut (impl AsyncRead + Unpin)) -> io::Result<Request> {
    let said = block(from, LONGEST_REQUEST).await?;
    serde_json::from_slice(&said).map_err(io::Error::other)
}

async fn block(from: &mut (impl AsyncRead + Unpin), longest: u32) -> io::Result<Vec<u8>> {
    let length = from.read_u32_le().await?;
    if length > longest {
        return Err(io::Error::other("a piece is too long"));
    }
    let mut said = vec![0; length as usize];
    from.read_exact(&mut said).await?;
    Ok(said)
}

pub(crate) async fn send(
    to: &mut (impl AsyncWrite + Unpin),
    kind: Kind,
    piece: &[u8],
) -> io::Result<()> {
    let length = u32::try_from(piece.len()).map_err(io::Error::other)?;
    let mut head = [kind as u8, 0, 0, 0, 0];
    head[1..].copy_from_slice(&length.to_le_bytes());
    to.write_all(&head).await?;
    to.write_all(piece).await?;
    to.flush().await
}

/// The next piece. Not to be given up halfway: what was read of one would be lost.
pub(crate) async fn receive(from: &mut (impl AsyncRead + Unpin)) -> io::Result<(Kind, Vec<u8>)> {
    let kind = from.read_u8().await?;
    let kind = Kind::ALL
        .into_iter()
        .find(|one| *one as u8 == kind)
        .ok_or_else(|| io::Error::other("a piece of no kind"))?;
    Ok((kind, block(from, LONGEST_PIECE).await?))
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use tokio::io::duplex;

    use super::*;

    #[tokio::test]
    async fn only_who_has_the_key_is_heard() -> Result<()> {
        for (theirs, heard) in [(&b"the key"[..], true), (b"another", false)] {
            let (mut runner, mut caller) = duplex(1024);
            let (served, called) = tokio::join!(
                async {
                    let served = greet_caller(&mut runner, b"the key").await;
                    drop(runner);
                    served
                },
                async {
                    let called = greet_runner(&mut caller, theirs).await;
                    drop(caller);
                    called
                }
            );

            ensure!(
                served.is_ok() == heard && called.is_ok() == heard,
                "{heard}"
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn pieces_come_out_as_they_went_in_and_too_long_a_one_is_refused() -> Result<()> {
        let (mut to, mut from) = duplex(1024);

        send(&mut to, Kind::Errors, b"what went wrong").await?;

        assert_eq!(
            receive(&mut from).await?,
            (Kind::Errors, b"what went wrong".to_vec())
        );
        to.write_all(&[Kind::Output as u8, 255, 255, 255, 255])
            .await?;
        ensure!(receive(&mut from).await.is_err());
        Ok(())
    }
}
