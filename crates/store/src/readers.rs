use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use std::time::Instant;

use anarchy_platform::probe;
use rusqlite::{Connection, OpenFlags};

use crate::{StoreError, keep_prepared};

/// Connections kept open while nobody reads.
const IDLE: usize = 4;

/// Connections that only read. They never wait for the writer, nor make it wait.
#[derive(Debug)]
pub(crate) struct Readers {
    path: PathBuf,
    idle: Mutex<Vec<Connection>>,
}

impl Readers {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self {
            path,
            idle: Mutex::default(),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Runs `query`, which sees one single moment of the database however many steps it takes.
    pub(crate) fn read<T>(
        &self,
        query: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        // If the lock is poisoned, the idle connections are simply not used anymore.
        let idle = self.idle.lock().ok().and_then(|mut idle| idle.pop());
        let fresh = idle.is_none();
        let connection = match idle {
            Some(connection) => connection,
            None => {
                let opening = Instant::now();
                let opened = Connection::open_with_flags(
                    &self.path,
                    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
                )?;
                keep_prepared(&opened);
                probe::note(1, opening.elapsed());
                opened
            }
        };
        let running = Instant::now();
        let moment = connection.unchecked_transaction()?;
        let result = query(&moment);
        moment.finish()?;
        probe::note(if fresh { 2 } else { 3 }, running.elapsed());
        if let Ok(mut idle) = self.idle.lock()
            && idle.len() < IDLE
        {
            idle.push(connection);
        }
        result
    }
}
