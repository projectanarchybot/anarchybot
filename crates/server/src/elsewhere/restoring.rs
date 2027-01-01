//! Bringing to an empty server, by a button, the copy that another server of the account keeps.
//! It is asked for by name, waits for the owner of that server, and takes the place of the
//! database at the start that follows. It goes on with no window open.

use std::{
    io,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_core::{CoreError, copy_address};
use anarchy_line::Peer;
use anarchy_store::{PlaceKind, StoreError, readable};
use anarchy_tools::{Place, PlaceError};
use anyhow::{Context as _, Result};
use futures_util::future::join_all;
use serde::Serialize;
use tokio::{
    task::spawn_blocking,
    time::{Instant, sleep, timeout},
};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

use super::{
    CopyKey,
    agree::address,
    clear,
    handover::{ASK, Asking, HELD, Held, Holding, Noted, TAKE, Taken},
    pack, send,
};
use crate::{
    App,
    anywhere::{Brought, Dialled, Link},
    going_back::{self, OPENED},
    relocating::unreachable,
};

/// For each computer of the account to say what it keeps.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);
/// Between two looks for the answer of the owner.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// As long as the other keeps the asking.
const WAITS_FOR: Duration = Duration::from_secs(15 * 60);

/// What the account has to bring back.
#[derive(Debug, Serialize)]
pub(crate) struct Found {
    copies: Vec<KeptThere>,
    /// The names of the computers that did not answer.
    silent: Vec<String>,
}

#[derive(Debug, Serialize)]
struct KeptThere {
    /// The name of the computer that keeps it, in the account.
    server: String,
    /// What the person calls that computer.
    keeper: String,
    /// And the one it is a copy of.
    label: String,
    at: i64,
}

/// How bringing one back stands.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Restore {
    server: String,
    keeper: String,
    /// Where the owner of that computer says yes.
    url: String,
    /// `waits`, `bringing`, `restarting` or `failed`.
    step: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    failed: Option<&'static str>,
    done: u32,
    total: u32,
}

#[derive(Debug)]
struct Going {
    shown: Restore,
    stop: CancellationToken,
}

#[derive(Debug, Default)]
pub(crate) struct Restoring {
    /// Held while one is asked for: two clicks ask once.
    turn: tokio::sync::Mutex<()>,
    going: Mutex<Option<Going>>,
}

impl Restoring {
    fn going(&self) -> MutexGuard<'_, Option<Going>> {
        // Nothing done under this lock can panic halfway.
        self.going.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn shown(&self) -> Option<Restore> {
        self.going().as_ref().map(|going| going.shown.clone())
    }

    /// Lets go of what was asked, unless the server is already starting again with it.
    pub(crate) fn stop(&self) {
        let mut going = self.going();
        if going
            .as_ref()
            .is_some_and(|going| going.shown.step != "restarting")
            && let Some(going) = going.take()
        {
            going.stop.cancel();
        }
    }

    fn note(&self, stop: &CancellationToken, change: impl FnOnce(&mut Restore)) {
        let mut going = self.going();
        // Of one that was let go, nothing more is said.
        if let Some(going) = going.as_mut().filter(|_| !stop.is_cancelled()) {
            change(&mut going.shown);
        }
    }
}

/// Only a server with no bot takes a copy this way: nothing of anybody gives way to it.
async fn empty(app: &App) -> Result<(), CoreError> {
    match app.core.agents().await?.is_empty() {
        true => Ok(()),
        false => Err(CoreError::Invalid("this server is not empty")),
    }
}

/// A connection to `peer`, and the pass it is asked with.
async fn reach(app: &App, peer: &Peer) -> Result<(Dialled, Brought)> {
    Ok((
        app.anywhere.dial(peer).await?,
        app.anywhere.pass_to(peer).await?,
    ))
}

/// Whether who answered with `proof` is the computer the pass was made for.
fn shown_itself(app: &App, brought: &Brought, proof: &str) -> bool {
    app.anywhere.answered(&brought.pass, proof).is_some()
}

