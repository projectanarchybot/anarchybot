//! Reads what the server asks, does it and answers, until the server goes or nothing was asked
//! for a while: then the program ends, and no model stays in memory.

use std::{
    collections::HashMap,
    env, io,
    path::PathBuf,
    process::{self, ExitCode},
    sync::Arc,
    time::Duration,
};

use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    sync::mpsc,
    task::JoinSet,
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use crate::{
    engine::Engine,
    protocol::{Ask, Failure, Heard, Language, Reply, Request, Tell},
    spoken,
};

/// How long the program stays with nothing asked of it.
pub const IDLE: Duration = Duration::from_secs(10 * 60);
/// Pieces of sound that may wait to be written before the model waits too.
const PIECES: usize = 8;
/// Frames of sound that may wait to be heard. Beyond them, the sound is lost rather than late.
const FRAMES: usize = 64;
/// More than any frame the server sends.
const LARGEST_FRAME: usize = 64 * 1024;

/// What goes out: a line, and the sound that follows it.
type Out = (Reply, Vec<u8>);

/// The whole of a program run as `<name> --data <folder>`, serving on its pipes.
pub async fn program<E: Engine>(name: &str, engine: impl FnOnce(PathBuf) -> E) -> ExitCode {
    let mut args = env::args_os().skip(1);
    let (option, data, rest) = (args.next(), args.next(), args.next());
    let (Some("--data"), Some(data), None) =
        (option.as_deref().and_then(|o| o.to_str()), data, rest)
    else {
        eprintln!("usage: {name} --data <folder>");
        return ExitCode::FAILURE;
    };
    let engine = Arc::new(engine(PathBuf::from(data)));
    let done = serve(engine, tokio::io::stdin(), tokio::io::stdout(), IDLE).await;
    // The process has to be ended here: the thread that reads the input cannot be stopped, and the
    // runtime would wait for it. A program left alone would stay until the next request woke that
    // read, take it with it and leave it unanswered.
    match done {
        Ok(()) => process::exit(0),
        Err(error) => {
            eprintln!("{name}: {error}");
            process::exit(1)
        }
    }
}

/// # Errors
///
/// Fails when what comes in cannot be read or what goes out cannot be written.
pub async fn serve<E: Engine>(
    engine: Arc<E>,
    input: impl AsyncRead + Unpin + Send + 'static,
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

    // A task of its own reads, so that waiting can be cut short without losing half a frame.
    let (asked, mut requests) = mpsc::channel(PIECES);
    let reader = tokio::spawn(read(input, asked));
    let mut listening = HashMap::<u64, mpsc::Sender<Vec<u8>>>::new();
    let mut running = JoinSet::new();
    let mut stops = HashMap::<u64, CancellationToken>::new();
    let installing = Arc::new(std::sync::Mutex::new(CancellationToken::new()));
    loop {
        let next = tokio::select! {
            next = timeout(idle, requests.recv()) => match next {
                Ok(next) => next,
                // Left alone, unless something long is still being done.
                Err(_) if running.is_empty() => break,
                Err(_) => continue,
            },
            Some(_) = running.join_next(), if !running.is_empty() => continue,
        };
        let Some((Request { id, ask }, frame)) = next else {
            break;
        };
        stops.retain(|_, stop| !stop.is_cancelled());
        let (engine, out) = (Arc::clone(&engine), out.clone());
        match ask {
            Ask::Status => tell(&out, id, Tell::Status(engine.status())).await,
            Ask::Frames { of, .. } => {
                if let Some(sound) = listening.get(&of) {
                    let _ = sound.try_send(frame);
                }
            }
            Ask::Stop { of } => {
                listening.remove(&of);
                if let Some(stop) = stops.remove(&of) {
                    stop.cancel();
                }
            }
            Ask::CancelInstall => {
                lock(&installing).cancel();
                tell(&out, id, Tell::Done).await;
            }
            Ask::Install { english } => {
                let cancel = CancellationToken::new();
                lock(&installing).clone_from(&cancel);
                let install = engine.install(english, cancel);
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
            Ask::Speak {
                text,
                language,
                voice,
            } => {
                let stop = CancellationToken::new();
                stops.insert(id, stop.clone());
                running.spawn(async move {
                    let done = tokio::select! {
                        () = stop.cancelled() => Ok(()),
                        done = speak(&*engine, &out, id, &text, language, &voice) => done,
                    };
                    stop.cancel();
                    tell(&out, id, finished(done)).await;
                });
            }
            Ask::Listen { language } => {
                let (sound, frames) = mpsc::channel(FRAMES);
                listening.insert(id, sound);
                running.spawn(async move {
                    let (heard, mut told) = mpsc::channel(PIECES);
                    let forward = async {
                        while let Some(heard) = told.recv().await {
                            let what = match heard {
                                Heard::Speech => Tell::Speech,
                                Heard::Partial(text) => Tell::Partial { text },
                                Heard::Said(text) => Tell::Said { text },
                            };
                            tell(&out, id, what).await;
                        }
                    };
                    let (done, ()) = tokio::join!(engine.listen(language, frames, heard), forward);
                    tell(&out, id, finished(done)).await;
                });
            }
        }
    }
    reader.abort();
    listening.clear();
    running.shutdown().await;
    drop(out);
    writer.await.map_err(io::Error::other)?
}

/// The requests, each with the sound that follows it, until the input ends or makes no sense.
async fn read(
    input: impl AsyncRead + Unpin,
    asked: mpsc::Sender<(Request, Vec<u8>)>,
) -> io::Result<()> {
    let mut input = BufReader::new(input);
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let Ok(request) = serde_json::from_str::<Request>(&line) else {
            continue;
        };
        let mut frame = Vec::new();
        if let Ask::Frames { bytes, .. } = request.ask {
            if bytes > LARGEST_FRAME {
                return Err(io::ErrorKind::InvalidData.into());
            }
            frame.resize(bytes, 0);
            input.read_exact(&mut frame).await?;
        }
        if asked.send((request, frame)).await.is_err() {
            return Ok(());
        }
    }
}

async fn speak<E: Engine>(
    engine: &E,
    out: &mpsc::Sender<Out>,
    id: u64,
    text: &str,
    language: Language,
    voice: &str,
) -> Result<(), Failure> {
    let language = spoken::language_of(text).unwrap_or(language);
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
        let said = engine.speak(sentence, language, voice.to_owned(), sound);
        let (made, ()) = tokio::join!(said, forward);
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
