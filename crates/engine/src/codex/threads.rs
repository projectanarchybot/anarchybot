//! What Codex keeps of a thread on disk.

use serde::{Serialize, de::IgnoredAny};

use super::CodexServer;
use crate::EngineError;

impl CodexServer {
    /// Deletes what Codex keeps of a thread, so that no later turn can read it again.
    ///
    /// # Errors
    ///
    /// Fails when the process is gone, or Codex says it cannot delete the thread.
    pub async fn delete_thread(&self, thread_id: &str) -> Result<(), EngineError> {
        let _: IgnoredAny = self
            .shared
            .call("thread/delete", &Params { thread_id })
            .await?;
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Params<'a> {
    thread_id: &'a str,
}
