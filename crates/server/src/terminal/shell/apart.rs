//! The side of the account of the bots of a terminal: the shell runs here, and the server shows it.

use std::{io, path::Path};

use anarchy_platform::program;
use tokio::{
    net::TcpStream,
    sync::{mpsc, watch},
    time::timeout,
};

use super::{LAST_WORDS, PIECE, Shell, system, type_in};
use crate::apart::wire::{self, Kind};

/// A shell in `folder` for who is at the other end of `stream`, until either is gone.
pub(crate) async fn serve_apart(
    stream: TcpStream,
    folder: &Path,
    (cols, rows): (u16, u16),
) -> io::Result<()> {
    let size = super::super::window(cols, rows);
    let Shell {
        mut read,
        write,
        mut child,
    } = system::spawn(&program::default_shell(), folder, size)?;
    let (mut from, mut to) = stream.into_split();
    let (keys, typed) = mpsc::channel(1);
    let (resize, sizes) = watch::channel(size);
    let typing = tokio::spawn(type_in(write, typed, sizes));
    let mut hearing = tokio::spawn(async move {
        while let Ok((kind, piece)) = wire::receive(&mut from).await {
            match (kind, piece.as_slice()) {
                (Kind::Input, _) => {
                    if keys.send(piece).await.is_err() {
                        break;
                    }
                }
                (Kind::Size, &[a, b, c, d]) => {
                    let (cols, rows) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
                    resize.send_replace(super::super::window(cols, rows));
                }
                _ => {}
            }
        }
    });
    let mut piece = vec![0; PIECE];
    loop {
        tokio::select! {
            _ = &mut hearing => break,
            () = child.wait() => {
                while let Ok(Ok(got @ 1..)) = timeout(LAST_WORDS, read.read(&mut piece)).await {
                    wire::send(&mut to, Kind::Output, &piece[..got]).await?;
                }
                wire::send(&mut to, Kind::Ended, &0_i32.to_le_bytes()).await?;
                break;
            }
            got = read.read(&mut piece) => match got {
                Ok(got @ 1..) if wire::send(&mut to, Kind::Output, &piece[..got]).await.is_ok() => {}
                _ => break,
            },
        }
    }
    typing.abort();
    hearing.abort();
    child.end().await;
    Ok(())
}
