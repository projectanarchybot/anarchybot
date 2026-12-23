//! What the turns of a conversation changed in the files of a project kept under Git.
//!
//! A snapshot of the working folder is taken before and after each turn, with an index and an
//! object folder of our own: the repository of the person is only ever read. The one before is
//! taken while the turn already runs, so it may see the first edits. Those are found anyway: a
//! file that differs from the index of the person and was touched after the turn began counts as
//! changed, and how it was before is what their index says.
//!
//! What a file was before the conversation first changed it is kept; the changes shown are from
//! that to what is on disk now. When turns of two conversations in one folder overlap, both may
//! list what either of them changed: nothing on disk tells them apart.

mod git;
mod patch;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime},
};

use anarchy_platform::files;
use anarchy_store::{AgentId, Before, Changed, ConversationId, StartedTurn, StoreError};
use serde::Serialize;
use tokio::task::JoinHandle;

use crate::{Core, CoreError, Event, Inner};

use git::{Entry, Git, Repository};
pub use patch::{DiffLine, FileChange, LineKind};

/// Files a conversation lists at most.
const MOST_FILES: usize = 1000;
/// File times come from a coarser clock than the one the start of a turn is read from.
const CLOCK_SLACK: Duration = Duration::from_millis(20);
/// Under the folder of the changes. No conversation id has a dot.
const SCRATCH: &str = ".scratch";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    /// The last agent that changed something.
    pub agent_id: AgentId,
    pub branch: String,
    pub files: Vec<FileChange>,
}

/// What is read: every file with the lines near each change, or one file whole.
#[derive(Debug, Clone, Copy)]
enum Context<'a> {
    Near,
    Whole(&'a str),
}

#[derive(Debug)]
pub(crate) struct Tracking {
    /// Kept by their real path, as the roots of the repositories are.
    data: PathBuf,
    folder: PathBuf,
    /// The latest told of each conversation that was looked at. `None`: it changed nothing.
    latest: Mutex<HashMap<ConversationId, Option<Changes>>>,
    /// One piece of work at a time on each conversation, so that the latest is told last.
    queues: Mutex<HashMap<ConversationId, Arc<tokio::sync::Mutex<()>>>>,
}

/// A turn being watched.
pub(crate) struct Watch {
    conversation_id: ConversationId,
    agent_id: AgentId,
    started: SystemTime,
    /// Absent when the folder is not under Git, or could not be read in time.
    before: JoinHandle<Option<Option<Snapshot>>>,
}

struct Snapshot {
    git: Git,
    /// The tree of the index of the person.
    index: String,
    /// The tree of the working folder.
    tree: String,
}

impl Tracking {
    /// Blocks for a moment.
    pub(crate) fn new(data: &Path) -> io::Result<Self> {
        let data = files::canonicalize(data)?;
        let folder = data.join("changes");
        match fs::remove_dir_all(folder.join(SCRATCH)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        Ok(Self {
            data,
            folder,
            latest: Mutex::default(),
            queues: Mutex::default(),
        })
    }

    /// Drops what is kept of conversations other than these, which a crash left behind.
    pub(crate) fn sweep(&self, known: &[ConversationId]) -> io::Result<()> {
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            if !known.iter().any(|id| name == id.to_string().as_str()) {
                fs::remove_dir_all(entry.path())?;
            }
        }
        Ok(())
    }

    /// Forgets a conversation that was deleted.
    pub(crate) async fn forget(&self, conversation_id: &ConversationId) {
        // After whatever is being read about it.
        let queue = self.queue(conversation_id);
        let _one_at_a_time = queue.lock().await;
        logged(self.drop_kept(conversation_id).await);
        lock(&self.latest).remove(conversation_id);
        lock(&self.queues).remove(conversation_id);
    }

