//! The tool by which a bot leaves a routine as steps, offered in the runs of one that may learn.

use std::sync::{Arc, Mutex, PoisonError};

use anarchy_engine::{OfferedTool, ToolCall, ToolReply};
use anarchy_store::{ConnectorId, TurnId};
use serde_json::{Value, json};

use super::{Source, Used};
use crate::Inner;

pub(crate) const RECIPE: &str = "routine_recipe";

pub(crate) fn recipe_tool() -> OfferedTool {
    let reads = json!({
        "type": "array",
        "description": "Readings you made in this answer: the tool and its arguments, with dates \
            written as {today}, {tomorrow} or {yesterday}",
        "items": {"type": "object", "properties": {
            "name": {"type": "string"},
            "tool": {"type": "string"},
            "arguments": {"type": "object"}
        }, "required": ["name", "tool", "arguments"]}
    });
    let fields = json!({
        "type": "array",
        "description": "The values to take: `path` in an answer in JSON, else the words `after` \
            and `before` the value in the visible text",
        "items": {"type": "object", "properties": {
            "name": {"type": "string"},
            "from": {"type": "string", "description": "Name of a reading"},
            "path": {"type": "string"},
            "after": {"type": "string"},
            "before": {"type": "string"}
        }, "required": ["name", "from"]}
    });
    let ending = |description: &str| {
        json!({"description": description, "anyOf": [
            {"type": "string", "enum": ["nothing", "call"]},
            {"type": "object", "properties": {"tell": {"type": "string"}}, "required": ["tell"]}
        ]})
    };
    OfferedTool::new(
        RECIPE,
        "When this routine only reads something and says what changed, leave it as steps, after \
         answering it, so that it can run without you. Never when anything is sent, bought or \
         changed, or when judging is needed.",
        &[
            ("reads", reads),
            ("fields", fields),
            (
                "changed",
                ending("When a value changed: what to tell, with {name} gaps, or call you"),
            ),
            ("same", ending("When all are as last time")),
        ],
        &["reads", "fields", "changed"],
    )
}

/// What one turn of a routine read, for the steps its bot may leave.
#[derive(Debug)]
pub(crate) struct Learner {
    inner: Arc<Inner>,
    turn: TurnId,
    used: Mutex<Vec<Used>>,
}

impl Learner {
    pub(crate) fn new(inner: Arc<Inner>, turn: TurnId) -> Self {
        Self {
            inner,
            turn,
            used: Mutex::default(),
        }
    }

    pub(crate) fn saw(&self, call: &ToolCall, app: Option<(&ConnectorId, &str, &str)>) {
        if let Some(source) = Source::of(&call.tool, &call.action, &call.input, app) {
            self.used().push(Used {
                tool: call.tool.clone(),
                source,
            });
        }
    }

    pub(crate) async fn run(&self, proposal: Value) -> ToolReply {
        let used = self.used().clone();
        match self.inner.propose_recipe(self.turn, &proposal, &used).await {
            Ok(()) => ToolReply::done(
                "Kept. It is tried beside you in the next runs. Answer this one as always.",
            ),
            Err(why) => ToolReply::failed(why),
        }
    }

    fn used(&self) -> std::sync::MutexGuard<'_, Vec<Used>> {
        // Nothing done under this lock can panic.
        self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
