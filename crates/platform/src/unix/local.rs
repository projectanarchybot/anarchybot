//! A socket in the data folder, which only its person reaches.

use std::{
    env, fs,
    fs::File,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
};

use tokio::net::{UnixListener, UnixStream};

use super::files;
use crate::local::Line;

/// The longest path a socket may have on every Unix there is.
const LONGEST: usize = 100;

/// Who holds a name of a data folder.
#[derive(Debug)]
pub struct Listener {
    socket: UnixListener,
    /// Locked while it listens: the socket of one that is gone stays on the disk.
    _held: File,
}

impl Listener {
    /// # Errors
    ///
    /// Fails with `AddrInUse` when another program holds the name, or when the socket cannot be
    /// made.
    // Async for the callers, as the named pipe of Windows needs a runtime to be made in.
    #[allow(clippy::unused_async)]
    pub async fn listen(data: &Path, name: &str) -> io::Result<Self> {
        files::create_private_folder(data)?;
        let held = files::private_options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(data.join(format!("{name}.lock")))?;
        held.try_lock()
            .map_err(|_| io::Error::from(io::ErrorKind::AddrInUse))?;
        let path = socket(data, name)?;
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        Ok(Self {
            socket: UnixListener::bind(path)?,
            _held: held,
        })
    }

    /// The next one to connect.
    ///
    /// # Errors
    ///
    /// Fails when the socket does.
    pub async fn accept(&mut self) -> io::Result<Line> {
        let (line, _) = self.socket.accept().await?;
        Ok(Box::new(line))
    }
}

/// Reaches who holds `name` in `data`.
///
/// # Errors
///
/// Fails when nobody does.
pub async fn connect(data: &Path, name: &str) -> io::Result<Line> {
    Ok(Box::new(UnixStream::connect(socket(data, name)?).await?))
}

/// In the data folder, or, when its path is too long for a socket, in the folder the system keeps
/// for what this person runs.
fn socket(data: &Path, name: &str) -> io::Result<PathBuf> {
    let path = data.join(format!("{name}.sock"));
    if path.as_os_str().len() <= LONGEST {
        return Ok(path);
    }
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| io::Error::other("the path of the data is too long for a socket"))?;
    let mut hashed = DefaultHasher::new();
    data.hash(&mut hashed);
    Ok(Path::new(&runtime).join(format!("anarchy-{:016x}-{name}.sock", hashed.finish())))
}