async fn keeps(app: &App, peer: &Peer) -> Result<Option<(String, i64)>> {
    let (mut line, brought) = reach(app, peer).await?;
    let holding = Holding { brought };
    let (status, held) = line.post::<Held>(HELD, None, &holding).await?;
    // One of a version from before gives nothing this way.
    if status == 404 {
        return Ok(None);
    }
    let held = held.context("it did not say what it keeps")?;
    anyhow::ensure!(
        shown_itself(app, &holding.brought, &held.proof),
        "it did not show it is that computer"
    );
    Ok(held.copy.map(|copy| (copy.label, copy.at)))
}

fn called(peer: &Peer) -> String {
    match peer.label.is_empty() {
        true => peer.name.clone(),
        false => peer.label.clone(),
    }
}

/// Asks every computer of the account what it keeps.
pub(crate) async fn look_for(app: &App) -> Result<Found, CoreError> {
    empty(app).await?;
    let peers = app.anywhere.peers().await;
    let peers = peers.map_err(|error| unreachable(&error))?;
    let (mut copies, mut silent) = (Vec::new(), Vec::new());
    // All at once: one that is off holds back nobody else's answer.
    let asked = peers
        .iter()
        .map(|peer| timeout(ANSWERS_WITHIN, keeps(app, peer)));
    for (peer, said) in peers.iter().zip(join_all(asked).await) {
        match said {
            Ok(Ok(Some((label, at)))) => copies.push(KeptThere {
                keeper: called(peer),
                server: peer.name.clone(),
                label,
                at,
            }),
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                tracing::debug!("another computer of the account: {error:#}");
                silent.push(called(peer));
            }
            Err(_) => silent.push(called(peer)),
        }
    }
    copies.sort_by_key(|copy| std::cmp::Reverse(copy.at));
    Ok(Found { copies, silent })
}

/// Asks the computer called `server` for the copy it keeps, and follows it from there on.
pub(crate) async fn start(app: &Arc<App>, server: &str) -> Result<(), CoreError> {
    let _turn = app.copies.restoring.turn.lock().await;
    empty(app).await?;
    if let Some(shown) = app.copies.restoring.shown()
        && shown.step != "failed"
    {
        return match shown.server == server {
            true => Ok(()),
            false => Err(CoreError::Busy),
        };
    }
    let peer = app.peer(server).await?;
    let (mut line, brought) = reach(app, &peer)
        .await
        .map_err(|error| unreachable(&error))?;
    let asking = Asking {
        brought,
        label: app.anywhere.greeting().map_or_else(String::new, |it| it.0),
    };
    let (status, noted) = line
        .post::<Noted>(ASK, None, &asking)
        .await
        .map_err(|error| unreachable(&error))?;
    let noted = match (status, noted) {
        (_, Some(noted)) if shown_itself(app, &asking.brought, &noted.proof) => noted,
        (404, _) => return Err(CoreError::Store(StoreError::NotFound("copy"))),
        (409, _) => return Err(CoreError::Busy),
        _ => return Err(CoreError::Offline),
    };
    let stop = app.stop.child_token();
    let shown = Restore {
        server: peer.name.clone(),
        keeper: called(&peer),
        url: address(&peer),
        step: "waits",
        failed: None,
        done: 0,
        total: 0,
    };
    *app.copies.restoring.going() = Some(Going {
        shown,
        stop: stop.clone(),
    });
    let follower = Arc::clone(app);
    app.spawn(async move {
        let followed = tokio::select! {
            () = stop.cancelled() => return,
            followed = follow(&follower, line, &peer, &noted.session, &stop) => followed,
        };
        let Err(why) = followed else {
            return;
        };
        follower.copies.restoring.note(&stop, |shown| {
            shown.step = "failed";
            shown.failed = Some(why);
        });
    });
    Ok(())
}

/// Waits for the yes, brings the copy and starts again with it. Says why when it could not.
async fn follow(
    app: &Arc<App>,
    mut line: Dialled,
    peer: &Peer,
    session: &str,
    stop: &CancellationToken,
) -> Result<(), &'static str> {
    let key = allowed(&mut line, session).await?;
    app.copies
        .restoring
        .note(stop, |shown| shown.step = "bringing");
    bring(app, line, peer, &key, stop).await.map_err(|error| {
        tracing::warn!("could not bring the copy back: {error:#}");
        why(&error)
    })?;
    // Something may have been made here while it came.
    empty(app).await.map_err(|_| "notEmpty")?;
    going_back::ask_for_opened(&app.data).map_err(|error| why(&error.into()))?;
    app.copies
        .restoring
        .note(stop, |shown| shown.step = "restarting");
    app.restart(true);
    Ok(())
}

