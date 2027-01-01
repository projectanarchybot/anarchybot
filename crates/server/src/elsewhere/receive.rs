//! Keeping the copies of another server of the person: what that one writes, reads, lists and
//! takes away, with a key this one gave. They come locked and are never opened here.

use std::{
    fs, io,
    path::{Path as FilePath, PathBuf},
    sync::Arc,
};

use anarchy_platform::{files::create_private_folder, machine};
use axum::{
    body::{Body, to_bytes},
    extract::{FromRequestParts, Path, State},
    http::{HeaderMap, StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use tokio::task::spawn_blocking;

use super::{
    pack::inside,
    send::{DONE, PART},
};
use crate::{App, access, apps, going_back::made_at};

/// The most one object may be.
pub(crate) const LARGEST_PART: usize = PART + 1024;
/// The copies the other keeps, the one it is sending and one it left.
const MOST_COPIES: usize = 10;
const LONGEST_STAMP: usize = 40;
/// What the disk keeps for this server: a share of it would turn a big one, mostly free, away.
const STAYS_FREE: u64 = 1024 * 1024 * 1024;

/// Whether the one who asks has the key.
async fn admitted(app: &App, headers: &HeaderMap) -> Result<(), Response> {
    let refused = || StatusCode::UNAUTHORIZED.into_response();
    let key = apps::bearer(headers).ok_or_else(refused)?;
    match app.core.takes_copies_with(access::hash(key).to_vec()).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(refused()),
        Err(error) => Err(apps::failed(&error)),
    }
}

/// Where the object of the address is, for who has the key and names one a copy has.
pub(crate) struct Object(PathBuf);

impl FromRequestParts<Arc<App>> for Object {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> Result<Self, Response> {
        admitted(app, &parts.headers).await?;
        let named = Path::<(String, String)>::from_request_parts(parts, app).await;
        let Path((stamp, object)) = named.map_err(IntoResponse::into_response)?;
        if is_stamp(&stamp) && is_object(&object) {
            Ok(Self(app.copies.received.join(stamp).join(object)))
        } else {
            Err(StatusCode::NOT_FOUND.into_response())
        }
    }
}

fn is_stamp(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_STAMP
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_digit() || b"TZ.".contains(&byte))
}

fn is_object(name: &str) -> bool {
    name == DONE || name.len() == 5 && name.bytes().all(|byte| byte.is_ascii_digit())
}

fn told(error: &io::Error) -> Response {
    let status = match error.kind() {
        io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
            StatusCode::INSUFFICIENT_STORAGE
        }
        _ => {
            tracing::warn!(%error, "could not keep the copy of another server");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    };
    status.into_response()
}

async fn on_disk<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, Response> {
    match spawn_blocking(work).await {
        Ok(done) => done.map_err(|error| told(&error)),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
    }
}

/// `GET /copies`: one line for each object, its bytes and its name.
pub(crate) async fn list(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    if let Err(refusal) = admitted(&app, &headers).await {
        return refusal;
    }
    let folder = app.copies.received.clone();
    on_disk(move || listed(&folder)).await.into_response()
}

fn listed(folder: &FilePath) -> io::Result<String> {
    let mut lines = String::new();
    for stamp in names(folder)?.into_iter().filter(|name| is_stamp(name)) {
        for object in names(&folder.join(&stamp))? {
            if is_object(&object) {
                let bytes = fs::metadata(folder.join(&stamp).join(&object))?.len();
                lines.push_str(&format!("{bytes} {stamp}/{object}\n"));
            }
        }
    }
    Ok(lines)
}

fn names(folder: &FilePath) -> io::Result<Vec<String>> {
    let held = inside(folder)?;
    let names = held.iter().filter_map(|one| one.file_name()?.to_str());
    Ok(names.map(str::to_owned).collect())
}

/// When the latest whole copy kept here came.
pub(super) fn latest(folder: &FilePath) -> io::Result<Option<i64>> {
    let stamps = names(folder)?.into_iter().filter(|name| is_stamp(name));
    let done = stamps.map(|stamp| folder.join(stamp).join(DONE));
    Ok(done.filter_map(|done| made_at(&done)).max())
}

/// `GET /copies/{stamp}/{object}`.
pub(crate) async fn read(Object(at): Object) -> Response {
    on_disk(move || fs::read(at)).await.into_response()
}

/// `PUT /copies/{stamp}/{object}`. The key is seen before a byte of the body is read.
pub(crate) async fn write(State(app): State<Arc<App>>, Object(at): Object, body: Body) -> Response {
    let Ok(bytes) = to_bytes(body, LARGEST_PART).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let (folder, data) = (app.copies.received.clone(), app.folders.data.clone());
    let kept = on_disk(move || {
        let copy = at.parent().ok_or(io::ErrorKind::NotFound)?;
        create_private_folder(&folder)?;
        let too_many = !copy.is_dir() && names(&folder)?.len() >= MOST_COPIES;
        let full = machine::free_space(&data)
            .is_ok_and(|free| free < STAYS_FREE.saturating_add(bytes.len() as u64));
        if too_many || full {
            return Err(io::ErrorKind::StorageFull.into());
        }
        create_private_folder(copy)?;
        let unfinished = at.with_extension("part");
        fs::write(&unfinished, &bytes)?;
        fs::rename(unfinished, &at)
    });
    kept.await.into_response()
}

/// `DELETE /copies/{stamp}/{object}`.
pub(crate) async fn remove(Object(at): Object) -> Response {
    let gone = on_disk(move || {
        fs::remove_file(&at)?;
        // The folder of a copy goes with its last object.
        if let Some(folder) = at.parent() {
            let _ = fs::remove_dir(folder);
        }
        Ok(())
    });
    gone.await.into_response()
}
