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
    pace::Pace,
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
    let served = serve(engine, tokio::io::stdin(), tokio::io::stdout(), IDLE).await;
    if let Err(error) = &served {
        eprintln!("{name}: {error}");
    }
    // The read that waits for the next request cannot be cut short: the program would stay only to
    // take that request and lose it. Ended here, the server finds it gone and starts another.
    process::exit(i32::from(served.is_err()))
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
            Ask::Hear { files, names, from } => {
                running.spawn(async move {
                    let told = match engine.hear(files, names, from).await {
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
                speed,
            } => {
                let stop = CancellationToken::new();
                stops.insert(id, stop.clone());
                running.spawn(async move {
                    let done = tokio::select! {
                        () = stop.cancelled() => Ok(()),
                        done = speak(&*engine, &out, id, &text, (language, &voice, speed)) => done,
                    };
                    stop.cancel();
                    tell(&out, id, finished(done)).await;
                });
            }
            Ask::Listen { language, pause } => {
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
                                Heard::Released(text) => Tell::Released { text },
                            };
                            tell(&out, id, what).await;
                        }
                    };
                    let listened = engine.listen(language, pause, frames, heard);
                    let (done, ()) = tokio::join!(listened, forward);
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
    (language, voice, speed): (Language, &str, u16),
) -> Result<(), Failure> {
    let language = spoken::language_of(text).unwrap_or(language);
    for sentence in spoken::sentences(text, language) {
        let (sound, mut pieces) = mpsc::channel::<Vec<u8>>(PIECES);
        let forward = async {
            let mut pace = Pace::new(speed);
            while let Some(piece) = pieces.recv().await {
                if !send_sound(out, id, pace.push(&piece)).await {
                    return;
                }
            }
            send_sound(out, id, pace.finish()).await;
        };
        let said = engine.speak(sentence, language, voice.to_owned(), sound);
        let (made, ()) = tokio::join!(said, forward);
        made?;
    }
    Ok(())
}

/// `false` when the server does not take any more.
async fn send_sound(out: &mpsc::Sender<Out>, id: u64, sound: Vec<u8>) -> bool {
    if sound.is_empty() {
        return true;
    }
    let tell = Tell::Sound { bytes: sound.len() };
    out.send((Reply { id, tell }, sound)).await.is_ok()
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
