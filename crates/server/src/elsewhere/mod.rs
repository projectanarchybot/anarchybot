//! The copy of the backup kept somewhere else too: sent after it is made, taken from another
//! server of the person, and brought back to an empty one.

mod agree;
pub(crate) mod carried;
mod handover;
mod pack;
mod receive;
mod restoring;
mod seal;
mod send;

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anarchy_core::{CopyPlace, copy_address};
use anarchy_platform::files::create_private_folder;
use anarchy_store::{Backup, PlaceKind};
use anarchy_tools::{Http, Place};
use anyhow::{Context as _, Result};
use tokio::{
    sync::{Mutex, Notify},
    task::spawn_blocking,
    time::sleep,
};
use zeroize::Zeroizing;

pub(crate) use agree::{AGREE, GREET, agree, choose, greet};
pub(crate) use handover::{ASK, CopyAsked, HELD, TAKE, TAKEN, answer, ask, holds, take, taken};
pub(crate) use receive::{LARGEST_PART, list, read, remove, write};
pub(crate) use restoring::{Found, Restore, look_for, start};
pub(crate) use seal::CopyKey;

use crate::{App, access, backups};

/// Where a locked copy waits while it is sent or fetched, inside the data.
const FOLDER: &str = "elsewhere";
/// Where the copies of another server are kept, inside the data.
const RECEIVED: &str = "received";
/// How often it is looked again: a copy that could not be sent is tried once more.
const LOOK_EVERY: Duration = Duration::from_secs(60 * 60);

#[derive(Debug)]
pub(crate) struct Copies {
    folder: PathBuf,
    received: PathBuf,
    /// Told when the place changes.
    woken: Notify,
    /// Held while one is sent or brought back.
    sending: Mutex<()>,
    /// Who asks for the copy kept here.
    pub(crate) asks: handover::Asks,
    /// What is being brought here from another server of the account.
    pub(crate) restoring: restoring::Restoring,
}

impl Copies {
    pub(crate) fn new(data: &Path) -> Self {
        Self {
            folder: data.join(FOLDER),
            received: data.join(RECEIVED),
            woken: Notify::new(),
            sending: Mutex::default(),
            asks: handover::Asks::default(),
            restoring: restoring::Restoring::default(),
        }
    }

    /// Looks again at once, leaving what was being sent to the place before.
    pub(crate) fn wake(&self) {
        self.woken.notify_one();
    }
}

/// Sends the latest backup whenever there is one the place does not have. What a stop cuts is
/// gone on with at the next start.
pub(crate) async fn follow(app: Arc<App>) {
    loop {
        tokio::select! {
            () = app.copies.woken.notified() => continue,
            () = look(&app) => {}
        }
        tokio::select! {
            () = app.copies.woken.notified() => {}
            () = app.backups.made.notified() => {}
            () = sleep(LOOK_EVERY) => {}
        }
    }
}

async fn look(app: &App) {
    let Err(error) = send_now(app).await else {
        return;
    };
    tracing::warn!("could not keep a copy elsewhere: {error:#}");
    if let Err(error) = app.core.copies_sent(None).await {
        tracing::error!(
            error = &error as &dyn std::error::Error,
            "could not note that the copy failed"
        );
    }
}

/// Sends the latest copy where copies go, when it is not there yet.
pub(crate) async fn send_now(app: &App) -> Result<()> {
    // One at a time: sending clears the folder the locked copy waits in.
    let _turn = app.copies.sending.lock().await;
    let Some(to) = app.core.copy_place().await? else {
        return Ok(());
    };
    let state = app.core.copies_state().await?;
    let mut latest = newest(app).await?;
    // One of before going back to something is of what is no longer here.
    let before_going_back = |one: &Backup| {
        app.went
            .is_some_and(|went| !went.failed() && one.at < app.pulse.started)
    };
    if latest
        .as_ref()
        .is_none_or(|one| backups::is_a_day_old(one) || before_going_back(one))
    {
        app.backups.make(&app.core, &app.history).await;
        latest = newest(app).await?;
    }
    let latest = latest.context("there is no backup to send")?;
    if !state.failed && state.sent_at.is_some_and(|at| at >= latest.at) {
        return Ok(());
    }
    let bytes = send_one(app, &to, &latest).await?;
    app.core.copies_sent(Some((latest.at, bytes))).await?;
    Ok(())
}

