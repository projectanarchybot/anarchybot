//! Runs a command of a tool to its end, with the same care as the engines.

use std::time::Duration;

use tokio::time::timeout;

use crate::{EngineError, Launch, process::CliProcess};

/// More output than this is not something these commands say.
const OUTPUT_LIMIT: usize = 64 * 1024;

/// How a command ended and what it wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    pub success: bool,
    /// The code it ended with, absent when something else ended it.
    pub code: Option<i32>,
    pub stdout: String,
}

/// Runs the program of `launch` with `args`. Its group is killed at the end, or when `limit`
/// passes, or when the future is dropped.
///
/// # Errors
///
/// Fails when the program cannot be started, cannot be read or takes longer than `limit`.
pub async fn run_tool(
    launch: &Launch,
    args: &[&str],
    limit: Duration,
) -> Result<ToolOutput, EngineError> {
    let mut process = CliProcess::spawn(launch, args)?;
    let finished = timeout(limit, async {
        let mut stdout = String::new();
        while let Some(line) = process.stdout.next_line().await? {
            if stdout.len() < OUTPUT_LIMIT {
                stdout.push_str(&String::from_utf8_lossy(line));
                stdout.push('\n');
            }
        }
        let code = process.exit_info().await.code;
        let success = code == Some(0);
        Ok(ToolOutput {
            success,
            code,
            stdout,
        })
    });
    finished
        .await
        .map_err(|_| EngineError::TimedOut { method: "command" })?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn tells_how_a_command_ended() -> Result<(), EngineError> {
        let shell = Launch::new("sh", "/");
        let patient = Duration::from_secs(60);

        let said = run_tool(&shell, &["-c", "echo um; echo dois"], patient).await?;
        let failed = run_tool(&shell, &["-c", "exit 1"], patient).await?;
        let late = run_tool(&shell, &["-c", "sleep 30"], Duration::from_millis(50)).await;

        assert_eq!((said.success, said.stdout.as_str()), (true, "um\ndois\n"));
        assert!(!failed.success);
        assert!(matches!(late, Err(EngineError::TimedOut { .. })));
        Ok(())
    }
}
