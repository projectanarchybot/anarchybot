use std::{
    ffi::OsString,
    fmt,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};

use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use tokio::{
    io::AsyncReadExt,
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    task::JoinHandle,
    time::timeout,
};

use crate::{
    EngineError, ExitInfo,
    lines::{LineReader, LineWriter},
    lock,
};

/// Tool results can carry whole images, so the limit is generous. It only stops runaway output.
const LINE_LIMIT: usize = 32 * 1024 * 1024;
const STDERR_TAIL: usize = 8 * 1024;
const EXIT_GRACE: Duration = Duration::from_millis(500);
const CLOSE_GRACE: Duration = Duration::from_secs(2);
const STDERR_GRACE: Duration = Duration::from_millis(100);

/// The only variables an engine inherits from the server. Everything else, secrets included,
/// must be passed on purpose through [`Launch::env`].
const INHERITED_ENV: &[&str] = &[
    "HOME",
    "USER",
    "LOGNAME",
    "PATH",
    "SHELL",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TZ",
    "TMPDIR",
    "XDG_CACHE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "NODE_EXTRA_CA_CERTS",
    "SSL_CERT_DIR",
    "SSL_CERT_FILE",
];

/// What anything started on behalf of the person inherits from the server, and nothing else.
pub fn inherited_env() -> impl Iterator<Item = (&'static str, OsString)> {
    INHERITED_ENV
        .iter()
        .filter_map(|name| Some((*name, std::env::var_os(name)?)))
}

/// Where and how to run an engine program.
#[derive(Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    pub cwd: PathBuf,
    /// Extra variables for the process. Values never appear in debug output.
    pub env: Vec<(OsString, OsString)>,
}

impl Launch {
    /// Keeps what an engine runs from starting other programs by the way: no pager that could take
    /// commands, no program named by the settings of a repository, and no folder taken for a
    /// repository only because it looks like one.
    pub(crate) fn harden(&mut self) {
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

/// A running engine program and everything it started.
#[derive(Debug)]
pub(crate) struct CliProcess {
    child: Child,
    /// The process group, until it is killed.
    group: Option<Pid>,
    stderr: StderrTail,
    pub(crate) stdout: LineReader<ChildStdout>,
    pub(crate) stdin: LineWriter,
}

impl CliProcess {
    pub(crate) fn spawn(launch: &Launch, args: &[&str]) -> Result<Self, EngineError> {
        let spawn_error = |source| EngineError::Spawn {
            program: launch.program.display().to_string(),
            source,
        };
        let mut child = Command::new(&launch.program)
            .args(args)
            .current_dir(&launch.cwd)
            .env_clear()
            .envs(inherited_env())
            .envs(launch.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true)
            .spawn()
            .map_err(spawn_error)?;

        let group = child
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .map(Pid::from_raw);
        let (stdin, stdout, stderr) = take_pipes(&mut child)
            .ok_or_else(|| spawn_error(std::io::Error::other("a pipe is missing")))?;
        Ok(Self {
            child,
            group,
            stderr: StderrTail::start(stderr),
            stdout: LineReader::new(stdout, LINE_LIMIT),
            stdin: LineWriter::start(stdin),
        })
    }

    pub(crate) fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Collects how the process ended, after its output closed.
    pub(crate) async fn exit_info(&mut self) -> ExitInfo {
        let ended = timeout(EXIT_GRACE, self.child.wait()).await;
        self.kill_group();
        let status = match ended {
            Ok(status) => status,
            Err(_) => self.child.wait().await,
        };
        ExitInfo {
            code: status.ok().and_then(|status| status.code()),
            stderr: self.stderr.finish().await,
        }
    }

    /// Lets the process finish on its own, then kills whatever is left.
    pub(crate) async fn shutdown(&mut self) {
        self.stdin.close().await;
        // Whether it ended or ran out of time, the group is killed next.
        let _ = timeout(CLOSE_GRACE, self.child.wait()).await;
        self.kill_group();
    }

    fn kill_group(&mut self) {
        if let Some(group) = self.group.take() {
            // An error means that nothing of the group is left.
            let _ = killpg(group, Signal::SIGKILL);
        }
    }
}

impl Drop for CliProcess {
    fn drop(&mut self) {
        self.kill_group();
    }
}

fn take_pipes(child: &mut Child) -> Option<(ChildStdin, ChildStdout, ChildStderr)> {
    Some((
        child.stdin.take()?,
        child.stdout.take()?,
        child.stderr.take()?,
    ))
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
