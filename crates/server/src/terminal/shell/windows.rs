//! A shell on a pseudo console of Windows, which comes from `portable-pty`. Its ends can only be
//! read and written by waiting, so each has a thread of its own, never one of the runtime.
//!
//! The shell is put in a Job Object, which ends all it started when closed. It is put there just
//! after it starts, before anything can be typed into it.

use std::{
    ffi::OsStr,
    io::{self, Read, Write},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

use anarchy_platform::{env::inherited, relayed};
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::{
    sync::{mpsc, watch},
    task::spawn_blocking,
    time::sleep,
};
use tokio_util::sync::CancellationToken;
use win32job::{ExtendedLimitInfo, Job};

use super::{GRACE, PIECE, Size};
use crate::apart::{
    Settings, relay,
    wire::{self, Kind, Request, Role},
};

/// What the console asks first, to draw where the cursor already is, and the answer of a window
/// just opened. Nothing is shown until it is answered, and there may be no browser yet.
const WHERE: &[u8] = b"\x1b[6n";
const AT_THE_TOP: &[u8] = b"\x1b[1;1R";
/// Pieces of output that wait to be taken: past them, the program that writes waits too.
const WAITING: usize = 4;

/// The end of the console kept while it is open. Closing it ends the console.
type Console = Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>;

pub(in super::super) struct Shell {
    pub(super) read: Output,
    pub(super) write: Input,
    pub(super) child: Process,
}

pub(super) struct Output {
    pieces: mpsc::Receiver<Vec<u8>>,
    /// What of a piece did not fit where it was read to.
    left: Vec<u8>,
}

pub(super) struct Input {
    typed: mpsc::Sender<Vec<u8>>,
    window: Window,
}

/// What is resized: the console here, or the one of the account of the bots.
enum Window {
    Console(Console),
    Apart(watch::Sender<Size>),
}

pub(super) struct Process {
    console: Console,
    job: Option<Job>,
    ended: CancellationToken,
    /// Closes the connection with a shell of the account of the bots.
    apart: Option<CancellationToken>,
}

pub(in super::super) fn spawn(program: &Path, folder: &Path, size: Size) -> io::Result<Shell> {
    if relayed(program) {
        return of_the_bots(program, folder, size);
    }
    let pair = native_pty_system()
        .openpty(window(size))
        .map_err(io::Error::other)?;
    let mut command = CommandBuilder::new(program);
    let is_powershell = program
        .file_stem()
        .and_then(OsStr::to_str)
        .is_some_and(|name| {
            name.eq_ignore_ascii_case("powershell") || name.eq_ignore_ascii_case("pwsh")
        });
    if is_powershell {
        command.arg("-NoLogo");
    }
    command.cwd(folder);
    command.env_clear();
    for (name, value) in inherited() {
        command.env(name, value);
    }
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");

    let mut ends_all = ExtendedLimitInfo::new();
    ends_all.limit_kill_on_job_close();
    let job = Job::create_with_limit_info(&ends_all).map_err(io::Error::other)?;
    let output = pair.master.try_clone_reader().map_err(io::Error::other)?;
    let input = pair.master.take_writer().map_err(io::Error::other)?;
    let mut child = pair
        .slave
        .spawn_command(command)
        .map_err(io::Error::other)?;
    drop(pair.slave);
    let in_job = child
        .as_raw_handle()
        .ok_or_else(|| io::Error::other("the shell has no handle"))
        .and_then(|handle| {
            job.assign_process(handle as isize)
                .map_err(io::Error::other)
        });
    if let Err(error) = in_job {
        // Failing means it already ended.
        let _ = child.kill();
        return Err(error);
    }

    let ended = CancellationToken::new();
    let gone = ended.clone();
    let (typed, to_type) = mpsc::channel(1);
    let (shown, pieces) = mpsc::channel(WAITING);
    let answers = typed.clone();
    thread::spawn(move || {
        // However it ended, or failed to be waited for, it is over.
        let _ = child.wait();
        gone.cancel();
    });
    thread::spawn(move || read_out(output, &shown, &answers));
    thread::spawn(move || write_in(input, to_type));
    let console: Console = Arc::new(Mutex::new(Some(pair.master)));
    Ok(Shell {
        read: Output {
            pieces,
            left: Vec::new(),
        },
        write: Input {
            typed,
            window: Window::Console(Arc::clone(&console)),
        },
        child: Process {
            console,
            job: Some(job),
            ended,
            apart: None,
        },
    })
}

/// A shell of the account of the bots, which its service keeps: what is typed and shown goes
/// through the connection with it.
fn of_the_bots(program: &Path, folder: &Path, size: Size) -> io::Result<Shell> {
    let settings = Settings::beside(program)?;
    let request = Request {
        role: Role::Shell,
        args: Vec::new(),
        env: Vec::new(),
        cwd: folder.to_owned(),
        caller: std::process::id(),
        size: (size.cols, size.rows),
    };
    let (typed, mut to_type) = mpsc::channel::<Vec<u8>>(1);
    let (shown, pieces) = mpsc::channel(WAITING);
    let (resize, mut sizes) = watch::channel(size);
    let (ended, close) = (CancellationToken::new(), CancellationToken::new());
    let (gone, closed) = (ended.clone(), close.clone());
    tokio::spawn(async move {
        let through = async {
            let stream = relay::call(&settings).await?;
            let (mut from, mut to) = stream.into_split();
            wire::ask(&mut to, &request).await?;
            let typing = async {
                loop {
                    tokio::select! {
                        next = to_type.recv() => match next {
                            Some(next) => wire::send(&mut to, Kind::Input, &next).await?,
                            None => break,
                        },
                        Ok(()) = sizes.changed() => {
                            let Size { cols, rows } = *sizes.borrow_and_update();
                            let [a, b] = cols.to_le_bytes();
                            let [c, d] = rows.to_le_bytes();
                            wire::send(&mut to, Kind::Size, &[a, b, c, d]).await?;
                        }
                    }
                }
                io::Result::Ok(())
            };
            let hearing = async {
                loop {
                    match wire::receive(&mut from).await? {
                        (Kind::Output, piece) => {
                            // Failing means nobody takes it any more.
                            let _ = shown.send(piece).await;
                        }
                        (Kind::Ended, _) => return io::Result::Ok(()),
                        _ => {}
                    }
                }
            };
            tokio::select! {
                done = typing => done,
                done = hearing => done,
            }
        };
        tokio::select! {
            () = closed.cancelled() => {}
            done = through => {
                if let Err(error) = done {
                    tracing::warn!(%error, "a terminal of the account of the bots ended");
                }
            }
        }
        gone.cancel();
    });
    Ok(Shell {
        read: Output {
            pieces,
            left: Vec::new(),
        },
        write: Input {
            typed,
            window: Window::Apart(resize),
        },
        child: Process {
            console: Console::default(),
            job: None,
            ended,
            apart: Some(close),
        },
    })
}

/// Hands on what the console writes, until it is closed. It is read to its end even when nobody
/// takes it any more: a console cannot close while it still has something to say.
fn read_out(
    mut output: Box<dyn Read + Send>,
    shown: &mpsc::Sender<Vec<u8>>,
    answers: &mpsc::Sender<Vec<u8>>,
) {
    let mut piece = vec![0; PIECE];
    let mut asked = false;
    while let Ok(read @ 1..) = output.read(&mut piece) {
        let mut got = piece[..read].to_vec();
        if !asked && let Some(at) = got.windows(WHERE.len()).position(|part| part == WHERE) {
            asked = true;
            got.drain(at..at + WHERE.len());
            // Failing means the terminal is ending.
            let _ = answers.blocking_send(AT_THE_TOP.to_vec());
        }
        if !got.is_empty() {
            // Failing means nobody takes it any more.
            let _ = shown.blocking_send(got);
        }
    }
}

fn write_in(mut input: Box<dyn Write + Send>, mut typed: mpsc::Receiver<Vec<u8>>) {
    while let Some(typed) = typed.blocking_recv() {
        if input.write_all(&typed).is_err() {
            break;
        }
    }
}

fn window(size: Size) -> PtySize {
    PtySize {
        rows: size.rows,
        cols: size.cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn open(console: &Console) -> MutexGuard<'_, Option<Box<dyn MasterPty + Send>>> {
    // Nothing done under this lock can panic halfway.
    console.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Output {
    pub(super) async fn read(&mut self, piece: &mut [u8]) -> io::Result<usize> {
        if self.left.is_empty() {
            match self.pieces.recv().await {
                Some(next) => self.left = next,
                None => return Ok(0),
            }
        }
        let read = self.left.len().min(piece.len());
        piece[..read].copy_from_slice(&self.left[..read]);
        self.left.drain(..read);
        Ok(read)
    }
}

impl Input {
    pub(super) async fn write(&mut self, typed: &[u8]) -> io::Result<usize> {
        let sent = self.typed.send(typed.to_vec()).await;
        sent.map_err(|_| io::ErrorKind::BrokenPipe)?;
        Ok(typed.len())
    }

    pub(super) fn resize(&mut self, size: Size) -> io::Result<()> {
        match &self.window {
            Window::Console(console) => match &*open(console) {
                Some(console) => console.resize(window(size)).map_err(io::Error::other),
                None => Ok(()),
            },
            Window::Apart(resize) => {
                resize.send_replace(size);
                Ok(())
            }
        }
    }
}

impl Process {
    /// Waits for the shell itself.
    pub(super) async fn wait(&mut self) {
        self.ended.cancelled().await;
    }

    /// Ends the shell and all it started: closing the console asks them to leave, and closing the
    /// job ends those that stayed.
    pub(super) async fn end(&mut self) {
        if let Some(apart) = &self.apart {
            apart.cancel();
        }
        let console = open(&self.console).take();
        // Closing may wait for the programs to leave.
        let closed = spawn_blocking(move || drop(console));
        sleep(GRACE).await;
        drop(self.job.take());
        self.wait().await;
        // Only fails if closing panicked, and then there is nothing to close.
        let _ = closed.await;
    }
}
