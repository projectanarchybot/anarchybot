use std::{
    ffi::{OsStr, OsString},
    fmt, io,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};

use anarchy_platform::{env::inherited, process::Tree, program};
use tokio::{
    io::AsyncReadExt,
    process::{ChildStderr, ChildStdin, ChildStdout, Command},
    task::JoinHandle,
    time::timeout,
};

use crate::{
    EngineError, ExitInfo,
    lines::{LineReader, LineWriter},
    lock,
    running::{BOT_VARIABLE, Listing},
};

/// Tool results can carry whole images, so the limit is generous. It only stops runaway output.
const LINE_LIMIT: usize = 32 * 1024 * 1024;
const STDERR_TAIL: usize = 8 * 1024;
const EXIT_GRACE: Duration = Duration::from_millis(500);
const CLOSE_GRACE: Duration = Duration::from_secs(2);
const STDERR_GRACE: Duration = Duration::from_millis(100);

/// Where and how to run an engine program.
#[derive(Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    pub cwd: PathBuf,
    /// Extra variables for the process. Values never appear in debug output.
    pub env: Vec<(OsString, OsString)>,
    /// Variables of the server it must not inherit.
    pub without: &'static [&'static str],
}

impl Launch {
    /// Keeps what an engine runs from starting other programs by the way: no pager that could take
    /// commands, no program named by the settings of a repository, and no folder taken for a
    /// repository only because it looks like one.
    pub fn harden(&mut self) {
        const SETTINGS: [(&str, &str); 2] = [
            ("safe.bareRepository", "explicit"),
            ("core.fsmonitor", "false"),
        ];
        let mut set = |name: String, value: &str| self.env.push((name.into(), value.into()));
        set("PAGER".into(), "cat");
        set("GIT_PAGER".into(), "cat");
        set("GIT_CONFIG_COUNT".into(), &SETTINGS.len().to_string());
        for (number, (key, value)) in SETTINGS.into_iter().enumerate() {
            set(format!("GIT_CONFIG_KEY_{number}"), key);
            set(format!("GIT_CONFIG_VALUE_{number}"), value);
        }
    }

    #[must_use]
    pub fn new(program: impl Into<PathBuf>, cwd: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            cwd: cwd.into(),
            env: Vec::new(),
            without: &[],
        }
    }
}

impl fmt::Debug for Launch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<_> = self.env.iter().map(|(name, _)| name).collect();
        f.debug_struct("Launch")
            .field("program", &self.program)
            .field("cwd", &self.cwd)
            .field("env", &names)
            .finish()
    }
}

impl Launch {
    pub(crate) fn spawn_error(&self, source: io::Error) -> EngineError {
        EngineError::Spawn {
            program: self.program.display().to_string(),
            source,
        }
    }
}

/// The program of `launch` with `args`, with only the variables it may see, and its output and
/// errors to be read.
pub(crate) fn command<S: AsRef<OsStr>>(launch: &Launch, args: &[S]) -> io::Result<Command> {
    let (program, before) = program::resolve(&launch.program)?;
    let mut command = Command::new(program);
    command
        .args(before)
        .args(args)
        .current_dir(&launch.cwd)
        .env_clear()
        .envs(inherited())
        .envs(launch.env.iter().map(|(name, value)| (name, value)))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for name in launch.without {
        command.env_remove(name);
    }
    Ok(command)
}

/// Starts the program of `launch`, with all three of its pipes to be used.
pub(crate) fn spawn_piped(
    launch: &Launch,
    args: &[&str],
) -> Result<(Tree, ChildStdin, ChildStdout, ChildStderr), EngineError> {
    let spawn_error = |source| launch.spawn_error(source);
    let mut command = command(launch, args).map_err(spawn_error)?;
    command.stdin(Stdio::piped());
    let mut tree = Tree::spawn(command).map_err(spawn_error)?;
    let (stdin, stdout, stderr) = tree
        .take_pipes()
        .ok_or_else(|| spawn_error(io::Error::other("a pipe is missing")))?;
    Ok((tree, stdin, stdout, stderr))
}

/// A running engine program and everything it started.
#[derive(Debug)]
pub(crate) struct CliProcess {
    tree: Tree,
    /// Listed among the engines while this is alive.
    _listing: Option<Listing>,
    stderr: StderrTail,
    pub(crate) stdout: LineReader<ChildStdout>,
    pub(crate) stdin: LineWriter,
}

impl CliProcess {
    pub(crate) fn spawn(launch: &Launch, args: &[&str]) -> Result<Self, EngineError> {
        let (tree, stdin, stdout, stderr) = spawn_piped(launch, args)?;
        let bot = launch
            .env
            .iter()
            .find(|(name, _)| name == BOT_VARIABLE)
            .map(|(_, value)| value.to_string_lossy().into_owned());
        Ok(Self {
            _listing: tree.id().map(|pid| Listing::new(pid, bot)),
            tree,
            stderr: StderrTail::start(stderr),
            stdout: LineReader::new(stdout, LINE_LIMIT),
            stdin: LineWriter::start(stdin),
        })
    }

    pub(crate) fn is_running(&mut self) -> bool {
        matches!(self.tree.try_wait(), Ok(None))
    }

    /// Collects how the process ended, after its output closed.
    pub(crate) async fn exit_info(&mut self) -> ExitInfo {
        let ended = timeout(EXIT_GRACE, self.tree.wait()).await;
        self.tree.kill();
        let status = match ended {
            Ok(status) => status,
            Err(_) => self.tree.wait().await,
        };
        ExitInfo {
            code: status.ok().and_then(|status| status.code()),
            stderr: self.stderr.finish().await,
        }
    }

    /// Lets the process finish on its own, then kills whatever is left.
    pub(crate) async fn shutdown(&mut self) {
        self.stdin.close().await;
        // Whether it ended or ran out of time, everything is killed next.
        let _ = timeout(CLOSE_GRACE, self.tree.wait()).await;
        self.tree.kill();
    }
}

/// Drains the error output so the process never blocks on it, keeping only the end.
#[derive(Debug)]
pub struct StderrTail {
    tail: Arc<Mutex<Vec<u8>>>,
    task: Option<JoinHandle<()>>,
}

impl StderrTail {
    pub fn start(mut stderr: ChildStderr) -> Self {
        let tail = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&tail);
        let task = tokio::spawn(async move {
            let mut chunk = [0; 1024];
            while let Ok(read @ 1..) = stderr.read(&mut chunk).await {
                let mut tail = lock(&shared);
                tail.extend_from_slice(&chunk[..read]);
                let excess = tail.len().saturating_sub(STDERR_TAIL);
                tail.drain(..excess);
            }
        });
        Self {
            tail,
            task: Some(task),
        }
    }

    /// What is left of it, waiting a moment for the last words.
    pub async fn finish(&mut self) -> String {
        if let Some(task) = self.task.take() {
            // Running out of time only means a shorter tail.
            let _ = timeout(STDERR_GRACE, task).await;
        }
        String::from_utf8_lossy(&lock(&self.tail)).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_hides_env_values() {
        let mut launch = Launch::new("claude", "/work");
        launch.env.push(("API_KEY".into(), "very-secret".into()));

        let shown = format!("{launch:?}");

        assert!(shown.contains("API_KEY"));
        assert!(!shown.contains("very-secret"));
    }
}
