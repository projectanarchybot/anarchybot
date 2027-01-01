//! A named pipe called after the data folder. Only its person and administrators may write into it.

use std::{io, mem, path::Path, time::Duration};

use tokio::{
    net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions},
    time::sleep,
};

use super::signals::pipe_name;
use crate::local::Line;

/// What Windows says to who asks to be the first of a name that another one holds.
const ACCESS_DENIED: i32 = 5;
/// Another one is being answered.
const PIPE_BUSY: i32 = 231;
/// How many times a busy pipe is tried again, and how far apart.
const TRIES: u32 = 40;
const BETWEEN: Duration = Duration::from_millis(50);

/// Who holds a name of a data folder.
#[derive(Debug)]
pub struct Listener {
    name: String,
    next: NamedPipeServer,
}

impl Listener {
    /// # Errors
    ///
    /// Fails with `AddrInUse` when another program holds the name, or when the pipe cannot be
    /// made.
    // The same shape as on Unix, where it has to wait.
    #[allow(clippy::unused_async)]
    pub async fn listen(data: &Path, name: &str) -> io::Result<Self> {
        let name = format!("{}-{name}", pipe_name(data));
        let next = ServerOptions::new()
            .first_pipe_instance(true)
            .create(&name)
            .map_err(|error| match error.raw_os_error() {
                Some(ACCESS_DENIED) => io::Error::new(io::ErrorKind::AddrInUse, error),
                _ => error,
            })?;
        Ok(Self { name, next })
    }

    /// The next one to connect.
    ///
    /// # Errors
    ///
    /// Fails when the pipe does.
    pub async fn accept(&mut self) -> io::Result<Line> {
        self.next.connect().await?;
        // One more before this one is used, so that nobody finds the name free.
        let next = ServerOptions::new().create(&self.name)?;
        Ok(Box::new(mem::replace(&mut self.next, next)))
    }
}

/// Reaches who holds `name` in `data`.
///
/// # Errors
///
/// Fails when nobody does.
pub async fn connect(data: &Path, name: &str) -> io::Result<Line> {
    let name = format!("{}-{name}", pipe_name(data));
    for _ in 0..TRIES {
        match ClientOptions::new().open(&name) {
            Ok(pipe) => return Ok(Box::new(pipe)),
            Err(error) if error.raw_os_error() == Some(PIPE_BUSY) => sleep(BETWEEN).await,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::from(io::ErrorKind::TimedOut))
}
