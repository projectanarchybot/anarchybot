//! What the computer that is left does: makes the file of the move, sends it from wherever the
//! other has it, and waits for the other to answer with it in place before it calls itself moved.

use std::{
    fs,
    io::{self, SeekFrom},
    path::Path,
    sync::Arc,
    time::Duration,
};

use anarchy_line::Peer;
use anarchy_store::SCHEMA_VERSION;
use axum::body::Bytes;
use tokio::{
    fs::File,
    io::{AsyncReadExt as _, AsyncSeekExt as _},
    task::spawn_blocking,
    time::{Instant, sleep},
};
use tokio_util::sync::CancellationToken;

use super::{
    DONE, HELLO, Move, MoveTarget, PART, PARTS, Phase, Problem, digest,
    target::{Have, Hello, Standing},
};
use crate::{App, anywhere::Dialled, moving};

/// The file of the move, inside the data, while it is sent.
const ARCHIVE: &str = "move-out.tar.gz";
/// Failures in a row after which the move is given up: with the waits, some minutes.
const TRIES: u32 = 12;
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// For the other to start again with what came, and be reached again.
const STARTS_WITHIN: Duration = Duration::from_secs(10 * 60);
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// Removes the file of a move, which holds everything.
pub(super) fn clear(data: &Path) {
    match fs::remove_file(data.join(ARCHIVE)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            tracing::error!(%error, "could not remove the file of a move");
        }
        _ => {}
    }
}

pub(super) fn start(app: &Arc<App>, left: Move, stop: CancellationToken) {
    let app = Arc::clone(app);
    let tasks = app.tasks.clone();
    let ended = app.stop.clone();
    tasks.spawn(async move {
        let mut left = left;
        let moving = go(&app, &mut left, &stop);
        // Cut by the end of the server, it is gone on with at the next start.
        let done = tokio::select! {
            done = moving => done,
            () = stop.cancelled() => return,
            () = ended.cancelled() => return,
        };
        if let Err(problem) = &done {
            left.phase = Phase::Failed;
            left.problem = Some(*problem);
        } else {
            left.phase = Phase::Moved;
        }
        note(&app, &stop, &left);
        clear(&app.data);
        // Failed, this computer goes on as before: nothing of it was touched.
        if done.is_err()
            && left.resume
            && !stop.is_cancelled()
            && let Err(error) = app.core.resume_all().await
        {
            tracing::error!(error = &error as &dyn std::error::Error, "could not go on");
        }
    });
}

fn note(app: &App, stop: &CancellationToken, left: &Move) {
    if let Err(error) = app.relocating.keep(stop, left) {
        tracing::error!(error = %format!("{error:#}"), "could not keep how the move stands");
    }
    app.hub.mark_changed();
}

/// A connection to the other computer, and what it says of itself when asked with `hello`.
async fn ask(
    app: &App,
    peer: &Peer,
    sha256: &str,
    bytes: u64,
    resume: bool,
    replace: bool,
) -> Result<(Dialled, Standing), Problem> {
    let unreached = |error: anyhow::Error| {
        tracing::info!(error = %format!("{error:#}"), "the other computer is not reached yet");
        Problem::Unreachable
    };
    let brought = app.anywhere.pass_to(peer).await.map_err(unreached)?;
    let mut line = app.anywhere.dial(peer).await.map_err(unreached)?;
    let hello = Hello {
        brought,
        sha256: sha256.to_owned(),
        bytes,
        resume,
        replace,
    };
    let (status, said) = line.post(HELLO, None, &hello).await.map_err(unreached)?;
    match said {
        Some(said) => Ok((line, said)),
        None => Err(match status {
            507 => Problem::Room,
            409 => Problem::Busy,
            _ => Problem::Unreachable,
        }),
    }
}

/// What the person is told of the computer they chose, before the yes.
pub(super) async fn look(app: &App, peer: &Peer) -> Result<MoveTarget, anarchy_core::CoreError> {
    let bytes = app.moving.plan(&app.home).await?.bytes;
    Ok(match ask(app, peer, "", 0, false, false).await {
        Ok((_, standing)) => MoveTarget {
            empty: standing.empty,
            free: standing.free,
            bytes,
            problem: unfit(&standing, bytes),
        },
        Err(problem) => MoveTarget {
            empty: false,
            free: 0,
            bytes,
            problem: Some(problem),
        },
    })
}

/// Why the other computer cannot take what is here.
fn unfit(standing: &Standing, bytes: u64) -> Option<Problem> {
    if standing.schema < SCHEMA_VERSION {
        Some(Problem::Older)
    } else if standing.free < bytes.saturating_mul(3) {
        Some(Problem::Room)
    } else {
        None
    }
}

fn peer_of(app: &App, left: &Move) -> Peer {
    Peer {
        name: left.name.clone(),
        label: left.label.clone(),
        port: left.port,
        online: true,
        seen_at: app.anywhere.service_time(),
        program: None,
    }
}

