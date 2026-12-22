//! Claude Code, one process per conversation.
//!
//! The process stays alive between turns, so only the first turn pays for its start. An interrupt
//! goes through the protocol and leaves the process, and the conversation, ready for the next turn.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use serde::{Deserialize, Serialize, de::IgnoredAny};
use uuid::Uuid;

use crate::{
    Conversation, EngineError, EngineEvent, FailureKind, InterruptHandle, Launch, QuotaWindow,
    TokenUsage, TurnFailure, TurnOutcome, TurnStatus,
    conversation::InterruptTarget,
    lines::{LineWriter, encode},
    process::CliProcess,
};

#[derive(Debug, Clone)]
pub struct ClaudeOptions {
    pub launch: Launch,
    pub model: String,
    pub system_prompt: String,
    /// Built-in tools the model may use. Empty means none.
    pub tools: Vec<String>,
    /// Folders besides the working one whose files may be read.
    pub read_also: Vec<PathBuf>,
    pub session_id: Uuid,
    /// Whether `session_id` already exists on disk and must be continued.
    pub resume: bool,
}

impl ClaudeOptions {
    /// Whether a process started with `other` can serve these options.
    ///
    /// `resume` is left out on purpose: a live process already holds its session.
    pub(crate) fn same_process(&self, other: &Self) -> bool {
        self.session_id == other.session_id
            && self.launch == other.launch
            && self.model == other.model
            && self.system_prompt == other.system_prompt
            && self.tools == other.tools
            && self.read_also == other.read_also
    }
}

/// A conversation held by a live Claude Code process.
#[derive(Debug)]
pub struct ClaudeConversation {
    options: ClaudeOptions,
    process: CliProcess,
    turn: Arc<TurnFlags>,
    parser: Parser,
}

#[derive(Debug, Default)]
struct TurnFlags {
    active: AtomicBool,
    interrupted: AtomicBool,
    requests: AtomicU64,
}

impl ClaudeConversation {
    /// Starts the process without sending anything, so it can load ahead of the first turn.
    ///
    /// # Errors
    ///
    /// Fails when the program cannot be started.
    pub fn start(options: ClaudeOptions) -> Result<Self, EngineError> {
        let mut launch = options.launch.clone();
        launch.env.push((
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".into(),
            "1".into(),
        ));
        let session_id = options.session_id.to_string();
        let tools = options.tools.join(",");
        let session_flag = if options.resume {
            "--resume"
        } else {
            "--session-id"
        };
        let args = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--strict-mcp-config",
            // The browser of the person is never offered, even when their own setup turns it on.
            "--no-chrome",
            "--setting-sources",
            "",
            "--tools",
            &tools,
            "--model",
            &options.model,
            "--system-prompt",
            &options.system_prompt,
            session_flag,
            &session_id,
        ];
        let read_also: Vec<_> = options
            .read_also
            .iter()
            .map(|folder| folder.to_string_lossy())
            .collect();
        let mut args = args.to_vec();
        for folder in &read_also {
            args.extend(["--add-dir", folder]);
        }
        let process = CliProcess::spawn(&launch, &args)?;
        Ok(Self {
            options,
            process,
            turn: Arc::default(),
            parser: Parser::default(),
        })
    }

    #[must_use]
    pub fn options(&self) -> &ClaudeOptions {
        &self.options
    }

    /// Whether the process is alive and waiting for a turn.
    pub fn is_ready(&mut self) -> bool {
        !self.turn.active.load(Ordering::Acquire) && self.process.is_running()
    }

    /// Lets the process finish by itself, killing it if it takes too long.
    pub async fn shutdown(mut self) {
        self.process.shutdown().await;
    }
}

impl Conversation for ClaudeConversation {
    async fn send(&mut self, prompt: &str) -> Result<(), EngineError> {
        if self.turn.active.load(Ordering::Acquire) {
            return Err(EngineError::TurnInProgress);
        }
        let line = encode(&UserLine::new(prompt))?;
        self.turn.interrupted.store(false, Ordering::Release);
        self.process.stdin.send(line).await?;
        // Only now, so an interrupt can never be written ahead of the prompt it should stop.
        self.turn.active.store(true, Ordering::Release);
        Ok(())
    }

