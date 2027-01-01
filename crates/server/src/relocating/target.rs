//! What the computer a move goes to does: says how it stands, takes the file of the move in
//! parts, and at its next start puts it in the place of what it had, of which a copy is kept.

use std::{
    collections::HashMap,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_line::ServerPass;
use anarchy_platform::{
    files::{create_private_folder, private_options},
    machine,
};
use anarchy_store::SCHEMA_VERSION;
use axum::{
    Extension, Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use tar::{Archive, EntryType};
use tokio::task::spawn_blocking;

use super::{Problem, digest};
use crate::{
    App, DATABASE, access,
    access::Door,
    anywhere::Brought,
    apps,
    going_back::{self, OPENED},
};

/// The most one part may be.
pub(crate) const PART: usize = 4 * 1024 * 1024;
/// Where what is coming waits, inside the data: only the server reads it.
const FOLDER: &str = "incoming-move";
const ARCHIVE: &str = "archive";
/// What is coming, so that a fall goes on where it was.
const EXPECTED: &str = "expected.json";
/// What the next start puts in place.
const ARRIVING: &str = "arriving.json";
/// The last one that was put in place, and the last that could not be.
const ARRIVED: &str = "arrived";
const REFUSED: &str = "refused";
/// A computer that said nothing for this long gave up its turn.
const QUIET: Duration = Duration::from_secs(2 * 60);
/// As long as a pass may live, and a little more.
const SPENT_FOR: Duration = Duration::from_secs(3 * 60);
/// What the disk keeps for this server besides what comes, which is opened beside itself.
const STAYS_FREE: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Default)]
pub(crate) struct Receiving {
    turn: Mutex<Option<Turn>>,
    spent: Mutex<HashMap<String, Instant>>,
}