/// Makes the file, sends it and waits for the other to answer with it in place.
async fn go(app: &Arc<App>, left: &mut Move, stop: &CancellationToken) -> Result<(), Problem> {
    let peer = peer_of(app, left);
    let path = app.data.join(ARCHIVE);
    if left.phase == Phase::Sending {
        let mut tries = Tries::default();
        let root = loop {
            match ask(app, &peer, "", 0, false, false).await {
                Ok((_, standing)) => match unfit(&standing, left.bytes) {
                    Some(problem) => return Err(problem),
                    None if !standing.empty && !left.replace => return Err(Problem::NotEmpty),
                    None => break standing.root,
                },
                Err(problem) => tries.failed(problem).await?,
            }
        };
        make(app, left, &path, root).await?;
        note(app, stop, left);
        let mut tries = Tries::default();
        loop {
            match send(app, &peer, left, stop, &path).await {
                Ok(()) => break,
                Err(problem) => tries.failed(problem).await?,
            }
        }
        left.phase = Phase::Starting;
        note(app, stop, left);
    }
    arrived(app, &peer, left).await
}

/// Writes the file of the move, unless the one of this move is there already.
async fn make(app: &App, left: &mut Move, path: &Path, root: String) -> Result<(), Problem> {
    let broke = |error: &dyn std::fmt::Display| {
        tracing::error!(%error, "could not make the file of a move");
        Problem::Broke
    };
    let (source, into, known) = (
        app.moving.source(root),
        path.to_owned(),
        left.sha256.clone(),
    );
    let made = spawn_blocking(move || {
        if !known.is_empty()
            && let Ok((sha256, bytes)) = digest(&into)
            && sha256 == known
        {
            return Ok((sha256, bytes));
        }
        match fs::remove_file(&into) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        moving::write_file(&source, &into, |_| {})?;
        Ok::<_, anarchy_store::StoreError>(digest(&into)?)
    })
    .await
    .map_err(|error| broke(&error))?
    .map_err(|error| broke(&error))?;
    (left.sha256, left.bytes) = made;
    Ok(())
}

/// Sends what the other does not have yet, and has it put the file in place.
async fn send(
    app: &App,
    peer: &Peer,
    left: &mut Move,
    stop: &CancellationToken,
    path: &Path,
) -> Result<(), Problem> {
    let broke = |error: io::Error| {
        tracing::error!(%error, "could not read the file of a move");
        Problem::Broke
    };
    let (mut line, standing) = ask(
        app,
        peer,
        &left.sha256,
        left.bytes,
        left.resume,
        left.replace,
    )
    .await?;
    // Put in place already, and only its answer was lost.
    if standing.arrived.as_deref() == Some(left.sha256.as_str()) {
        return Ok(());
    }
    let mut file = File::open(path).await.map_err(broke)?;
    left.sent = standing.have;
    while left.sent < left.bytes {
        file.seek(SeekFrom::Start(left.sent)).await.map_err(broke)?;
        let mut piece = Vec::with_capacity(PART);
        (&mut file)
            .take(PART as u64)
            .read_to_end(&mut piece)
            .await
            .map_err(broke)?;
        let at = format!("{PARTS}?at={}", left.sent);
        let (status, said) = line
            .put::<Have>(&at, &standing.session, Bytes::from(piece))
            .await
            .map_err(|_| Problem::Unreachable)?;
        let have = said.map(|said| said.have).ok_or(match status {
            507 => Problem::Room,
            _ => Problem::Unreachable,
        })?;
        // One that takes nothing more would be asked for ever.
        if have <= left.sent {
            return Err(Problem::Broke);
        }
        left.sent = have;
        note(app, stop, left);
    }
    // Nothing is read of the answer: the other is asked how it stands until it says it is there.
    let done = line
        .post::<serde_json::Value>(DONE, Some(&standing.session), &())
        .await;
    match done {
        Ok((200, _)) | Err(_) => Ok(()),
        Ok(_) => Err(Problem::Broke),
    }
}

/// Waits for the other to answer, started again, with this file in place.
async fn arrived(app: &App, peer: &Peer, left: &Move) -> Result<(), Problem> {
    let until = Instant::now() + STARTS_WITHIN;
    let sha256 = Some(left.sha256.as_str());
    while Instant::now() < until {
        if let Ok((_, standing)) = ask(app, peer, "", 0, false, false).await {
            if standing.arrived.as_deref() == sha256 {
                return Ok(());
            }
            if standing.refused.as_deref() == sha256 {
                return Err(Problem::Broke);
            }
        }
        sleep(LOOK_EVERY).await;
    }
    Err(Problem::Unreachable)
}

/// The waits between failures in a row.
struct Tries {
    failed: u32,
    wait: Duration,
}

impl Default for Tries {
    fn default() -> Self {
        Self {
            failed: 0,
            wait: FIRST_WAIT,
        }
    }
}

impl Tries {
    /// Waits before asking again, or gives the problem back when it is of no use.
    async fn failed(&mut self, problem: Problem) -> Result<(), Problem> {
        self.failed += 1;
        let worth = matches!(problem, Problem::Unreachable | Problem::Busy);
        if !worth || self.failed >= TRIES {
            return Err(problem);
        }
        sleep(self.wait).await;
        self.wait = (self.wait * 2).min(LONGEST_WAIT);
        Ok(())
    }
}
