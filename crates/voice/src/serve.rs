//! Reads what the server asks, does it and answers, until the server goes or nothing was asked
//! for a while: then the program ends, and no model stays in memory.

use std::{collections::HashMap, io, sync::Arc, time::Duration};

use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    sync::mpsc,
    task::JoinSet,
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use crate::{
    engine::Engine,
    protocol::{Ask, Failure, Language, Reply, Request, Tell},
    spoken,
};

/// How long the program stays with nothing asked of it.
pub const IDLE: Duration = Duration::from_secs(10 * 60);
/// Pieces of sound that may wait to be written before the model waits too.
const PIECES: usize = 8;

/// What goes out: a line, and the sound that follows it.
type Out = (Reply, Vec<u8>);

/// # Errors
///
/// Fails when what comes in cannot be read or what goes out cannot be written.
pub async fn serve<E: Engine>(
    engine: Arc<E>,
    input: impl AsyncRead + Unpin,
    output: impl AsyncWrite + Unpin + Send + 'static,
    idle: Duration,
) -> io::Result<()> {
    let (out, mut queue) = mpsc::channel::<Out>(PIECES);
    let writer = tokio::spawn(async move {
        let mut output = output;
        while let Some((reply, sound)) = queue.recv().await {
            let mut line = serde_json::to_vec(&reply)?;
            line.push(b'\n');
            output.write_all(&line).await?;
            output.write_all(&sound).await?;
            output.flush().await?;
        }
        Ok::<_, io::Error>(())
    });

    let mut lines = BufReader::new(input).lines();
    let mut running = JoinSet::new();
    let mut stops = HashMap::<u64, CancellationToken>::new();
    let installing = Arc::new(std::sync::Mutex::new(CancellationToken::new()));
    loop {
        let line = tokio::select! {
            line = timeout(idle, lines.next_line()) => match line {
                Ok(line) => line?,
                // Left alone, unless something long is still being done.
                Err(_) if running.is_empty() => break,
                Err(_) => continue,
            },
            Some(_) = running.join_next(), if !running.is_empty() => continue,
        };
        let Some(line) = line else { break };
        let Ok(Request { id, ask }) = serde_json::from_str(&line) else {
            continue;
        };
        stops.retain(|_, stop| !stop.is_cancelled());
        let (engine, out) = (Arc::clone(&engine), out.clone());
        match ask {
            Ask::Status => tell(&out, id, Tell::Status(engine.status())).await,
            Ask::Stop { of } => {
                if let Some(stop) = stops.remove(&of) {
                    stop.cancel();
                }
            }
            Ask::CancelInstall => {
                lock(&installing).cancel();
                tell(&out, id, Tell::Done).await;
            }
            Ask::Install => {
                let cancel = CancellationToken::new();
                lock(&installing).clone_from(&cancel);
                let install = engine.install(cancel);
                running.spawn(async move {
                    tell(&out, id, finished(install.await)).await;
                });
            }
            Ask::Remove => {
                lock(&installing).cancel();
                running.spawn(async move {
                    let done = engine.remove().await;
                    tell(&out, id, finished(done)).await;
                });
            }
            Ask::Hear { files, names } => {
                running.spawn(async move {
                    let told = match engine.hear(files, names).await {
                        Ok(texts) => Tell::Heard { texts },
                        Err(why) => Tell::Failed { why },
                    };
                    tell(&out, id, told).await;
                });
            }
            Ask::Speak { text, language } => {
                let stop = CancellationToken::new();
                stops.insert(id, stop.clone());
                running.spawn(async move {
                    let done = tokio::select! {
                        () = stop.cancelled() => Ok(()),
                        done = speak(&*engine, &out, id, &text, language) => done,
                    };
                    stop.cancel();
                    tell(&out, id, finished(done)).await;
                });
            }
        }
    }
    running.shutdown().await;
    drop(out);
    writer.await.map_err(io::Error::other)?
}

async fn speak<E: Engine>(
    engine: &E,
    out: &mpsc::Sender<Out>,
    id: u64,
    text: &str,
    language: Language,
) -> Result<(), Failure> {
    for sentence in spoken::sentences(text, language) {
        let (sound, mut pieces) = mpsc::channel::<Vec<u8>>(PIECES);
        let forward = async {
            while let Some(piece) = pieces.recv().await {
                let bytes = piece.len();
                let reply = Reply {
                    id,
                    tell: Tell::Sound { bytes },
                };
                if out.send((reply, piece)).await.is_err() {
                    break;
                }
            }
        };
        let (made, ()) = tokio::join!(engine.speak(sentence, sound), forward);
        made?;
    }
    Ok(())
}

fn finished(done: Result<(), Failure>) -> Tell {
    match done {
        Ok(()) => Tell::Done,
        Err(why) => Tell::Failed { why },
    }
}

/// A server that stopped listening needs no answer.
async fn tell(out: &mpsc::Sender<Out>, id: u64, tell: Tell) {
    let _ = out.send((Reply { id, tell }, Vec::new())).await;
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
