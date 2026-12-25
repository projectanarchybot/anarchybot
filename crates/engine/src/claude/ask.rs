//! Questions to a process of Claude Code of its own, answered without a turn: nothing is sent to
//! the model, so nothing is spent.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{EngineError, Launch, lines::encode, process::CliProcess};

pub(super) struct Asker {
    process: CliProcess,
    /// How many questions went, which tells the answers apart.
    asked: u32,
}

impl Asker {
    pub(super) fn start(launch: &Launch) -> Result<Self, EngineError> {
        let mut launch = launch.clone();
        launch.harden();
        let args = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--strict-mcp-config",
            "--no-chrome",
            "--setting-sources",
            "",
        ];
        Ok(Self {
            process: CliProcess::spawn(&launch, &args)?,
            asked: 0,
        })
    }

    /// Asks `subtype` with what goes with it, and gives what was answered.
    pub(super) async fn ask(
        &mut self,
        subtype: &'static str,
        with: Value,
    ) -> Result<Value, EngineError> {
        self.asked += 1;
        let id = format!("{subtype}-{}", self.asked);
        let mut request = json!({"subtype": subtype});
        if let (Some(request), Value::Object(with)) = (request.as_object_mut(), with) {
            request.extend(with);
        }
        let line = json!({"type": "control_request", "request_id": id, "request": request});
        self.process.stdin.send(encode(&line)?).await?;
        loop {
            let Some(line) = self.process.stdout.next_line().await? else {
                return Err(EngineError::Exited(self.process.exit_info().await));
            };
            // Whatever else it says first is not the answer.
            if let Ok(line) = serde_json::from_slice::<Line>(line)
                && line.response.request_id == id
            {
                return match line.response.subtype.as_str() {
                    "success" => Ok(line.response.response),
                    _ => Err(EngineError::Refused {
                        method: subtype,
                        code: 0,
                        message: String::new(),
                    }),
                };
            }
        }
    }

    pub(super) async fn end(mut self) {
        self.process.shutdown().await;
    }
}

#[derive(Deserialize)]
struct Line {
    response: Response,
}

#[derive(Deserialize)]
struct Response {
    request_id: String,
    subtype: String,
    #[serde(default)]
    response: Value,
}
