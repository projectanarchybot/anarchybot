//! Moving everything to another computer of the account, chosen by its name. The bots stop, the
//! file of the move is made and sent in parts through the bridge, closed to it, the other puts it
//! in place and answers, and only then is this one left as moved. Nothing here is removed: going
//! back is to work here again.

mod source;
mod target;

use std::{
    fs::{self, File},
    io::{self, Read as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use anarchy_core::{CoreError, now};
use anarchy_line::Peer;
use anarchy_store::StoreError;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio_util::sync::CancellationToken;

use crate::{App, access, https, session::Session, wire::Payload};

pub(crate) use target::{PART, Receiving, admitted, at_start, done, hello, part};

pub(crate) const HELLO: &str = "/peer/hello";
pub(crate) const PARTS: &str = "/peer/part";
pub(crate) const DONE: &str = "/peer/done";
/// How the move of this computer stands, kept across starts, inside the data.
/// Not a name that starts as the copies a move makes, which every start removes.
const STATE: &str = "move.json";

/// Why a move stopped, which the screen has words for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Problem {
    Unreachable,
    Older,
    Room,
    Busy,
    NotEmpty,
    Broke,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Phase {
    Sending,
    /// All of it is there, and the other is putting it in place.
    Starting,
    Moved,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Move {
    /// The name the other computer has in the account.
    pub(super) name: String,
    pub(super) label: String,
    pub(super) port: u16,
    pub(super) phase: Phase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) problem: Option<Problem>,
    pub(super) bytes: u64,
    pub(super) sent: u64,
    pub(super) at: i64,
    /// The bots were working, and are to work again.
    pub(super) resume: bool,
    pub(super) replace: bool,
    /// The digest of the file being sent.
    pub(super) sha256: String,
}

#[derive(Debug)]
pub(crate) struct Relocating {
    data: PathBuf,
    now: Mutex<Option<Move>>,
    /// Ends the sending under way.
    stop: Mutex<CancellationToken>,
    pub(super) receiving: Receiving,
}

impl Relocating {
    pub(crate) fn new(data: &Path) -> Self {
        let now = fs::read(data.join(STATE)).ok();
        let now = now.and_then(|text| serde_json::from_slice(&text).ok());
        Self {
            data: data.to_owned(),
            now: Mutex::new(now),
            stop: Mutex::default(),
            receiving: Receiving::default(),
        }
    }

    pub(super) fn current(&self) -> Option<Move> {
        self.state().clone()
    }

    fn state(&self) -> MutexGuard<'_, Option<Move>> {
        // Nothing done under this lock can panic halfway.
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps how the move stands, unless it was given up meanwhile.
    pub(super) fn keep(&self, stop: &CancellationToken, next: &Move) -> anyhow::Result<()> {
        let mut state = self.state();
        if stop.is_cancelled() {
            return Ok(());
        }
        let text = serde_json::to_vec(next)?;
        https::keep(&self.data, STATE, &text)?;
        *state = Some(next.clone());
        Ok(())
    }

    /// A new sending, which ends the one before.
    fn begin(&self) -> CancellationToken {
        let mut stop = self.stop.lock().unwrap_or_else(PoisonError::into_inner);
        stop.cancel();
        *stop = CancellationToken::new();
        stop.clone()
    }

    /// Forgets the move, and returns what it was.
    fn forget(&self) -> io::Result<Option<Move>> {
        self.begin();
        let mut state = self.state();
        match fs::remove_file(self.data.join(STATE)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        Ok(state.take())
    }
}

/// The digest of a file and its size.
pub(super) fn digest(path: &Path) -> io::Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut piece = vec![0; 64 * 1024];
    let mut bytes = 0;
    loop {
        let read = file.read(&mut piece)?;
        if read == 0 {
            return Ok((access::hex(&hash.finalize()), bytes));
        }
        hash.update(&piece[..read]);
        bytes += read as u64;
    }
}

/// Goes on with what a fall cut.
pub(crate) fn resume(app: &Arc<App>) {
    let Some(left) = app.relocating.current() else {
        return;
    };
    if matches!(left.phase, Phase::Sending | Phase::Starting) {
        source::start(app, left, app.relocating.begin());
    }
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum MachinesCommand {
    /// The other computers of the account, and how the move of this one stands.
    AccountServers,
    /// How the computer of this name stands, before moving to it.
    MoveTarget {
        server: String,
    },
    MoveTo {
        server: String,
        replace: bool,
    },
    /// Gives up a move, or goes back from one: this computer works again.
    MoveBack,
    /// The line that installs the program on a new server, already of this account.
    ServerInvite,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountServer {
    name: String,
    label: String,
    address: String,
    online: bool,
    /// When it was last heard of, in milliseconds since 1970.
    seen_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountServers {
    /// The service says which computers are of the account.
    listed: bool,
    servers: Vec<AccountServer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    moving: Option<Move>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoveTarget {
    empty: bool,
    free: u64,
    /// What would go, before it is compressed.
    bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<Problem>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Invite {
    line: String,
    minutes: u32,
}

/// What this answers with.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Machines {
    Servers(AccountServers),
    Target(MoveTarget),
    Invite(Invite),
}

const RELEASES: &str = "https://github.com/projectanarchybot/anarchybot/releases";

/// The one line that puts the program on a server and that server in the account.
fn install_line(word: &str) -> Option<String> {
    let plain = !word.is_empty()
        && word.len() <= 64
        && word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    plain.then(|| {
        format!(
            "curl -fsSL {RELEASES}/latest/download/install-server.sh \
             | sudo sh -s -- --server --join {word} --yes"
        )
    })
}

pub(crate) fn unreachable(error: &anyhow::Error) -> CoreError {
    tracing::warn!(error = %format!("{error:#}"), "another computer of the account");
    CoreError::Offline
}

impl App {
    pub(crate) async fn peer(&self, name: &str) -> Result<Peer, CoreError> {
        let peers = self
            .anywhere
            .peers()
            .await
            .map_err(|error| unreachable(&error))?;
        let peer = peers.into_iter().find(|peer| peer.name == name);
        peer.ok_or(CoreError::Store(StoreError::NotFound("server")))
    }

    async fn account_servers(&self) -> Result<AccountServers, CoreError> {
        let listed = self.anywhere.lists_peers();
        let peers = match listed {
            true => self
                .anywhere
                .peers()
                .await
                .map_err(|error| unreachable(&error))?,
            false => Vec::new(),
        };
        let servers = peers
            .into_iter()
            .map(|peer| AccountServer {
                address: format!("https://{}", https::authority(&peer.name, peer.port)),
                seen_at: peer.seen_at.saturating_mul(1000),
                name: peer.name,
                label: peer.label,
                online: peer.online,
                version: peer.program,
            })
            .collect();
        Ok(AccountServers {
            listed,
            servers,
            moving: self.relocating.current(),
        })
    }

    async fn move_to(self: &Arc<Self>, server: &str, replace: bool) -> Result<(), CoreError> {
        let under_way = self.relocating.current().is_some_and(|left| {
            matches!(left.phase, Phase::Sending | Phase::Starting | Phase::Moved)
        });
        if under_way {
            return Err(CoreError::Busy);
        }
        let peer = self.peer(server).await?;
        let stop = self.relocating.begin();
        // A move that failed left the bots as they were.
        let resume = !self.core.bots_paused();
        let next = Move {
            name: peer.name,
            label: peer.label,
            port: peer.port,
            phase: Phase::Sending,
            problem: None,
            bytes: 0,
            sent: 0,
            at: now(),
            resume,
            replace,
            sha256: String::new(),
        };
        self.relocating
            .keep(&stop, &next)
            .map_err(|error| io::Error::other(error.to_string()))?;
        if resume {
            self.core.pause_all().await?;
        }
        source::start(self, next, stop);
        Ok(())
    }

    async fn move_back(&self) -> Result<(), CoreError> {
        let left = self.relocating.forget().map_err(StoreError::from)?;
        if left.is_some_and(|left| left.resume && left.phase != Phase::Failed) {
            self.core.resume_all().await?;
        }
        source::clear(&self.data);
        Ok(())
    }
}

impl Session {
    pub(crate) async fn machines(
        &self,
        command: MachinesCommand,
    ) -> Result<Option<Payload>, CoreError> {
        let app = &self.app;
        let done = match command {
            MachinesCommand::AccountServers => Machines::Servers(app.account_servers().await?),
            MachinesCommand::MoveTarget { server } => {
                let peer = app.peer(&server).await?;
                Machines::Target(source::look(app, &peer).await?)
            }
            MachinesCommand::MoveTo { server, replace } => {
                app.move_to(&server, replace).await?;
                Machines::Servers(app.account_servers().await?)
            }
            MachinesCommand::MoveBack => {
                app.move_back().await?;
                Machines::Servers(app.account_servers().await?)
            }
            MachinesCommand::ServerInvite => {
                let (word, seconds) = app
                    .anywhere
                    .invite()
                    .await
                    .map_err(|error| unreachable(&error))?;
                let line = install_line(&word)
                    .ok_or_else(|| unreachable(&anyhow::anyhow!("a word that cannot be used")))?;
                Machines::Invite(Invite {
                    line,
                    minutes: seconds / 60,
                })
            }
        };
        Ok(Some(Payload::Machines(done)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_takes_only_a_plain_word() {
        let line = install_line("AB12-cd34");

        assert!(line.is_some_and(|line| line.ends_with("--join AB12-cd34 --yes")));
        for bad in ["", "a b", "a;rm", "$(x)", "a\nb"] {
            assert_eq!(install_line(bad), None, "{bad:?}");
        }
    }
}