/// What locks the copy, once the owner of the other computer says yes.
async fn allowed(line: &mut Dialled, session: &str) -> Result<Zeroizing<String>, &'static str> {
    let until = Instant::now() + WAITS_FOR;
    let mut heard = Instant::now();
    while Instant::now() < until {
        sleep(LOOK_EVERY).await;
        let said = line.post::<Taken>(TAKE, Some(session), &()).await;
        match said {
            Ok((401, _)) => return Err("expired"),
            Ok((_, Some(taken))) => match (taken.yes, taken.key) {
                (Some(true), Some(key)) => return Ok(Zeroizing::new(key)),
                (Some(false), _) => return Err("refused"),
                _ => heard = Instant::now(),
            },
            // A moment without internet is waited out.
            _ if heard.elapsed() < ANSWERS_WITHIN * 3 => {}
            _ => return Err("offline"),
        }
    }
    Err("expired")
}

/// Fetches the latest copy and opens it where the next start takes it from.
async fn bring(
    app: &App,
    line: Dialled,
    peer: &Peer,
    key: &str,
    stop: &CancellationToken,
) -> Result<()> {
    let key = CopyKey::read(key).context("the key of the copies is not one")?;
    let place = Place::server(
        Link(tokio::sync::Mutex::new(line)),
        copy_address(PlaceKind::Server, &address(peer))?,
        key.asking()?,
    );
    let _turn = app.copies.sending.lock().await;
    let folder = app.copies.folder.clone();
    clear(&folder)?;
    let locked = folder.join("incoming.sealed");
    let progress = |done, total| {
        app.copies.restoring.note(stop, |shown| {
            (shown.done, shown.total) = (done, total);
        });
    };
    send::fetch(&place, &locked, &progress).await?;
    let opened = app.data.join(OPENED);
    let database = spawn_blocking(move || -> Result<_> {
        match std::fs::remove_dir_all(&opened) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        let database = pack::unpack(&locked, &key, &opened)?;
        std::fs::remove_file(locked)?;
        Ok(database)
    })
    .await??;
    readable(&database)?;
    Ok(())
}

/// Why a copy could not be brought, in the word the screen has a sentence for.
fn why(error: &anyhow::Error) -> &'static str {
    if let Some(io) = error.downcast_ref::<io::Error>()
        && matches!(
            io.kind(),
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
        )
    {
        return "space";
    }
    if matches!(
        error.downcast_ref::<StoreError>(),
        Some(StoreError::Newer { .. })
    ) {
        return "newer";
    }
    match error.downcast_ref::<PlaceError>() {
        Some(PlaceError::Unreachable) => "offline",
        _ => "damaged",
    }
}

#[cfg(test)]
mod tests {
    use anyhow::anyhow;

    use super::*;

    /// Catches a full disk, a copy of a newer program or a lost line being told as a bad copy.
    #[test]
    fn why_a_copy_did_not_come_is_told_apart() {
        let full = io::Error::from(io::ErrorKind::StorageFull);
        assert_eq!(why(&full.into()), "space");
        let newer = StoreError::Newer { found: 9, known: 8 };
        assert_eq!(why(&newer.into()), "newer");
        assert_eq!(why(&PlaceError::Unreachable.into()), "offline");
        assert_eq!(why(&anyhow!("what came is not what was kept")), "damaged");
    }

    /// Catches a restart being let go of half way.
    #[test]
    fn one_that_is_starting_again_is_not_let_go() {
        let restoring = Restoring::default();
        let stop = CancellationToken::new();
        let shown = Restore {
            server: "a".to_owned(),
            keeper: "Casa".to_owned(),
            url: String::new(),
            step: "waits",
            failed: None,
            done: 0,
            total: 0,
        };
        *restoring.going() = Some(Going {
            shown,
            stop: stop.clone(),
        });
        restoring.note(&stop, |shown| shown.step = "restarting");
        restoring.stop();
        assert!(restoring.shown().is_some() && !stop.is_cancelled());

        restoring.note(&stop, |shown| shown.step = "failed");
        restoring.stop();
        assert!(restoring.shown().is_none() && stop.is_cancelled());
    }
}
