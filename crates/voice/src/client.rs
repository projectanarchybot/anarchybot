//! The side of the server: starts the voice program when something is asked of it, and tells the
//! answers apart by the number of each request.

use std::{
    collections::HashMap,
    io,
    path::PathBuf,
    process::Stdio,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use anarchy_platform::process::{self, Helper};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout, Command},
    sync::mpsc,
};

use crate::protocol::{Ask, Failure, Heard, Language, Pause, Reply, Request, Status, Tell};

/// More than any piece of sound the program sends.
const LARGEST_PIECE: usize = 1024 * 1024;
/// Pieces the reader may be ahead of who takes them.
const WAITING: usize = 16;
/// Frames of sound that may wait for the program. Beyond them, the sound is lost rather than late.
const FRAMES: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error(transparent)]
    Failed(#[from] Failure),
    #[error("the voice program could not be run")]
    Program(#[source] io::Error),
    #[error("the voice program went away")]
    Gone,
}

type Told = (Tell, Vec<u8>);
type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<Told>>>>;

#[derive(Debug)]
struct Running {
    input: tokio::sync::Mutex<ChildStdin>,
    waiting: Waiting,
    /// Killed with the client.
    _child: Helper,
}

/// Cheap to clone: the clones share the program.
#[derive(Debug, Clone)]
pub struct Client(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    program: PathBuf,
    data: PathBuf,
    last: AtomicU64,
    running: tokio::sync::Mutex<Option<Arc<Running>>>,
}

/// The sound of what is being spoken. Dropped, the program stops making it.
#[derive(Debug)]
pub struct Speech {
    pieces: mpsc::Receiver<Told>,
    stop: Option<(Arc<Running>, u64, u64)>,
}

impl Speech {
    /// The next piece, or none at the end.
    pub async fn next(&mut self) -> Option<Result<Vec<u8>, ClientError>> {
        let ended = match self.pieces.recv().await {
            Some((Tell::Sound { .. }, sound)) => return Some(Ok(sound)),
            Some((Tell::Failed { why }, _)) => Some(Err(why.into())),
            Some(_) => None,
            None => self.stop.as_ref().map(|_| Err(ClientError::Gone)),
        };
        self.stop = None;
        ended
    }
}

impl Drop for Speech {
    fn drop(&mut self) {
        if let Some((running, of, id)) = self.stop.take() {
            let stop = Request {
                id,
                ask: Ask::Stop { of },
            };
            lock(&running.waiting).remove(&of);
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move { write(&running, &stop, &[]).await });
            }
        }
    }
}

/// Where the sound to be heard goes. Dropped, the program stops listening.
#[derive(Debug, Clone)]
pub struct Microphone(mpsc::Sender<Vec<u8>>);

impl Microphone {
    /// A frame of 16-bit samples. One that would have to wait is lost.
    pub fn feed(&self, frame: Vec<u8>) {
        let _ = self.0.try_send(frame);
    }
}

/// What the program understands of the sound.
#[derive(Debug)]
pub struct Listening(mpsc::Receiver<Told>);

impl Listening {
    /// The next thing understood, or none once the microphone was let go.
    pub async fn next(&mut self) -> Option<Result<Heard, ClientError>> {
        match self.0.recv().await? {
            (Tell::Speech, _) => Some(Ok(Heard::Speech)),
            (Tell::Partial { text }, _) => Some(Ok(Heard::Partial(text))),
            (Tell::Said { text }, _) => Some(Ok(Heard::Said(text))),
            (Tell::Released { text }, _) => Some(Ok(Heard::Released(text))),
            (Tell::Failed { why }, _) => Some(Err(why.into())),
            _ => None,
        }
    }
}

impl Client {
    /// `program` is run with `--data <data>`.
    #[must_use]
    pub fn new(program: PathBuf, data: PathBuf) -> Self {
        Self(Arc::new(Shared {
            program,
            data,
            last: AtomicU64::new(0),
            running: tokio::sync::Mutex::new(None),
        }))
    }

    /// # Errors
    ///
    /// Fails when the program cannot be run or goes away.
    pub async fn status(&self) -> Result<Status, ClientError> {
        match self.one(Ask::Status).await? {
            Tell::Status(status) => Ok(status),
            _ => Err(ClientError::Gone),
        }
    }

    /// Returns when all of it is there, which takes as long as the download does.
    ///
    /// # Errors
    ///
    /// Fails when it does not come through.
    pub async fn install(&self, english: bool) -> Result<(), ClientError> {
        self.done(Ask::Install { english }).await
    }

    /// # Errors
    ///
    /// Fails when the program cannot be run or goes away.
    pub async fn cancel_install(&self) -> Result<(), ClientError> {
        self.done(Ask::CancelInstall).await
    }

    /// # Errors
    ///
    /// Fails when what was downloaded cannot be removed.
    pub async fn remove(&self) -> Result<(), ClientError> {
        self.done(Ask::Remove).await
    }

    /// What was said in each recording. With `from`, the second they begin at, each stretch of
    /// speech is on a line after its time.
    ///
    /// # Errors
    ///
    /// Fails when the voice is off or a recording cannot be heard.
    pub async fn hear(
        &self,
        files: Vec<PathBuf>,
        names: Vec<String>,
        from: Option<u32>,
    ) -> Result<Vec<String>, ClientError> {
        match self.one(Ask::Hear { files, names, from }).await? {
            Tell::Heard { texts } => Ok(texts),
            _ => Err(ClientError::Gone),
        }
    }

