use std::{
    fs::File,
    path::PathBuf,
    sync::{Arc, mpsc, mpsc::RecvTimeoutError},
    thread::{self, JoinHandle},
};

use rusqlite::{Connection, Transaction};
use tokio::sync::oneshot;

use crate::{
    StoreError, asked,
    moments::{self, Keeping},
};

/// Changes saved together at most, so that the first one never waits long for the last.
const BATCH: usize = 256;

/// Runs inside the transaction, and leaves behind what to do once it is saved.
type Job = Box<dyn FnOnce(&mut Transaction<'_>) -> Reply + Send>;
type Reply = Box<dyn FnOnce(Result<(), Arc<rusqlite::Error>>)>;
/// Runs with no transaction around it, with what is kept of the moments.
type Lone = Box<dyn FnOnce(&mut Connection, &mut Option<Keeping>) + Send>;

enum Work {
    Change(Job),
    /// What cannot be done inside a transaction. The changes asked meanwhile wait their turn.
    Alone(Lone),
}

/// The only one that changes the database: a thread that owns the connection.
///
/// Whatever arrives while it is saving goes together in the next transaction. Alone, a change
/// is saved at once.
#[derive(Debug)]
pub(crate) struct Writer {
    jobs: mpsc::Sender<Work>,
    thread: JoinHandle<()>,
}

impl Writer {
    /// `guard` is held until the connection is closed.
    pub(crate) fn start(connection: Connection, guard: File) -> Result<Self, StoreError> {
        let (jobs, waiting) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("store-writer".to_owned())
            .spawn(move || {
                write_all(connection, &waiting);
                // Said out loud: a program being started holds a copy of the file for an instant,
                // and closing ours alone would leave the database taken until it is gone.
                if let Err(error) = guard.unlock() {
                    tracing::warn!(%error, "could not let go of the database");
                }
            })?;
        Ok(Self { jobs, thread })
    }

    /// Makes a change and waits until it is saved. A change that fails leaves nothing behind.
    pub(crate) async fn write<T: Send + 'static>(
        &self,
        change: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        let (sender, answer) = oneshot::channel();
        asked::note();
        // Whoever asked may have given up waiting.
        self.queue(change, move |result| drop(sender.send(result)))?;
        answer.await.map_err(|_| StoreError::Stopped)?
    }

    /// Makes a change without waiting, after everything asked for before it.
    pub(crate) fn write_later(
        &self,
        change: impl FnOnce(&Connection) -> Result<(), StoreError> + Send + 'static,
    ) {
        let log = |result| {
            if let Err(error) = result {
                let error: &dyn std::error::Error = &error;
                tracing::error!(error, "lost a change made in the background");
            }
        };
        log(self.queue(change, log));
    }

    fn queue<T: Send + 'static>(
        &self,
        change: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
        answer: impl FnOnce(Result<T, StoreError>) + Send + 'static,
    ) -> Result<(), StoreError> {
        let job: Job = Box::new(move |transaction| {
            let result = apply(transaction, change);
            Box::new(move |saved| answer(saved.map_err(StoreError::NotSaved).and(result)))
        });
        self.jobs
            .send(Work::Change(job))
            .map_err(|_| StoreError::Stopped)
    }

    /// Begins a moment in this folder, from which the database can be put back.
    pub(crate) async fn keep(&self, folder: PathBuf) -> Result<(), StoreError> {
        self.alone(|connection, keeping| keep(connection, keeping, folder))
            .await
    }

    /// Gives back to the system the room that removed rows left in the file.
    pub(crate) async fn compact(&self) -> Result<(), StoreError> {
        self.alone(|connection, keeping| {
            connection.execute_batch("VACUUM")?;
            // Every page moved: the moment kept until now is of another file.
            keeping
                .as_mut()
                .map_or(Ok(()), |keeping| keeping.begin(connection))
        })
        .await
    }

    async fn alone(
        &self,
        work: impl FnOnce(&mut Connection, &mut Option<Keeping>) -> Result<(), StoreError>
        + Send
        + 'static,
    ) -> Result<(), StoreError> {
        let (sender, answer) = oneshot::channel();
        // Whoever asked may have given up waiting.
        let work: Lone = Box::new(move |connection, keeping| {
            drop(sender.send(work(connection, keeping)));
        });
        self.jobs
            .send(Work::Alone(work))
            .map_err(|_| StoreError::Stopped)?;
        answer.await.map_err(|_| StoreError::Stopped)?
    }

    /// Waits for everything already asked for, and closes the database.
    pub(crate) fn close(self) {
        drop(self.jobs);
        if self.thread.join().is_err() {
            tracing::error!("the database thread had panicked");
        }
    }
}

fn apply<T>(
    transaction: &mut Transaction<'_>,
    change: impl FnOnce(&Connection) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    // Undone by itself when the change fails, without touching the others in the transaction.
    let point = transaction.savepoint()?;
    let value = change(&point)?;
    point.commit()?;
    Ok(value)
}

fn write_all(mut connection: Connection, waiting: &mpsc::Receiver<Work>) {
    let mut keeping = None;
    let mut next = None;
    while let Some(work) = next.take().or_else(|| next_work(waiting, &mut keeping)) {
        match work {
            Work::Alone(work) => work(&mut connection, &mut keeping),
            Work::Change(first) => {
                let at = moments::now();
                // Dropping the jobs tells whoever waits that they were not done.
                match write_batch(&mut connection, first, waiting) {
                    Ok(left) => next = left,
                    Err(error) => tracing::error!(%error, "could not begin to save"),
                }
                // After whoever waited was answered.
                if let Some(keeping) = &mut keeping {
                    keeping.follow(&connection, at);
                }
            }
        }
    }
}

/// Waits for the next thing to do, and syncs what was saved once it waited long enough.
fn next_work(waiting: &mpsc::Receiver<Work>, keeping: &mut Option<Keeping>) -> Option<Work> {
    loop {
        let due = keeping
            .as_mut()
            .and_then(|keeping| Some((keeping.sync_due_in()?, keeping)));
        let Some((left, keeping)) = due else {
            return waiting.recv().ok();
        };
        if left.is_zero() {
            keeping.sync();
            continue;
        }
        match waiting.recv_timeout(left) {
            Err(RecvTimeoutError::Timeout) => {}
            other => return other.ok(),
        }
    }
}

fn keep(
    connection: &mut Connection,
    keeping: &mut Option<Keeping>,
    folder: PathBuf,
) -> Result<(), StoreError> {
    let keeping = match keeping {
        Some(keeping) => keeping,
        None => keeping.insert(Keeping::start(connection, folder)?),
    };
    keeping.begin(connection)
}

/// Saves what waits, and returns what came in between that is not a change.
fn write_batch(
    connection: &mut Connection,
    first: Job,
    waiting: &mpsc::Receiver<Work>,
) -> rusqlite::Result<Option<Work>> {
    let mut transaction = connection.transaction()?;
    let mut replies = vec![first(&mut transaction)];
    let mut left = None;
    while replies.len() < BATCH
        && let Ok(work) = waiting.try_recv()
    {
        match work {
            Work::Change(job) => replies.push(job(&mut transaction)),
            other => {
                left = Some(other);
                break;
            }
        }
    }
    let saved = transaction.commit().map_err(Arc::new);
    for reply in replies {
        reply(saved.clone());
    }
    Ok(left)
}
