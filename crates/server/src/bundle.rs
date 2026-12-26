//! All the files of one message in one `.zip`, written while it is sent: never whole in memory
//! nor on the disk.

use std::{
    collections::HashSet,
    fs::File,
    io::{self, BufWriter, Write},
    path::PathBuf,
    sync::Arc,
};

use anarchy_core::Who;
use anarchy_store::{Attachment, ConversationId, MessageId};
use axum::{
    Extension,
    body::Body,
    extract::{Path, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use tokio::sync::mpsc;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{App, attachments};

/// How much is gathered before it is handed to the network.
const PIECE: usize = 64 * 1024;
/// Pieces waiting for who downloads: a slow one holds the reading back.
const AHEAD: usize = 4;

pub(crate) async fn download(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path((conversation_id, message_id)): Path<(ConversationId, MessageId)>,
) -> Response {
    let files = app
        .core
        .message_files(&who.person, conversation_id, message_id)
        .await;
    let files = match files {
        Ok(files) => files,
        Err(error) => return attachments::refuse(&error),
    };
    let (sender, receiver) = mpsc::channel(AHEAD);
    tokio::task::spawn_blocking(move || {
        if let Err(error) = write(files, Sink(sender.clone())) {
            // The answer is already on its way: a cut one tells the browser it is not whole.
            let _ = sender.blocking_send(Err(error));
        }
    });
    let pieces = stream::unfold(receiver, |mut receiver| async {
        receiver.recv().await.map(|piece| (piece, receiver))
    });
    // The page gives the name, in its language.
    let headers = attachments::kept_headers_unsized(
        "application/zip",
        HeaderValue::from_static("attachment"),
    );
    (headers, Body::from_stream(pieces)).into_response()
}

struct Sink(mpsc::Sender<io::Result<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
        self.0
            .blocking_send(Ok(piece.to_vec()))
            .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))?;
        Ok(piece.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write(files: Vec<(Attachment, PathBuf)>, to: impl Write) -> io::Result<()> {
    let mut buffered = BufWriter::with_capacity(PIECE, to);
    let mut archive = ZipWriter::new_stream(&mut buffered);
    let mut taken = HashSet::new();
    for (attachment, path) in files {
        // Photos and videos are already packed: packing them again only costs the processor.
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(
                u64::try_from(attachment.bytes).is_ok_and(|bytes| bytes >= u32::MAX.into()),
            );
        archive
            .start_file(entry_name(&attachment.name, &mut taken), options)
            .map_err(io::Error::other)?;
        io::copy(&mut File::open(path)?, &mut archive)?;
    }
    archive.finish().map_err(io::Error::other)?;
    buffered.flush()
}

/// A name of the person as one inside an archive: no folder, nothing hidden, none twice.
fn entry_name(name: &str, taken: &mut HashSet<String>) -> String {
    let plain: String = name
        .chars()
        .map(|one| match one {
            '/' | '\\' | ':' => '_',
            one if one.is_control() => '_',
            one => one,
        })
        .collect();
    let plain = plain.trim_start_matches('.').trim();
    let plain = if plain.is_empty() { "file" } else { plain };
    let (stem, ending) = match plain.rsplit_once('.') {
        Some((stem, ending)) => (stem, format!(".{ending}")),
        None => (plain, String::new()),
    };
    let mut free = plain.to_owned();
    let mut next = 2;
    while !taken.insert(free.to_lowercase()) {
        free = format!("{stem} ({next}){ending}");
        next += 1;
    }
    free
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_cannot_leave_the_folder_it_is_opened_into_nor_repeat() {
        let mut taken = HashSet::new();
        let names = [
            ("../../etc/passwd", "_.._etc_passwd"),
            (r"C:\notas.txt", "C__notas.txt"),
            (".profile", "profile"),
            ("notas.txt", "notas.txt"),
            ("Notas.txt", "Notas (2).txt"),
            ("...", "file"),
        ];
        for (given, expected) in names {
            assert_eq!(entry_name(given, &mut taken), expected, "{given}");
        }
    }
}