    async fn drop_kept(&self, conversation_id: &ConversationId) -> Result<(), CoreError> {
        match tokio::fs::remove_dir_all(self.kept(conversation_id)).await {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    pub(crate) fn latest(&self, conversation_id: &ConversationId) -> Option<Changes> {
        lock(&self.latest).get(conversation_id).cloned().flatten()
    }

    /// Whether reading again could tell anything. Once it is known that a conversation changed
    /// nothing, only a turn can make it change something, and the end of a turn tells.
    fn may_have_changes(&self, conversation_id: &ConversationId) -> bool {
        !matches!(lock(&self.latest).get(conversation_id), Some(None))
    }

    /// Where the blobs of how files were before are kept.
    fn kept(&self, conversation_id: &ConversationId) -> PathBuf {
        self.folder.join(conversation_id.to_string())
    }

    fn scratch(&self) -> PathBuf {
        self.folder.join(SCRATCH)
    }

    fn queue(&self, conversation_id: &ConversationId) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(
            lock(&self.queues)
                .entry(conversation_id.clone())
                .or_default(),
        )
    }
}

impl Inner {
    /// Takes the snapshot before a turn, while the turn goes on.
    pub(crate) fn watch_changes(&self, turn: &StartedTurn) -> Watch {
        let folder = PathBuf::from(&turn.folder);
        let scratch = self.changes.scratch();
        let data = self.changes.data.clone();
        Watch {
            conversation_id: turn.conversation_id.clone(),
            agent_id: turn.agent.id.clone(),
            started: SystemTime::now() - CLOCK_SLACK,
            before: self
                .tasks
                .spawn(self.stop.clone().run_until_cancelled_owned(async move {
                    let repository = Repository::find(&folder)?;
                    logged(snapshot(repository, scratch, &data).await)
                })),
        }
    }

    /// Finds, in the background, what a turn that ended changed.
    pub(crate) fn end_watch(self: &Arc<Self>, watch: Watch) {
        let inner = Arc::clone(self);
        self.spawn(async move {
            let conversation_id = watch.conversation_id.clone();
            let queue = inner.changes.queue(&conversation_id);
            let _one_at_a_time = queue.lock().await;
            // Told again even when the turn seems to have changed nothing: it may have undone
            // what an earlier one did.
            if logged(inner.note_changes(watch).await) == Some(true) {
                logged(inner.tell_changes(&conversation_id).await);
            }
        });
    }

    /// Reads the changes of a conversation again, since the files may have changed by themselves.
    pub(crate) fn refresh_changes(self: &Arc<Self>, conversation_id: ConversationId) {
        if !self.changes.may_have_changes(&conversation_id) {
            return;
        }
        let inner = Arc::clone(self);
        self.spawn(async move {
            let queue = inner.changes.queue(&conversation_id);
            let _one_at_a_time = queue.lock().await;
            logged(inner.tell_changes(&conversation_id).await);
        });
    }

    /// Returns whether the folder of the turn is under Git, and its conversation still there.
    async fn note_changes(&self, watch: Watch) -> Result<bool, CoreError> {
        let Ok(Some(Some(before))) = watch.before.await else {
            return Ok(false);
        };
        let Snapshot { git, index, tree } = before;
        let after = git.add_all().await?;
        let later = git.differences(&tree, &after).await?;
        let early = git.differences(&index, &tree).await?;
        let early = since_it_began(early, &later, |path| {
            touched_since(&git.root().join(path), watch.started)
        });
        // Of a file in both, what the index says is how it was before.
        let files: BTreeMap<String, Option<(u32, String)>> = later
            .into_iter()
            .chain(early)
            .map(|entry| (entry.path, entry.before))
            .collect();
        if files.is_empty() {
            return Ok(true);
        }
        let files: Vec<_> = files
            .into_iter()
            .take(MOST_FILES)
            .map(|(path, blob)| Before { path, blob })
            .collect();
        let blobs: Vec<_> = files
            .iter()
            .filter_map(|file| file.blob.as_ref().map(|(_, id)| id.as_str()))
            .collect();
        git.keep(&blobs, &self.changes.kept(&watch.conversation_id))
            .await?;
        let root = git.root().to_string_lossy().into_owned();
        let conversation_id = watch.conversation_id;
        let kept = self
            .store
            .add_changes(conversation_id.clone(), root, watch.agent_id, files)
            .await?;
        if !kept {
            self.changes.drop_kept(&conversation_id).await?;
        }
        Ok(kept)
    }

    /// The changes of a conversation as they stand, with how much of each file is wanted.
    async fn read_changes(
        &self,
        conversation_id: &ConversationId,
        context: Context<'_>,
    ) -> Result<Option<Changes>, CoreError> {
        let Some(Changed {
            root,
            agent_id,
            mut files,
        }) = self.store.changed(conversation_id.clone()).await?
        else {
            return Ok(None);
        };
        if let Context::Whole(path) = context {
            // With what it was called before, or a rename would look like a new file.
            let latest = self.changes.latest(conversation_id);
            let from = latest
                .into_iter()
                .flat_map(|changes| changes.files)
                .find_map(|file| file.from.filter(|_| file.path == path));
            files.retain(|file| file.path == path || Some(&file.path) == from.as_ref());
        }
        // The folder may be gone, or no longer under Git.
        let Some(repository) = Repository::find(Path::new(&root)) else {
            return Ok(None);
        };
        let git = Git::new(repository, &self.changes.scratch(), &self.changes.data)?
            .with_kept(&self.changes.kept(conversation_id));
        let before = git.tree_of(&files).await?;
        let now = git.tree_now(&files).await?;
        let patch = git.patch(&before, &now, context).await?;
        Ok(Some(Changes {
            agent_id,
            branch: git.branch(),
            files: patch::files(&patch, matches!(context, Context::Whole(_))),
        }))
    }

