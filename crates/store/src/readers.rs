use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
};

use rusqlite::{Connection, OpenFlags};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{StoreError, keep_prepared};

/// Reads at once, for each processor, and the fewest and most of them on any machine. A query is
/// work of a processor, so more would only take turns at it.
const PER_PROCESSOR: usize = 2;
const FEWEST: usize = 8;
const MOST: usize = 32;

/// Connections that only read. They never wait for the writer, nor make it wait.
///
/// One that was opened is kept: the first query of a connection reads the whole schema, which
/// takes many times what the query does. So no more reads run at once than there are connections
/// to keep, and the others wait for one.
#[derive(Debug)]
pub(crate) struct Readers {
    path: PathBuf,
    idle: Mutex<Vec<Connection>>,
    free: Arc<Semaphore>,
}

impl Readers {
    pub(crate) fn new(path: PathBuf) -> Self {
        let processors = thread::available_parallelism().map_or(1, usize::from);
        let at_once = (processors * PER_PROCESSOR).clamp(FEWEST, MOST);
        Self {
            path,
            idle: Mutex::default(),
            free: Arc::new(Semaphore::new(at_once)),
        }
    }

    /// Waits for a connection to be free, without taking a thread meanwhile. Held while reading.
    pub(crate) async fn turn(&self) -> Result<OwnedSemaphorePermit, StoreError> {
        let free = Arc::clone(&self.free);
        free.acquire_owned().await.map_err(|_| StoreError::Stopped)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// A connection that remembers nothing of what was read before.
    pub(crate) fn open(&self) -> Result<Connection, StoreError> {
        let opened = Connection::open_with_flags(
            &self.path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        keep_prepared(&opened);
        Ok(opened)
    }

    /// Runs `query`, which sees one single moment of the database however many steps it takes.
    pub(crate) fn read<T>(
        &self,
        query: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        // If the lock is poisoned, the idle connections are simply not used anymore.
        let idle = self.idle.lock().ok().and_then(|mut idle| idle.pop());
        let connection = match idle {
            Some(connection) => connection,
            None => self.open()?,
        };
        let moment = connection.unchecked_transaction()?;
        let result = query(&moment);
        moment.finish()?;
        if let Ok(mut idle) = self.idle.lock() {
            idle.push(connection);
        }
        result
    }
}