/// The latest backup of what is here: not the one kept of what was there before going back.
async fn newest(app: &App) -> Result<Option<Backup>> {
    let kept = app.backups.kept().await?;
    Ok(kept.into_iter().rev().find(|backup| !backup.before))
}

/// Locks one backup, unless it is locked already, and sends it.
async fn send_one(app: &App, to: &CopyPlace, backup: &Backup) -> Result<u64> {
    let folder = &app.copies.folder;
    let stamp = stamp(&backup.path).context("the backup has another name")?;
    let text = to.locked_with.expose().to_owned();
    let mark = access::hex(&access::hash(&text)[..4]);
    let key = CopyKey::read(&text).context("the key of the copies is not one")?;
    let locked = folder.join(format!("outgoing-{stamp}-{mark}.sealed"));
    let fresh = !locked.is_file();
    if fresh {
        let (folder, database, into) = (folder.clone(), backup.path.clone(), locked.clone());
        spawn_blocking(move || {
            // Of an older copy, or of another key.
            clear(&folder)?;
            pack::pack(&database, &key, &into)
        })
        .await??;
    }
    let place = match &to.peer {
        Some(server) => agree::reach(app, server, to.secret.expose()).await?,
        None => place(
            to.kind,
            &to.address,
            &to.region,
            &to.access_key,
            to.secret.expose(),
        )?,
    };
    let bytes = send::send(&place, &locked, &stamp, fresh).await?;
    fs::remove_file(locked)?;
    Ok(bytes)
}

/// The time in the name of a backup.
fn stamp(database: &Path) -> Option<String> {
    let name = database.file_stem()?.to_str()?;
    name.strip_prefix("anarchy-").map(str::to_owned)
}

/// The folder, empty.
fn clear(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    create_private_folder(folder)
}

fn place(
    kind: PlaceKind,
    address: &str,
    region: &str,
    access_key: &str,
    secret: &str,
) -> Result<Place> {
    let http = Http::new()?;
    let address = copy_address(kind, address)?;
    let secret = Zeroizing::new(secret.to_owned());
    Ok(match kind {
        PlaceKind::Server => Place::server(http, address, secret),
        PlaceKind::Bucket => Place::bucket(
            http,
            address,
            region.to_owned(),
            access_key.to_owned(),
            secret,
        ),
    })
}

/// Where a copy is brought back from, as typed on the machine that takes it.
pub struct CopyFrom {
    /// Another server, or the address of a bucket with the bucket after it.
    pub address: String,
    pub region: String,
    pub access_key: String,
    /// The key of the server, or the secret key of the bucket. Empty for a server of the account,
    /// which the key of the copies is enough for.
    pub secret: Zeroizing<String>,
    /// The key the copies are locked with.
    pub key: Zeroizing<String>,
}

/// Fetches the latest copy of a place and opens it as a backup, in a folder of `data` the caller
/// removes. Returns its database.
pub(crate) async fn bring(data: &Path, from: &CopyFrom) -> Result<(PathBuf, PathBuf)> {
    let key = CopyKey::read(&from.key).context("the key of the copies has 64 letters")?;
    let kind = match copy_address(PlaceKind::Server, &from.address) {
        Ok(_) => PlaceKind::Server,
        Err(_) => PlaceKind::Bucket,
    };
    let secret = match kind {
        PlaceKind::Server if from.secret.is_empty() => key.asking()?,
        _ => from.secret.clone(),
    };
    let place = place(kind, &from.address, &from.region, &from.access_key, &secret)?;
    let folder = data.join(FOLDER);
    clear(&folder)?;
    let locked = folder.join("incoming.sealed");
    send::fetch(&place, &locked, &|_, _| {}).await?;
    let into = folder.join("incoming");
    let database = spawn_blocking(move || pack::unpack(&locked, &key, &into)).await??;
    Ok((database, folder))
}