    async fn next_event(&mut self) -> Result<EngineEvent, EngineError> {
        if !self.turn.active.load(Ordering::Acquire) {
            return Err(EngineError::NoActiveTurn);
        }
        loop {
            let Some(line) = self.process.stdout.next_line().await? else {
                return Err(EngineError::Exited(self.process.exit_info().await));
            };
            let interrupted = self.turn.interrupted.load(Ordering::Acquire);
            let Some(event) = self.parser.apply(line, interrupted) else {
                continue;
            };
            if matches!(event, EngineEvent::Done(_)) {
                self.turn.active.store(false, Ordering::Release);
            }
            return Ok(event);
        }
    }

    fn interrupt_handle(&self) -> InterruptHandle {
        InterruptHandle(InterruptTarget::Claude(ClaudeInterrupt {
            stdin: self.process.stdin.clone(),
            turn: Arc::clone(&self.turn),
        }))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ClaudeInterrupt {
    stdin: LineWriter,
    turn: Arc<TurnFlags>,
}

impl ClaudeInterrupt {
    pub(crate) async fn interrupt(&self) -> Result<bool, EngineError> {
        if !self.turn.active.load(Ordering::Acquire) {
            return Ok(false);
        }
        self.turn.interrupted.store(true, Ordering::Release);
        let number = self.turn.requests.fetch_add(1, Ordering::Relaxed);
        let line = encode(&ControlLine {
            kind: "control_request",
            request_id: format!("interrupt-{number}"),
            request: ControlRequest {
                subtype: "interrupt",
            },
        })?;
        self.stdin.send(line).await?;
        Ok(true)
    }
}

#[derive(Serialize)]
struct UserLine<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    message: UserMessage<'a>,
}

#[derive(Serialize)]
struct UserMessage<'a> {
    role: &'static str,
    content: [TextBlock<'a>; 1],
}

#[derive(Serialize)]
struct TextBlock<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'a str,
}

impl<'a> UserLine<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            kind: "user",
            message: UserMessage {
                role: "user",
                content: [TextBlock { kind: "text", text }],
            },
        }
    }
}

#[derive(Serialize)]
struct ControlLine {
    #[serde(rename = "type")]
    kind: &'static str,
    request_id: String,
    request: ControlRequest,
}

#[derive(Serialize)]
struct ControlRequest {
    subtype: &'static str,
}

/// Turns output lines into events. Unknown lines are skipped, so a newer CLI does not break it.
#[derive(Debug, Default)]
struct Parser {
    /// What this process has cost so far. The CLI only reports the running total.
    spent_usd: f64,
    /// Error code of the last assistant message, which the final result does not repeat.
    failure: Option<String>,
}

impl Parser {
    fn apply(&mut self, line: &[u8], interrupted: bool) -> Option<EngineEvent> {
        let kind = parse::<LineKind>(line)?.kind;
        match kind.as_str() {
            "stream_event" => parse::<StreamLine>(line)?.into_event(),
            "assistant" => {
                let message = parse::<AssistantLine>(line)?;
                if message.error.is_some() {
                    self.failure = message.error;
                }
                None
            }
            "rate_limit_event" => parse::<QuotaLine>(line)?.into_event(),
            "result" => {
                // A result always ends the turn, even one that cannot be read.
                let result = parse(line).unwrap_or_else(ResultLine::unreadable);
                Some(EngineEvent::Done(self.finish(result, interrupted)))
            }
            _ => None,
        }
    }

