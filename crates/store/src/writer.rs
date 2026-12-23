use std::{
    fs::File,
    sync::{Arc, mpsc},
    thread::{self, JoinHandle},
};

use rusqlite::{Connection, Transaction};
use tokio::sync::oneshot;

use crate::{StoreError, asked};

/// Changes saved together at most, so that the first one never waits long for the last.
const BATCH: usize = 256;

/// Runs inside the transaction, and leaves behind what to do once it is saved.
type Job = Box<dyn FnOnce(&mut Transaction<'_>) -> Reply + Send>;
type Reply = Box<dyn FnOnce(Result<(), Arc<rusqlite::Error>>)>;

/// The only one that changes the database: a thread that owns the connection.
///
/// Whatever arrives while it is saving goes together in the next transaction. Alone, a change
/// is saved at once.
#[derive(Debug)]
pub(crate) struct Writer {
    jobs: mpsc::Sender<Job>,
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
        self.jobs.send(job).map_err(|_| StoreError::Stopped)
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

fn write_all(mut connection: Connection, waiting: &mpsc::Receiver<Job>) {
    while let Ok(first) = waiting.recv() {
        // Dropping the jobs tells whoever waits that they were not done.
        if let Err(error) = write_batch(&mut connection, first, waiting) {
            tracing::error!(%error, "could not begin to save");
        }
    }
}

fn write_batch(
    connection: &mut Connection,
    first: Job,
    waiting: &mpsc::Receiver<Job>,
) -> rusqlite::Result<()> {
    let mut transaction = connection.transaction()?;
    let mut replies = vec![first(&mut transaction)];
    while replies.len() < BATCH
        && let Ok(job) = waiting.try_recv()
    {
        replies.push(job(&mut transaction));
    }
    let saved = transaction.commit().map_err(Arc::new);
    for reply in replies {
        reply(saved.clone());
    }
    Ok(())
}
