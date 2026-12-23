use std::{fmt, io};

/// A failure of the engine process or of its protocol.
///
/// Failures reported by the model provider are not errors here: they end the turn with
/// [`TurnStatus::Failed`](crate::TurnStatus::Failed).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum EngineError {
    #[error("could not start `{program}`")]
    Spawn {
        program: String,
        #[source]
        source: io::Error,
    },
    #[error("could not talk to the engine process")]
    Pipe(#[from] io::Error),
    #[error("engine process ended: {0}")]
    Exited(ExitInfo),
    #[error("engine sent a line longer than {limit} bytes")]
    LineTooLong { limit: usize },
    #[error("could not encode a message for the engine")]
    Encode(#[source] serde_json::Error),
    #[error("engine sent an unreadable reply to `{method}`")]
    UnreadableReply {
        method: &'static str,
        #[source]
        source: serde_json::Error,
    },
    #[error("engine refused `{method}`: {message} (code {code})")]
    Refused {
        method: &'static str,
        code: i64,
        message: String,
    },
    #[error("engine did not answer `{method}` in time")]
    TimedOut { method: &'static str },
    #[error("a turn is already running in this conversation")]
    TurnInProgress,
    #[error("no turn is running in this conversation")]
    NoActiveTurn,
    #[error("events were not read fast enough and the conversation was dropped")]
    ConsumerTooSlow,
    #[error("the tool speaks version {0} of the protocol, which is not the one spoken here")]
    Version(u64),
    #[error("the session to continue no longer exists")]
    SessionLost,
    #[error("the tool has no mode in which it only reads")]
    NoReadOnlyMode,
}

/// How an engine process ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExitInfo {
    /// Exit code, absent when the process was killed by a signal.
    pub code: Option<i32>,
    /// The last lines the process wrote to its error output.
    pub stderr: String,
}

impl fmt::Display for ExitInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => write!(f, "code {code}")?,
            None => write!(f, "killed")?,
        }
        let stderr = self.stderr.trim();
        if stderr.is_empty() {
            return Ok(());
        }
        write!(f, ", {stderr}")
    }
}