    fn finish(&mut self, result: ResultLine, interrupted: bool) -> TurnOutcome {
        let failure = self.failure.take();
        let cost_usd = result.total_cost_usd.map(|total| {
            let turn = (total - self.spent_usd).max(0.0);
            self.spent_usd = total;
            turn
        });
        let aborted = result
            .terminal_reason
            .as_deref()
            .is_some_and(|reason| reason.starts_with("aborted"));
        let status = if !result.is_error && result.subtype == "success" {
            TurnStatus::Completed
        } else if interrupted || aborted {
            TurnStatus::Interrupted
        } else {
            let code = failure
                .as_deref()
                .or(result.startup_failure_reason.as_deref())
                .unwrap_or(&result.subtype);
            TurnStatus::Failed(TurnFailure {
                kind: failure_kind(code, result.api_error_status),
                message: result
                    .result
                    .filter(|text| !text.is_empty())
                    .unwrap_or_else(|| code.to_owned()),
            })
        };
        TurnOutcome {
            status,
            usage: result.usage.into(),
            cost_usd,
        }
    }
}

fn failure_kind(code: &str, http_status: Option<u16>) -> FailureKind {
    match (code, http_status) {
        ("authentication_failed", _) | (_, Some(401 | 403)) => FailureKind::SignedOut,
        ("rate_limit" | "billing_error", _) | (_, Some(402 | 429)) => FailureKind::QuotaExceeded,
        ("resume_target_not_found", _) => FailureKind::SessionLost,
        ("server_error" | "overloaded", _) | (_, Some(500..)) => FailureKind::Overloaded,
        _ => FailureKind::Other,
    }
}

fn parse<'a, T: Deserialize<'a>>(line: &'a [u8]) -> Option<T> {
    serde_json::from_slice(line)
        // The line itself may hold private text, so only the reason is logged.
        .inspect_err(|error| tracing::warn!(%error, "skipped an unreadable line from Claude Code"))
        .ok()
}