    /// # Errors
    ///
    /// Fails when the program cannot be run.
    pub async fn speak(
        &self,
        text: String,
        language: Language,
        voice: &str,
        speed: u16,
    ) -> Result<Speech, ClientError> {
        let voice = voice.to_owned();
        let ask = Ask::Speak {
            text,
            language,
            voice,
            speed,
        };
        let (running, id, pieces) = self.ask(ask).await?;
        let stop = self.number();
        Ok(Speech {
            pieces,
            stop: Some((running, id, stop)),
        })
    }

    /// Hears as the person speaks.
    ///
    /// # Errors
    ///
    /// Fails when the program cannot be run.
    pub async fn listen(
        &self,
        language: Language,
        pause: Pause,
    ) -> Result<(Microphone, Listening), ClientError> {
        let (running, id, answers) = self.ask(Ask::Listen { language, pause }).await?;
        let stop = self.number();
        let (frames, mut queue) = mpsc::channel::<Vec<u8>>(FRAMES);
        tokio::spawn(async move {
            while let Some(frame) = queue.recv().await {
                let bytes = frame.len();
                let request = Request {
                    id: stop,
                    ask: Ask::Frames { of: id, bytes },
                };
                if write(&running, &request, &frame).await.is_err() {
                    break;
                }
            }
            let request = Request {
                id: stop,
                ask: Ask::Stop { of: id },
            };
            let _ = write(&running, &request, &[]).await;
            lock(&running.waiting).remove(&id);
        });
        Ok((Microphone(frames), Listening(answers)))
    }

    async fn done(&self, ask: Ask) -> Result<(), ClientError> {
        match self.one(ask).await? {
            Tell::Done => Ok(()),
            _ => Err(ClientError::Gone),
        }
    }

    /// Asks what has one answer.
    async fn one(&self, ask: Ask) -> Result<Tell, ClientError> {
        let (running, id, mut answers) = self.ask(ask).await?;
        let answer = answers.recv().await;
        lock(&running.waiting).remove(&id);
        match answer {
            Some((Tell::Failed { why }, _)) => Err(why.into()),
            Some((tell, _)) => Ok(tell),
            None => Err(ClientError::Gone),
        }
    }

    async fn ask(
        &self,
        ask: Ask,
    ) -> Result<(Arc<Running>, u64, mpsc::Receiver<Told>), ClientError> {
        let id = self.number();
        let request = Request { id, ask };
        // A program that ended for being left alone is only found out by writing to it.
        for _ in 0..2 {
            let running = self.running().await?;
            let (sender, answers) = mpsc::channel(WAITING);
            lock(&running.waiting).insert(id, sender);
            if write(&running, &request, &[]).await.is_ok() {
                return Ok((running, id, answers));
            }
            self.0.running.lock().await.take();
        }
        Err(ClientError::Gone)
    }

    fn number(&self) -> u64 {
        self.0.last.fetch_add(1, Ordering::Relaxed) + 1
    }

    async fn running(&self) -> Result<Arc<Running>, ClientError> {
        let mut running = self.0.running.lock().await;
        if let Some(running) = running.as_mut() {
            return Ok(Arc::clone(running));
        }
        let mut command = Command::new(&self.0.program);
        command
            .arg("--data")
            .arg(&self.0.data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let (child, input, output) = process::helper(command).map_err(ClientError::Program)?;
        let started = Arc::new(Running {
            input: tokio::sync::Mutex::new(input),
            waiting: Waiting::default(),
            _child: child,
        });
        *running = Some(Arc::clone(&started));
        let shared = Arc::downgrade(&self.0);
        let waiting = Arc::clone(&started.waiting);
        tokio::spawn(async move {
            // However it ends, the next request starts another.
            let _ = read(output, &waiting).await;
            if let Some(shared) = shared.upgrade() {
                let mut running = shared.running.lock().await;
                running.take_if(|one| Arc::ptr_eq(&one.waiting, &waiting));
            }
            lock(&waiting).clear();
        });
        Ok(started)
    }
}

async fn write(running: &Running, request: &Request, sound: &[u8]) -> io::Result<()> {
    let mut line = serde_json::to_vec(request)?;
    line.push(b'\n');
    line.extend_from_slice(sound);
    let mut input = running.input.lock().await;
    input.write_all(&line).await?;
    input.flush().await
}

async fn read(output: ChildStdout, waiting: &Waiting) -> io::Result<()> {
    let mut output = BufReader::new(output);
    let mut line = String::new();
    loop {
        line.clear();
        if output.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let Reply { id, tell } = serde_json::from_str(&line)?;
        let mut sound = Vec::new();
        if let Tell::Sound { bytes } = tell {
            if bytes > LARGEST_PIECE {
                return Err(io::ErrorKind::InvalidData.into());
            }
            sound.resize(bytes, 0);
            output.read_exact(&mut sound).await?;
        }
        let sender = lock(waiting).get(&id).cloned();
        if let Some(sender) = sender {
            // Who stopped listening needs no more of it.
            let _ = sender.send((tell, sound)).await;
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