    async fn tell_changes(&self, conversation_id: &ConversationId) -> Result<(), CoreError> {
        let mut changes = self.read_changes(conversation_id, Context::Near).await?;
        if changes
            .as_ref()
            .is_some_and(|changes| changes.files.is_empty())
        {
            changes = None;
            // Nothing differs any more: nothing has to be remembered.
            self.store.forget_changes(conversation_id.clone()).await?;
            self.changes.drop_kept(conversation_id).await?;
        }
        let _order = self.order.lock().await;
        let before = lock(&self.changes.latest)
            .insert(conversation_id.clone(), changes.clone())
            .flatten();
        if before != changes {
            self.tell(Event::Changes {
                conversation_id: conversation_id.clone(),
                changes,
            });
        }
        Ok(())
    }
}

impl Core {
    /// A changed file, whole, with what changed marked.
    ///
    /// # Errors
    ///
    /// Fails when the conversation did not change that file, or it cannot be read.
    pub async fn whole_file(
        &self,
        conversation_id: ConversationId,
        path: &str,
    ) -> Result<Vec<DiffLine>, CoreError> {
        let changes = self
            .inner
            .read_changes(&conversation_id, Context::Whole(path))
            .await?;
        let file = changes
            .into_iter()
            .flat_map(|changes| changes.files)
            .find(|file| file.path == path);
        let file = file.ok_or(StoreError::NotFound("changed file"))?;
        Ok(file.lines)
    }
}

async fn snapshot(
    repository: Repository,
    scratch: PathBuf,
    data: &Path,
) -> Result<Snapshot, CoreError> {
    let git = Git::new(repository, &scratch, data)?;
    git.copy_index()?;
    let index = git.write_tree().await?;
    let tree = git.add_all().await?;
    Ok(Snapshot { git, index, tree })
}

/// Of what already differed in the first snapshot, what the turn did. Not every system dates a
/// change of name: a new file with what one that just went away had is that one.
fn since_it_began(
    differed: Vec<Entry>,
    later: &[Entry],
    touched: impl Fn(&str) -> bool,
) -> Vec<Entry> {
    let (mut found, rest): (Vec<_>, Vec<_>) =
        differed.into_iter().partition(|entry| touched(&entry.path));
    let gone: HashSet<String> = found
        .iter()
        .chain(later)
        .filter(|entry| entry.after.is_none())
        .filter_map(|entry| Some(entry.before.as_ref()?.1.clone()))
        .collect();
    let renamed = |entry: &Entry| {
        entry.before.is_none() && entry.after.as_ref().is_some_and(|id| gone.contains(id))
    };
    found.extend(rest.into_iter().filter(renamed));
    found
}

/// Whether a file, or its absence, is from after `since`.
fn touched_since(path: &Path, since: SystemTime) -> bool {
    let changed = |path: &Path| files::changed_at(&fs::symlink_metadata(path).ok()?);
    // A file that is gone left its mark on the closest folder still there.
    path.ancestors()
        .find_map(changed)
        .is_some_and(|at| at >= since)
}

/// Changes are extra: what goes wrong with them is logged, and there is no card.
fn logged<T>(result: Result<T, CoreError>) -> Option<T> {
    result
        .inspect_err(|error| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "could not read the changes"
            );
        })
        .ok()
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // Nothing done under these locks can panic halfway.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, before: Option<&str>, after: Option<&str>) -> Entry {
        Entry {
            path: path.to_owned(),
            before: before.map(|id| (0o100_644, id.to_owned())),
            after: after.map(str::to_owned),
        }
    }

    #[test]
    fn a_new_name_is_of_the_turn_even_when_its_time_is_old() {
        let differed = vec![
            entry("mine", None, Some("a")),
            entry("old", Some("b"), None),
            entry("renamed", None, Some("b")),
            entry("written", Some("c"), Some("d")),
            entry("seen under both names", None, Some("e")),
        ];
        let later = [entry("went after", Some("e"), None)];

        let found = since_it_began(differed, &later, |path| ["old", "written"].contains(&path));

        let paths: Vec<_> = found.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(
            paths,
            ["old", "written", "renamed", "seen under both names"]
        );
    }
}