#[derive(Debug)]
struct Turn {
    /// The hash of what the other computer holds of this turn.
    session: [u8; 32],
    expected: Expected,
    touched: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Expected {
    /// The key of the computer that sends it.
    from: String,
    sha256: String,
    bytes: u64,
    /// Whether the bots are to work again once it is in place.
    resume: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Hello {
    #[serde(flatten)]
    pub(super) brought: Brought,
    /// Empty while only asking how this computer stands.
    pub(super) sha256: String,
    pub(super) bytes: u64,
    pub(super) resume: bool,
    /// The person said what is there may give way.
    pub(super) replace: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Standing {
    pub(super) session: String,
    /// No bot was ever made here.
    pub(super) empty: bool,
    pub(super) free: u64,
    pub(super) schema: usize,
    /// The folder the folders of the projects go in.
    pub(super) root: String,
    /// Bytes of this file already here.
    pub(super) have: u64,
    /// The digest of the last file put in place, and of the last that could not be.
    pub(super) arrived: Option<String>,
    pub(super) refused: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Have {
    pub(super) have: u64,
}

fn told(status: StatusCode, problem: Problem) -> Response {
    (status, Json(problem)).into_response()
}

fn failed(error: &dyn std::fmt::Display) -> Response {
    tracing::warn!(%error, "could not take what another computer sends");
    told(StatusCode::INTERNAL_SERVER_ERROR, Problem::Broke)
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing done under these can panic halfway.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Receiving {
    /// Spends the pass of this id, once.
    fn spend(&self, id: &str, now: Instant) -> bool {
        let mut spent = locked(&self.spent);
        spent.retain(|_, until| now < *until);
        spent.insert(id.to_owned(), now + SPENT_FOR).is_none()
    }

    /// The digest of the file that is expected of who holds `session`.
    fn expected(&self, headers: &HeaderMap) -> Option<Expected> {
        let session = access::hash(apps::bearer(headers)?);
        let mut turn = locked(&self.turn);
        let turn = turn.as_mut().filter(|turn| turn.session == session)?;
        turn.touched = Instant::now();
        Some(turn.expected.clone())
    }
}

/// The pass of who may ask one computer of another: only by the name, with a pass of the account,
/// which is good once.
pub(crate) fn admitted(
    app: &App,
    door: Option<Extension<Door>>,
    brought: &Brought,
) -> Option<ServerPass> {
    let by_name = door.is_some_and(|Extension(door)| door == Door::Anywhere);
    let pass = by_name.then(|| app.anywhere.brought(brought))??;
    let first = app.relocating.receiving.spend(&pass.id, Instant::now());
    first.then_some(pass)
}

/// `POST /peer/hello`.
pub(crate) async fn hello(
    State(app): State<Arc<App>>,
    door: Option<Extension<Door>>,
    Json(said): Json<Hello>,
) -> Response {
    let Some(pass) = admitted(&app, door, &said.brought) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let empty = match app.core.agents().await {
        Ok(agents) => agents.is_empty(),
        Err(error) => return failed(&error),
    };
    let data = app.data.clone();
    let free = machine::free_space(&data).unwrap_or(0);
    let expected = Expected {
        from: pass.from,
        sha256: said.sha256,
        bytes: said.bytes,
        resume: said.resume,
    };
    let session = match access::random_hex::<32>() {
        Ok(session) => session,
        Err(error) => return failed(&error),
    };
    let mut have = 0;
    if !expected.sha256.is_empty() {
        if !empty && !said.replace {
            return told(StatusCode::CONFLICT, Problem::NotEmpty);
        }
        {
            let mut turn = locked(&app.relocating.receiving.turn);
            let taken = turn.as_ref().is_some_and(|turn| {
                turn.expected.from != expected.from && turn.touched.elapsed() < QUIET
            });
            if taken {
                return told(StatusCode::CONFLICT, Problem::Busy);
            }
            *turn = Some(Turn {
                session: access::hash(&session),
                expected: expected.clone(),
                touched: Instant::now(),
            });
        }
        have = match spawn_blocking({
            let data = data.clone();
            move || make_room(&data, &expected)
        })
        .await
        {
            Ok(Ok(have)) => have,
            Ok(Err(error)) if error.kind() == io::ErrorKind::StorageFull => {
                return told(StatusCode::INSUFFICIENT_STORAGE, Problem::Room);
            }
            Ok(Err(error)) => return failed(&error),
            Err(error) => return failed(&error),
        };
    }
    let mark = |name| fs::read_to_string(data.join(name)).ok();
    Json(Standing {
        session,
        empty,
        free,
        schema: SCHEMA_VERSION,
        root: app.projects.to_string_lossy().into_owned(),
        have,
        arrived: mark(ARRIVED),
        refused: mark(REFUSED),
    })
    .into_response()
}

/// Readies the folder for `expected`, keeping what of it already came, and returns how much.
fn make_room(data: &Path, expected: &Expected) -> io::Result<u64> {
    let folder = data.join(FOLDER);
    let before = fs::read(folder.join(EXPECTED)).ok();
    let before: Option<Expected> = before.and_then(|text| serde_json::from_slice(&text).ok());
    let same = before
        .is_some_and(|before| before.from == expected.from && before.sha256 == expected.sha256);
    if !same {
        match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    create_private_folder(&folder)?;
    let have = fs::metadata(folder.join(ARCHIVE)).map_or(0, |file| file.len());
    // The file, and what is in it opened beside it.
    let needed = expected
        .bytes
        .saturating_mul(3)
        .saturating_sub(have)
        .saturating_add(STAYS_FREE);
    if machine::free_space(data)? < needed {
        return Err(io::ErrorKind::StorageFull.into());
    }
    fs::write(folder.join(EXPECTED), serde_json::to_vec(expected)?)?;
    Ok(have)
}

#[derive(Debug, Deserialize)]
pub(crate) struct At {
    at: u64,
}

/// `PUT /peer/part?at=`: the next piece, where the last one ended.
pub(crate) async fn part(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(At { at }): Query<At>,
    body: Bytes,
) -> Response {
    let Some(expected) = app.relocating.receiving.expected(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let path = app.data.join(FOLDER).join(ARCHIVE);
    let written = spawn_blocking(move || append(&path, at, expected.bytes, &body)).await;
    match written {
        Ok(Ok(have)) => Json(Have { have }).into_response(),
        Ok(Err(error)) if error.kind() == io::ErrorKind::StorageFull => {
            told(StatusCode::INSUFFICIENT_STORAGE, Problem::Room)
        }
        Ok(Err(error)) => failed(&error),
        Err(error) => failed(&error),
    }
}

/// Writes `piece` at the end of the file when that is `at`, and returns how long it then is. A
/// piece that is not the next one changes nothing: the sender reads where to go on.
fn append(path: &Path, at: u64, whole: u64, piece: &[u8]) -> io::Result<u64> {
    let mut file = private_options().append(true).create(true).open(path)?;
    let have = file.metadata()?.len();
    let end = at.saturating_add(piece.len() as u64);
    if have != at || end > whole {
        return Ok(have);
    }
    file.write_all(piece)?;
    file.sync_data()?;
    Ok(end)
}

/// `POST /peer/done`: all of it is here. It is checked, opened, and put in place at the start
/// this asks for.
pub(crate) async fn done(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let Some(expected) = app.relocating.receiving.expected(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let (data, projects, runner) = (app.data.clone(), app.projects.clone(), app.runner.clone());
    let opened = spawn_blocking(move || open(&data, &projects, runner.as_deref(), &expected)).await;
    match opened {
        Ok(Ok(())) => {
            app.restart(true);
            StatusCode::OK.into_response()
        }
        Ok(Err(error)) => failed(&format!("{error:#}")),
        Err(error) => failed(&error),
    }
}

/// Opens the file of the move for the next start, and notes it.
fn open(
    data: &Path,
    projects: &Path,
    runner: Option<&Path>,
    expected: &Expected,
) -> anyhow::Result<()> {
    let folder = data.join(FOLDER);
    let archive = folder.join(ARCHIVE);
    anyhow::ensure!(
        digest(&archive)? == (expected.sha256.clone(), expected.bytes),
        "what came is not what was sent"
    );
    let opened = data.join(OPENED);
    match fs::remove_dir_all(&opened) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    unpack(&archive, &opened)?;
    take_projects(&archive, projects, runner)?;
    going_back::ask_for_opened(data)?;
    fs::write(data.join(ARRIVING), serde_json::to_vec(expected)?)?;
    fs::remove_dir_all(folder)?;
    Ok(())
}

/// Puts the database and the attached files of the archive in `folder`, shaped as a backup.
fn unpack(archive: &Path, folder: &Path) -> io::Result<()> {
    create_private_folder(folder)?;
    let database = folder.join(DATABASE);
    let attached = database.with_extension("files");
    let mut tar = Archive::new(GzDecoder::new(fs::File::open(archive)?));
    let mut found = false;
    for entry in tar.entries()? {
        let mut entry = entry?;
        if entry.header().entry_type() != EntryType::Regular {
            continue;
        }
        let path = entry.path()?.into_owned();
        let Some(target) = placed(&path, &database, &attached) else {
            continue;
        };
        found |= target == database;
        if let Some(parent) = target.parent() {
            create_private_folder(parent)?;
        }
        io::copy(
            &mut entry,
            &mut private_options()
                .write(true)
                .create_new(true)
                .open(target)?,
        )?;
    }
    match found {
        true => Ok(()),
        false => Err(io::ErrorKind::InvalidData.into()),
    }
}

/// Where an entry of the archive of a move goes: `anarchy-<time>.db` is the database, what is
/// under `anarchy-<time>.files` are its attached files, and nothing leads out of the folder.
fn placed(path: &Path, database: &Path, attached: &Path) -> Option<PathBuf> {
    use std::path::Component;

    let plain = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let mut parts = path.components();
    let first = parts.next()?.as_os_str().to_str()?;
    if !plain || !first.starts_with("anarchy-") {
        return None;
    }
    let below = parts.as_path();
    match Path::new(first).extension()?.to_str()? {
        "db" if below.as_os_str().is_empty() => Some(database.to_owned()),
        "files" if !below.as_os_str().is_empty() => Some(attached.join(below)),
        _ => None,
    }
}

/// Puts the folders of the projects of the archive under `projects`, as who the bots work as,
/// which alone may write there on a server. `tar` refuses what would lead outside.
fn take_projects(archive: &Path, projects: &Path, runner: Option<&Path>) -> anyhow::Result<()> {
    let mut command = match runner {
        Some(runner) => {
            let mut command = Command::new(runner);
            command.arg("tar");
            command
        }
        None => Command::new("tar"),
    };
    let status = command
        .args(["-xzf", "-", "--strip-components=1", "-C"])
        .arg(projects)
        .arg("projects")
        .stdin(Stdio::from(fs::File::open(archive)?))
        .status()?;
    anyhow::ensure!(status.success(), "the folders of the projects did not open");
    Ok(())
}

/// After what was asked of the start was done, notes how the move that came went. Whether the
/// bots are to work again.
pub(crate) fn at_start(data: &Path, went: Option<going_back::Went>) -> bool {
    let arriving = data.join(ARRIVING);
    let Ok(written) = fs::read(&arriving) else {
        return false;
    };
    let Ok(expected) = serde_json::from_slice::<Expected>(&written) else {
        return false;
    };
    let failed = went.is_none_or(going_back::Went::failed);
    let name = if failed { REFUSED } else { ARRIVED };
    if let Err(error) =
        fs::write(data.join(name), &expected.sha256).and_then(|()| fs::remove_file(arriving))
    {
        tracing::error!(%error, "could not note how the move went");
    }
    !failed && expected.resume
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_database_and_its_files_are_placed_and_nothing_outside() {
        let (database, attached) = (Path::new("/o/anarchy.db"), Path::new("/o/anarchy.files"));
        let at = |path: &str| placed(Path::new(path), database, attached);

        assert_eq!(at("anarchy-7.db"), Some(database.to_owned()));
        assert_eq!(
            at("anarchy-7.files/c/a.txt"),
            Some(attached.join("c/a.txt"))
        );
        for refused in [
            "projects/site/a",
            "anarchy-7.files",
            "anarchy-7.db/x",
            "anarchy-7.files/../../x",
            "/etc/passwd",
            "../anarchy-7.db",
        ] {
            assert_eq!(at(refused), None, "{refused}");
        }
    }

    #[test]
    fn a_part_is_taken_only_where_the_last_one_ended() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join(ARCHIVE);

        assert_eq!(append(&path, 0, 8, b"abcd")?, 4);
        // Said again after its answer was lost: nothing doubles.
        assert_eq!(append(&path, 0, 8, b"abcd")?, 4);
        assert_eq!(append(&path, 6, 8, b"gh")?, 4);
        // Nor does more come than was said.
        assert_eq!(append(&path, 4, 8, b"efghi")?, 4);
        assert_eq!(append(&path, 4, 8, b"efgh")?, 8);
        assert_eq!(fs::read(path)?, b"abcdefgh");
        Ok(())
    }
}