#[derive(Deserialize)]
struct LineKind {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct StreamLine {
    event: StreamEvent,
    /// Present when the text belongs to a subagent and not to the answer.
    #[serde(default)]
    parent_tool_use_id: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct StreamEvent {
    #[serde(default)]
    delta: Option<Delta>,
}

#[derive(Deserialize)]
struct Delta {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    thinking: Option<String>,
}

impl StreamLine {
    fn into_event(self) -> Option<EngineEvent> {
        if self.parent_tool_use_id.is_some() {
            return None;
        }
        match self.event.delta? {
            Delta {
                text: Some(text), ..
            } if !text.is_empty() => Some(EngineEvent::Text(text)),
            Delta {
                thinking: Some(thinking),
                ..
            } if !thinking.is_empty() => Some(EngineEvent::Thinking(thinking)),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct AssistantLine {
    #[serde(default)]
    error: Option<String>,
}

#[derive(Deserialize)]
struct QuotaLine {
    rate_limit_info: QuotaInfo,
}

#[derive(Deserialize)]
struct QuotaInfo {
    #[serde(default, rename = "unifiedWindows")]
    windows: QuotaWindows,
}

#[derive(Deserialize, Default)]
struct QuotaWindows {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    utilization: f64,
    #[serde(default, rename = "resetsAt")]
    resets_at: Option<u64>,
}

impl QuotaLine {
    fn into_event(self) -> Option<EngineEvent> {
        const FIVE_HOURS: u64 = 5 * 60;
        const SEVEN_DAYS: u64 = 7 * 24 * 60;

        let windows = self.rate_limit_info.windows;
        let windows: Vec<_> = [
            (FIVE_HOURS, windows.five_hour),
            (SEVEN_DAYS, windows.seven_day),
        ]
        .into_iter()
        .filter_map(|(minutes, window)| {
            let window = window?;
            Some(QuotaWindow {
                minutes: Some(minutes),
                used_percent: window.utilization * 100.0,
                resets_at: window.resets_at,
            })
        })
        .collect();
        (!windows.is_empty()).then_some(EngineEvent::Quota(windows))
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ResultLine {
    subtype: String,
    is_error: bool,
    result: Option<String>,
    terminal_reason: Option<String>,
    api_error_status: Option<u16>,
    startup_failure_reason: Option<String>,
    total_cost_usd: Option<f64>,
    usage: ClaudeUsage,
}

impl ResultLine {
    fn unreadable() -> Self {
        Self {
            subtype: "unreadable_result".to_owned(),
            is_error: true,
            ..Self::default()
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ClaudeUsage {
    input_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_read_input_tokens: u64,
    output_tokens: u64,
}

impl From<ClaudeUsage> for TokenUsage {
    fn from(usage: ClaudeUsage) -> Self {
        Self {
            input: usage.input_tokens + usage.cache_creation_input_tokens,
            cached_input: usage.cache_read_input_tokens,
            output: usage.output_tokens,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(parser: &mut Parser, line: &str, interrupted: bool) -> Option<TurnOutcome> {
        match parser.apply(line.as_bytes(), interrupted) {
            Some(EngineEvent::Done(outcome)) => Some(outcome),
            _ => None,
        }
    }

    #[test]
    fn reads_text_but_not_subagent_text() {
        let mut parser = Parser::default();
        let own = br#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Oi"}},"parent_tool_use_id":null}"#;
        let nested = br#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Oi"}},"parent_tool_use_id":"toolu_1"}"#;

        assert_eq!(
            parser.apply(own, false),
            Some(EngineEvent::Text("Oi".into()))
        );
        assert_eq!(parser.apply(nested, false), None);
    }

    #[test]
    fn skips_what_it_does_not_know() {
        let mut parser = Parser::default();

        for line in [
            "not json",
            "{}",
            r#"{"type":"brand_new"}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"","estimated_tokens":50}}}"#,
            r#"{"type":"stream_event","event":{"type":"message_delta","delta":{"stop_reason":"end_turn"}}}"#,
        ] {
            assert_eq!(parser.apply(line.as_bytes(), false), None, "{line}");
        }
    }

    #[test]
    fn reports_quota_windows() {
        let line = br#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"five_hour":{"utilization":0.25,"resetsAt":1700000000,"status":"allowed"}}}}"#;

        assert_eq!(
            Parser::default().apply(line, false),
            Some(EngineEvent::Quota(vec![QuotaWindow {
                minutes: Some(300),
                used_percent: 25.0,
                resets_at: Some(1_700_000_000),
            }]))
        );
    }

    #[test]
    fn splits_the_running_cost_into_turns() {
        let mut parser = Parser::default();
        let line = |total: f64| {
            format!(r#"{{"type":"result","subtype":"success","total_cost_usd":{total}}}"#)
        };

        let costs: Vec<_> = [0.5, 0.75, 0.75]
            .into_iter()
            .filter_map(|total| outcome(&mut parser, &line(total), false)?.cost_usd)
            .collect();

        assert_eq!(costs, [0.5, 0.25, 0.0]);
    }

    #[test]
    fn tells_an_interrupt_from_a_failure() {
        let mut parser = Parser::default();
        let line = r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#;

        let interrupted = outcome(&mut parser, line, true).map(|outcome| outcome.status);
        let failed = outcome(&mut parser, line, false).map(|outcome| outcome.status);

        assert_eq!(interrupted, Some(TurnStatus::Interrupted));
        assert_eq!(
            failed,
            Some(TurnStatus::Failed(TurnFailure {
                kind: FailureKind::Other,
                message: "error_during_execution".into(),
            }))
        );
    }

    #[test]
    fn recognizes_a_session_that_no_longer_exists() {
        let line = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"startup_failure_reason":"resume_target_not_found"}"#;

        let status = outcome(&mut Parser::default(), line, false).map(|outcome| outcome.status);

        assert!(matches!(
            status,
            Some(TurnStatus::Failed(TurnFailure {
                kind: FailureKind::SessionLost,
                ..
            }))
        ));
    }

    #[test]
    fn an_unreadable_result_still_ends_the_turn() {
        let line = r#"{"type":"result","subtype":7}"#;

        let status = outcome(&mut Parser::default(), line, false).map(|outcome| outcome.status);

        assert!(matches!(status, Some(TurnStatus::Failed(_))));
    }
}
