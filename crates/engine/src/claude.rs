//! Claude Code, one process per conversation.
//!
//! The process stays alive between turns, so only the first turn pays for its start. An interrupt
//! goes through the protocol and leaves the process, and the conversation, ready for the next turn.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use serde::{Deserialize, Serialize, de::IgnoredAny};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    Action, CONTEXT_CEILING, Conversation, Decision, EngineError, EngineEvent, FailureKind,
    InterruptHandle, Launch, LineChanges, OfferedTool, QuotaWindow, TokenUsage, ToolCall,
    ToolReply, TurnFailure, TurnOutcome, TurnStatus,
    conversation::InterruptTarget,
    event::fingerprint,
    lines::{LineWriter, encode},
    mcp::{self, SERVER},
    process::CliProcess,
};

/// The tool of Claude Code that finds the ones it was not told of.
const TOOL_SEARCH: &str = "ToolSearch";
/// The lengths of the windows of a subscription, in minutes.
const FIVE_HOURS: u64 = 5 * 60;
const SEVEN_DAYS: u64 = 7 * 24 * 60;

#[derive(Debug, Clone)]
pub struct ClaudeOptions {
    pub launch: Launch,
    pub model: String,
    pub system_prompt: String,
    /// Added to the system prompt of a new process. It grows while the team works, so one already
    /// running keeps what it started with.
    pub memory: String,
    /// Whose memory that is. A process told one person's serves no other's turn.
    pub whose: String,
    /// The session is never written to disk, so it lasts only as long as the process.
    pub ephemeral: bool,
    /// Built-in tools the model may use. Empty means none.
    pub tools: Vec<String>,
    /// Tools of our own, which the process asks us to use. They cost nothing when there are none.
    pub offered: Arc<[OfferedTool]>,
    /// Folders besides the working one whose files may be read.
    pub read_also: Vec<PathBuf>,
    pub session_id: Uuid,
    /// Whether `session_id` already exists on disk and must be continued.
    pub resume: bool,
    /// What it adds to a resumed session goes to a copy of it, and the session stays as it was.
    pub fork: bool,
    /// How hard it thinks, by the name of a level of its model. Absent, the tool chooses. A live
    /// process is told of a change and is not started again.
    pub effort: Option<String>,
    /// Whether it is told of the rare tools only when it looks for them.
    pub search_tools: bool,
}

impl ClaudeOptions {
    /// Whether a process started with `other` can serve these options.
    ///
    /// `resume` is left out on purpose, as a live process already holds its session, and so is
    /// `memory`, which is not worth a restart.
    pub(crate) fn same_process(&self, other: &Self) -> bool {
        self.session_id == other.session_id
            && self.launch == other.launch
            && self.model == other.model
            && self.system_prompt == other.system_prompt
            && self.whose == other.whose
            && self.tools == other.tools
            && self.offered == other.offered
            // One started before its folder of files was known serves any: reading there is
            // then asked for, and allowed.
            && (other.read_also.is_empty() || self.read_also == other.read_also)
    }
}

mod ask;
mod limits;
mod models;

pub use limits::account_limits;
pub use models::account_models;

/// A conversation held by a live Claude Code process.
#[derive(Debug)]
pub struct ClaudeConversation {
    options: ClaudeOptions,
    /// The process is to be told how hard to think before the next prompt.
    rethink: bool,
    /// What the next prompt comes with.
    picture: Option<String>,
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
        for name in [
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
            // Nothing a turn starts may go on after it.
            "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS",
        ] {
            launch.env.push((name.into(), "1".into()));
        }
        // The tool makes room for itself from here on, even on a model that holds more: what is
        // behind is paid for at every turn. One too old to know the setting ignores it.
        let ceiling = CONTEXT_CEILING.to_string();
        launch
            .env
            .push(("CLAUDE_CODE_AUTO_COMPACT_WINDOW".into(), ceiling.into()));
        launch.harden();
        // One of our tools may be a request to a teammate, which takes as long as their answer
        // does. The tool would give up on a silent one after a few minutes.
        for (name, value) in [
            ("MCP_TOOL_TIMEOUT", "86400000"),
            ("CLAUDE_CODE_SDK_MCP_TOOL_IDLE_TIMEOUT", "0"),
            ("CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT", "0"),
        ] {
            launch.env.push((name.into(), value.into()));
        }
        let session_id = options.session_id.to_string();
        let mut tools = options.tools.clone();
        if options.search_tools {
            tools.push(TOOL_SEARCH.to_owned());
        }
        let tools = tools.join(",");
        // Left alone, the tool runs what it takes for harmless without asking: `cat` of any file
        // on the machine among it. Asked for by name, every use comes here.
        let mut permissions = json!({"ask": options.tools});
        // Ours are judged when their use is asked of us, so the tool does not ask before.
        // Looking for one changes nothing, and is not asked about either.
        let allowed: Vec<_> = (!options.offered.is_empty())
            .then(|| format!("mcp__{SERVER}"))
            .into_iter()
            .chain(options.search_tools.then(|| TOOL_SEARCH.to_owned()))
            .collect();
        if !allowed.is_empty() {
            permissions["allow"] = json!(allowed);
        }
        let settings = json!({"permissions": permissions}).to_string();
        let session_flag = if options.resume {
            "--resume"
        } else {
            "--session-id"
        };
        let system_prompt = format!("{}{}", options.system_prompt, options.memory);
        let args = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            // Tells when a message said during a turn was taken in.
            "--replay-user-messages",
            "--strict-mcp-config",
            // The browser of the person is never offered, even when their own setup turns it on.
            "--no-chrome",
            "--setting-sources",
            "",
            "--tools",
            &tools,
            "--settings",
            &settings,
            "--permission-prompt-tool",
            "stdio",
            "--permission-mode",
            "default",
            "--model",
            &options.model,
            "--system-prompt",
            &system_prompt,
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
        if options.ephemeral {
            args.push("--no-session-persistence");
        }
        if options.fork {
            args.push("--fork-session");
        }
        if let Some(effort) = &options.effort {
            args.extend(["--effort", effort]);
        }
        let process = CliProcess::spawn(&launch, &args)?;
        if !options.offered.is_empty() {
            let request = ControlRequest {
                subtype: "initialize",
                sdk_mcp_servers: Some([SERVER]),
                settings: None,
            };
            let line = encode(&ControlLine::new("initialize".to_owned(), request))?;
            // Nothing was written yet, so there is room.
            if !process.stdin.try_send(line) {
                tracing::warn!("could not offer our tools to Claude Code");
            }
        }
        let parser = Parser {
            offered: Arc::clone(&options.offered),
            search_tools: options.search_tools,
            ..Parser::default()
        };
        Ok(Self {
            options,
            rethink: false,
            picture: None,
            process,
            turn: Arc::default(),
            parser,
        })
    }

    pub(crate) fn think(&mut self, effort: Option<String>) {
        if self.options.effort != effort {
            self.options.effort = effort;
            self.rethink = true;
        }
    }

    #[must_use]
    pub fn options(&self) -> &ClaudeOptions {
        &self.options
    }

    /// Whether the process is alive and waiting for a turn.
    pub fn is_ready(&mut self) -> bool {
        !self.turn.active.load(Ordering::Acquire)
            && self.parser.said.is_empty()
            && self.process.is_running()
    }

    /// Lets the process finish by itself, killing it if it takes too long.
    pub async fn shutdown(mut self) {
        self.process.shutdown().await;
    }
}

impl Conversation for ClaudeConversation {
    fn show(&mut self, picture: String) {
        self.picture = Some(picture);
    }

    async fn send(&mut self, prompt: &str) -> Result<(), EngineError> {
        if self.turn.active.load(Ordering::Acquire) {
            return Err(EngineError::TurnInProgress);
        }
        let picture = self.picture.take();
        let line = encode(&UserLine::new(prompt, None).showing(picture.as_deref()))?;
        if std::mem::take(&mut self.rethink) {
            let request = ControlRequest {
                subtype: "apply_flag_settings",
                sdk_mcp_servers: None,
                settings: Some(json!({"effortLevel": self.options.effort})),
            };
            let change = encode(&ControlLine::new("effort".to_owned(), request))?;
            self.process.stdin.send(change).await?;
        }
        self.turn.interrupted.store(false, Ordering::Release);
        self.parser.asked.clear();
        self.parser.called.clear();
        self.parser.held.clear();
        self.parser.tools.clear();
        self.process.stdin.send(line).await?;
        // Only now, so an interrupt can never be written ahead of the prompt it should stop.
        self.turn.active.store(true, Ordering::Release);
        Ok(())
    }

    /// A line written while no tool is in use may find the last answer of the turn already on its
    /// way, and then the tool would answer it by itself in a turn nobody asked for. So it waits
    /// for the next use of a tool, after which the model is sure to be asked again.
    async fn steer(&mut self, id: &str, text: &str) -> Result<(), EngineError> {
        if !self.turn.active.load(Ordering::Acquire) {
            return Ok(());
        }
        let uuid = Uuid::new_v4().to_string();
        let line = encode(&UserLine::new(text, Some(&uuid)))?;
        self.parser.held.push_back(Said {
            uuid,
            id: id.to_owned(),
            line,
        });
        self.say_held();
        Ok(())
    }

    async fn next_event(&mut self) -> Result<EngineEvent, EngineError> {
        if !self.turn.active.load(Ordering::Acquire) {
            return Err(EngineError::NoActiveTurn);
        }
        loop {
            // One line may hold several uses of tools.
            if let Some(event) = self.parser.events.pop_front() {
                if matches!(event, EngineEvent::Done(_)) {
                    self.turn.active.store(false, Ordering::Release);
                }
                return Ok(event);
            }
            let Some(line) = self.process.stdout.next_line().await? else {
                return Err(EngineError::Exited(self.process.exit_info().await));
            };
            let interrupted = self.turn.interrupted.load(Ordering::Acquire);
            // Only queued, so that cancelling this wait never leaves a request unanswered.
            if let Some(answer) = self.parser.apply(line, interrupted)
                && !self.process.stdin.try_send(answer)
            {
                tracing::warn!("could not answer a request from Claude Code");
            }
            self.say_held();
        }
    }

    async fn answer(&mut self, request: &str, decision: Decision) -> Result<(), EngineError> {
        let Some(input) = self.parser.asked.remove(request) else {
            return Ok(());
        };
        let response = match decision {
            Decision::Allow => json!({"behavior": "allow", "updatedInput": input}),
            Decision::Deny(message) => json!({"behavior": "deny", "message": message}),
        };
        let line = encode(&control_response(request, &response))?;
        self.process.stdin.send(line).await
    }

    async fn reply(&mut self, request: &str, reply: ToolReply) -> Result<(), EngineError> {
        let Some(id) = self.parser.called.remove(request) else {
            return Ok(());
        };
        let result = mcp::result(reply);
        let line = encode(&mcp_response(request, &json!({"id": id, "result": result})))?;
        self.process.stdin.send(line).await
    }

    fn interrupt_handle(&self) -> InterruptHandle {
        InterruptHandle(InterruptTarget::Claude(ClaudeInterrupt {
            stdin: self.process.stdin.clone(),
            turn: Arc::clone(&self.turn),
        }))
    }
}

impl ClaudeConversation {
    /// Writes what was said meanwhile, once a tool is in use. Only queued, like the answers.
    fn say_held(&mut self) {
        while !self.parser.tools.is_empty()
            && let Some(Said { uuid, id, line }) = self.parser.held.pop_front()
        {
            if self.process.stdin.try_send(line) {
                self.parser.said.insert(uuid, id);
            } else {
                tracing::warn!("could not say something to Claude Code");
            }
        }
    }
}

/// Something said during a turn, not written to the process yet.
#[derive(Debug)]
struct Said {
    /// What the process knows the line by.
    uuid: String,
    /// What the caller knows it by.
    id: String,
    line: Vec<u8>,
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
        let request = ControlRequest {
            subtype: "interrupt",
            sdk_mcp_servers: None,
            settings: None,
        };
        let line = encode(&ControlLine::new(format!("interrupt-{number}"), request))?;
        self.stdin.send(line).await?;
        Ok(true)
    }
}

#[derive(Serialize)]
struct UserLine<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    /// Comes back when the line is taken in.
    #[serde(skip_serializing_if = "Option::is_none")]
    uuid: Option<&'a str>,
    message: UserMessage<'a>,
}

#[derive(Serialize)]
struct UserMessage<'a> {
    role: &'static str,
    content: Vec<Part<'a>>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Part<'a> {
    Text { text: Cow<'a, str> },
    Image { source: ImageSource<'a> },
}

#[derive(Serialize)]
struct ImageSource<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    media_type: &'static str,
    data: &'a str,
}

impl<'a> UserLine<'a> {
    fn new(text: &'a str, uuid: Option<&'a str>) -> Self {
        let text = only_words(text);
        Self {
            kind: "user",
            uuid,
            message: UserMessage {
                role: "user",
                content: vec![Part::Text { text }],
            },
        }
    }

    /// With a JPEG in base64 after the words.
    fn showing(mut self, picture: Option<&'a str>) -> Self {
        let image = picture.map(|data| Part::Image {
            source: ImageSource {
                kind: "base64",
                media_type: "image/jpeg",
                data,
            },
        });
        self.message.content.extend(image);
        self
    }
}

/// Shows nothing, and joins no words.
const APART: char = '\u{2060}';

/// The tool reads any file named after an `@` and hands it to the model, without asking anyone,
/// and takes a message that begins with a `/` for a command of its own, such as the one that
/// forgets the conversation. The text may come from another agent. A character that shows nothing
/// keeps them apart.
fn only_words(text: &str) -> Cow<'_, str> {
    let command = text.starts_with('/');
    if !command && !text.contains('@') {
        return Cow::Borrowed(text);
    }
    let mut kept = String::with_capacity(text.len() + 16);
    if command {
        kept.push(APART);
    }
    let mut before = None;
    for c in text.chars() {
        kept.push(c);
        // An e-mail address is not a path.
        if c == '@' && !before.is_some_and(|before: char| before.is_ascii_alphanumeric()) {
            kept.push(APART);
        }
        before = Some(c);
    }
    Cow::Owned(kept)
}

#[derive(Serialize)]
struct ControlLine {
    #[serde(rename = "type")]
    kind: &'static str,
    request_id: String,
    request: ControlRequest,
}

impl ControlLine {
    fn new(request_id: String, request: ControlRequest) -> Self {
        Self {
            kind: "control_request",
            request_id,
            request,
        }
    }
}

#[derive(Serialize)]
struct ControlRequest {
    subtype: &'static str,
    /// The servers we answer for ourselves.
    #[serde(rename = "sdkMcpServers", skip_serializing_if = "Option::is_none")]
    sdk_mcp_servers: Option<[&'static str; 1]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    settings: Option<Value>,
}

/// The answer to a request of the process.
fn control_response(request_id: &str, response: &Value) -> Value {
    json!({
        "type": "control_response",
        "response": {"subtype": "success", "request_id": request_id, "response": response},
    })
}

/// The answer to a message for our server, which carries the reply of the protocol of tools.
fn mcp_response(request_id: &str, reply: &Value) -> Value {
    let mut reply = reply.clone();
    reply["jsonrpc"] = "2.0".into();
    control_response(request_id, &json!({"mcp_response": reply}))
}

/// Turns output lines into events. Unknown lines are skipped, so a newer CLI does not break it.
#[derive(Debug, Default)]
struct Parser {
    /// What this process has cost so far. The CLI only reports the running total.
    spent_usd: f64,
    /// See [`ClaudeOptions::search_tools`].
    search_tools: bool,
    /// Uses of the tool that looks for tools, which are not shown.
    hidden: HashSet<String>,
    /// Error code of the last assistant message, which the final result does not repeat.
    failure: Option<String>,
    /// How big the conversation was at the last answer of the turn.
    context: u64,
    events: VecDeque<EngineEvent>,
    /// What each request still waiting wants to give its tool, sent back when allowed.
    asked: HashMap<String, Value>,
    offered: Arc<[OfferedTool]>,
    /// Uses of our tools still waiting, with the id each must be answered with.
    called: HashMap<String, Value>,
    /// Uses of tools of the turn still running.
    tools: HashSet<String>,
    held: VecDeque<Said>,
    /// The id of each line written and not yet taken in, by the uuid of the line. A process
    /// that keeps one after its turn answers it by itself, so it serves no other turn.
    said: HashMap<String, String>,
}

impl Parser {
    /// Takes in one line. Returns what is answered at once to it.
    fn apply(&mut self, line: &[u8], interrupted: bool) -> Option<Vec<u8>> {
        let kind = parse::<LineKind>(line)?.kind;
        match kind.as_str() {
            "stream_event" => self.events.extend(parse::<StreamLine>(line)?.into_event()),
            "assistant" => {
                let message = parse::<AssistantLine>(line)?;
                if message.error.is_some() {
                    self.failure = message.error;
                }
                // What a subagent does is its own.
                if message.parent_tool_use_id.is_none() {
                    let message = message.message.unwrap_or_default();
                    if let Some(usage) = message.usage {
                        self.context = usage.context();
                    }
                    for block in message.content {
                        if let Block::ToolUse { id, name, input } = block {
                            if name == TOOL_SEARCH {
                                self.hidden.insert(id);
                                continue;
                            }
                            self.tools.insert(id.clone());
                            let call = tool_call(id, name, input, None);
                            self.events.push_back(EngineEvent::StepStarted(call));
                        }
                    }
                }
            }
            "user" => self.tool_results(parse(line)?),
            "control_request" => return self.control(parse(line)?),
            "system" => {
                let status = parse::<SystemLine>(line)?.status;
                if status.as_deref() == Some("compacting") {
                    self.events.push_back(EngineEvent::Summarizing);
                }
            }
            "rate_limit_event" => self.events.extend(parse::<QuotaLine>(line)?.into_event()),
            "result" => {
                // A result always ends the turn, even one that cannot be read.
                let result = parse(line).unwrap_or_else(ResultLine::unreadable);
                let outcome = self.finish(result, interrupted);
                self.events.push_back(EngineEvent::Done(outcome));
            }
            _ => {}
        }
        None
    }

    fn tool_results(&mut self, line: UserResultLine) {
        if line.parent_tool_use_id.is_some() {
            return;
        }
        if line.is_replay
            && let Some(id) = line.uuid.and_then(|uuid| self.said.remove(&uuid))
        {
            self.events.push_back(EngineEvent::Steered { id });
        }
        let changes = line.tool_use_result.as_ref().and_then(changes_of);
        let Value::Array(content) = line.message.content else {
            return;
        };
        for block in content {
            let Ok(Block::ToolResult {
                tool_use_id,
                is_error,
                content,
            }) = serde_json::from_value(block)
            else {
                continue;
            };
            if self.hidden.remove(&tool_use_id) {
                continue;
            }
            let ok = !is_error.unwrap_or_default();
            self.tools.remove(&tool_use_id);
            self.events.push_back(EngineEvent::StepEnded {
                id: tool_use_id,
                ok,
                changes: changes.filter(|_| ok),
                // Nothing told is not the same thing told.
                result: (!content.is_null()).then(|| fingerprint(&content.to_string())),
                text: words_of(&content),
            });
        }
    }

    /// Permission is asked for, and our tools are used. Anything else is answered at once, never
    /// left waiting.
    fn control(&mut self, line: ControlInput) -> Option<Vec<u8>> {
        let ControlInput {
            request_id,
            request,
        } = line;
        if request.subtype == "mcp_message"
            && request.server_name.as_deref() == Some(SERVER)
            && let Some(message) = request.message
        {
            return self.serve(request_id, message);
        }
        if request.subtype == "can_use_tool"
            && let (Some(name), Some(input), Some(id)) =
                (request.tool_name, request.input, request.tool_use_id)
        {
            self.asked.insert(request_id.clone(), input.clone());
            self.events.push_back(EngineEvent::Permission {
                call: tool_call(id, name, input, request.description),
                request: request_id,
            });
            return None;
        }
        encode(&json!({
            "type": "control_response",
            "response": {
                "subtype": "error",
                "request_id": request_id,
                "error": "not supported by this client",
            },
        }))
        .ok()
    }

    /// Our side of the protocol of tools. A use of one waits for [`Conversation::reply`].
    fn serve(&mut self, request_id: String, message: McpMessage) -> Option<Vec<u8>> {
        let McpMessage { id, method, params } = message;
        let loaded = |tool: &OfferedTool, told: &mut Value| {
            if self.search_tools && !tool.rare {
                told["_meta"] = json!({"anthropic/alwaysLoad": true});
            }
        };
        let Some(result) = mcp::answer(&method, &params, &self.offered, loaded) else {
            let name = params["name"].as_str().unwrap_or_default().to_owned();
            let used = params["_meta"]["claudecode/toolUseId"].as_str();
            let used = used.unwrap_or(&request_id).to_owned();
            let call = tool_call(used, name, params["arguments"].clone(), None);
            self.called.insert(request_id.clone(), id);
            self.events.push_back(EngineEvent::ToolRequest {
                request: request_id,
                call,
            });
            return None;
        };
        // A notice has no id, and takes any answer.
        let id = if id.is_null() { json!(0) } else { id };
        encode(&mcp_response(
            &request_id,
            &json!({"id": id, "result": result}),
        ))
        .ok()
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
            context: std::mem::take(&mut self.context),
            window: window_of(&result.model_usage),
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
    #[serde(default)]
    message: Option<AssistantMessage>,
    #[serde(default)]
    parent_tool_use_id: Option<IgnoredAny>,
}

#[derive(Deserialize, Default)]
struct AssistantMessage {
    #[serde(default)]
    content: Vec<Block>,
    #[serde(default)]
    usage: Option<ClaudeUsage>,
}

/// The parts of a message that tell of tools.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    ToolUse {
        id: String,
        name: String,
        #[serde(default)]
        input: Value,
    },
    ToolResult {
        tool_use_id: String,
        #[serde(default)]
        is_error: Option<bool>,
        #[serde(default)]
        content: Value,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct UserResultLine {
    message: UserResultMessage,
    #[serde(default)]
    uuid: Option<String>,
    /// A line of ours given back.
    #[serde(default, rename = "isReplay")]
    is_replay: bool,
    #[serde(default)]
    parent_tool_use_id: Option<IgnoredAny>,
    /// Its shape depends on the tool.
    #[serde(default)]
    tool_use_result: Option<Value>,
}

#[derive(Deserialize)]
struct UserResultMessage {
    content: Value,
}

#[derive(Deserialize)]
struct ControlInput {
    request_id: String,
    request: AskedTool,
}

#[derive(Deserialize)]
struct AskedTool {
    subtype: String,
    #[serde(default)]
    tool_name: Option<String>,
    #[serde(default)]
    input: Option<Value>,
    #[serde(default)]
    tool_use_id: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    server_name: Option<String>,
    #[serde(default)]
    message: Option<McpMessage>,
}

#[derive(Deserialize)]
struct McpMessage {
    #[serde(default)]
    id: Value,
    method: String,
    #[serde(default)]
    params: Value,
}

fn tool_call(id: String, tool: String, mut input: Value, reason: Option<String>) -> ToolCall {
    // Words about the use, not part of it. The model writes them anew each time.
    let described = match input.as_object_mut() {
        Some(fields) if tool == "Bash" => fields.remove("description"),
        _ => None,
    };
    let reason = reason.or_else(|| Some(described?.as_str()?.to_owned()));
    // The tool names ours after the server they come from.
    let tool = match tool
        .strip_prefix("mcp__")
        .and_then(|rest| rest.strip_prefix(SERVER))
        .and_then(|rest| rest.strip_prefix("__"))
    {
        Some(name) => name.to_owned(),
        None => tool,
    };
    let action = action(&tool, &input);
    ToolCall {
        id,
        tool,
        input,
        action,
        reason,
    }
}

/// A tool used in a way not known here is [`Action::Other`], which is never taken for harmless.
fn action(tool: &str, input: &Value) -> Action {
    let text = |name: &str| input.get(name).and_then(Value::as_str).map(str::to_owned);
    let known = match tool {
        "Read" => text("file_path").map(|path| Action::Read { path }),
        "Edit" | "Write" => text("file_path").map(|path| Action::Write { paths: vec![path] }),
        "Glob" | "Grep" => Some(Action::Search {
            path: text("path").unwrap_or_else(|| ".".to_owned()),
            pattern: text(if tool == "Glob" { "pattern" } else { "glob" }),
        }),
        "Bash" => text("command").map(|command| Action::Command {
            command,
            cwd: None,
            escalated: input.get("dangerouslyDisableSandbox") == Some(&Value::Bool(true)),
        }),
        "WebFetch" => text("url").map(|url| Action::Fetch { url }),
        "WebSearch" => text("query").map(|query| Action::WebSearch { query }),
        _ => None,
    };
    known.unwrap_or(Action::Other)
}

/// The words of what a tool gave back: a text, or the text parts of a list.
fn words_of(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) => {
            let words: Vec<&str> = parts
                .iter()
                .filter_map(|part| part["text"].as_str())
                .collect();
            (!words.is_empty()).then(|| words.join("\n"))
        }
        _ => None,
    }
}

/// Lines added and removed by an edit, or by a file written anew.
fn changes_of(result: &Value) -> Option<LineChanges> {
    let hunks = result.get("structuredPatch")?.as_array()?;
    let mut changes = LineChanges::default();
    for hunk in hunks {
        let lines = hunk.get("lines").and_then(Value::as_array);
        changes.count(lines.into_iter().flatten().filter_map(Value::as_str));
    }
    if result.get("type").and_then(Value::as_str) == Some("create") {
        let content = result.get("content").and_then(Value::as_str);
        let lines = content.map_or(0, |content| content.lines().count());
        changes.added = u32::try_from(lines).unwrap_or(u32::MAX);
    }
    Some(changes)
}

#[derive(Deserialize)]
struct SystemLine {
    /// `compacting` while the conversation is summarized.
    #[serde(default)]
    status: Option<String>,
}

#[derive(Deserialize)]
struct QuotaLine {
    rate_limit_info: QuotaInfo,
}

#[derive(Deserialize)]
struct QuotaInfo {
    /// `rejected` when the limit kept the request from going.
    #[serde(default)]
    status: Option<String>,
    /// When what rejected it comes back.
    #[serde(default, rename = "resetsAt")]
    resets_at: Option<u64>,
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
        let info = self.rate_limit_info;
        let windows = info.windows;
        let mut windows: Vec<_> = [
            (FIVE_HOURS, windows.five_hour),
            (SEVEN_DAYS, windows.seven_day),
        ]
        .into_iter()
        .filter_map(|(minutes, window)| {
            let window = window?;
            Some(QuotaWindow {
                name: None,
                minutes: Some(minutes),
                used_percent: Some(window.utilization * 100.0),
                resets_at: window.resets_at,
            })
        })
        .collect();
        // Some limits have no window of their own here: the one that rejected is told apart.
        let exhausted = windows
            .iter()
            .any(|window| window.used_percent >= Some(100.0));
        if info.status.as_deref() == Some("rejected") && !exhausted {
            windows.push(QuotaWindow {
                name: None,
                minutes: None,
                used_percent: Some(100.0),
                resets_at: info.resets_at,
            });
        }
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
    #[serde(rename = "modelUsage")]
    model_usage: HashMap<String, ModelUsage>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ModelUsage {
    context_window: u64,
}

/// The room of the model that answered, up to where the tool is told to summarize.
fn window_of(models: &HashMap<String, ModelUsage>) -> u64 {
    let widest = models.values().map(|model| model.context_window).max();
    widest.unwrap_or_default().min(CONTEXT_CEILING.into())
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

impl ClaudeUsage {
    /// Everything the next answer reads of what this one saw and said.
    fn context(&self) -> u64 {
        self.input_tokens
            + self.cache_creation_input_tokens
            + self.cache_read_input_tokens
            + self.output_tokens
    }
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

    /// The event a line brings, when it brings one.
    fn event(parser: &mut Parser, line: &str, interrupted: bool) -> Option<EngineEvent> {
        parser.apply(line.as_bytes(), interrupted);
        parser.events.pop_front()
    }

    fn outcome(parser: &mut Parser, line: &str, interrupted: bool) -> Option<TurnOutcome> {
        match event(parser, line, interrupted) {
            Some(EngineEvent::Done(outcome)) => Some(outcome),
            _ => None,
        }
    }

    #[test]
    fn reads_text_but_not_subagent_text() {
        let mut parser = Parser::default();
        let own = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Oi"}},"parent_tool_use_id":null}"#;
        let nested = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Oi"}},"parent_tool_use_id":"toolu_1"}"#;

        assert_eq!(
            event(&mut parser, own, false),
            Some(EngineEvent::Text("Oi".into()))
        );
        assert_eq!(event(&mut parser, nested, false), None);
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
            assert_eq!(event(&mut parser, line, false), None, "{line}");
        }
    }

    #[test]
    fn a_rejection_without_a_window_of_its_own_is_full() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1700000000,"rateLimitType":"seven_day_opus","unifiedWindows":{}}}"#;

        assert_eq!(
            event(&mut Parser::default(), line, false),
            Some(EngineEvent::Quota(vec![QuotaWindow {
                name: None,
                minutes: None,
                used_percent: Some(100.0),
                resets_at: Some(1_700_000_000),
            }]))
        );
    }

    #[test]
    fn reports_quota_windows() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"five_hour":{"utilization":0.25,"resetsAt":1700000000,"status":"allowed"}}}}"#;

        assert_eq!(
            event(&mut Parser::default(), line, false),
            Some(EngineEvent::Quota(vec![QuotaWindow {
                name: None,
                minutes: Some(300),
                used_percent: Some(25.0),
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
    fn asks_about_a_tool_and_keeps_only_what_it_does() -> Result<(), String> {
        let mut parser = Parser::default();
        let line = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"timeout":5,"command":"npm test","description":"Run tests"},"tool_use_id":"t1"}}"#;

        let asked = event(&mut parser, line, false);

        let Some(EngineEvent::Permission { request, call }) = asked else {
            return Err(format!("{asked:?}"));
        };
        assert_eq!((request.as_str(), call.id.as_str()), ("r1", "t1"));
        assert_eq!(
            call.input.to_string(),
            r#"{"command":"npm test","timeout":5}"#
        );
        assert_eq!(call.reason.as_deref(), Some("Run tests"));
        assert!(parser.asked["r1"].get("description").is_some());
        Ok(())
    }

    #[test]
    fn refuses_at_once_what_it_cannot_serve() {
        let line = br#"{"type":"control_request","request_id":"r2","request":{"subtype":"hook_callback"}}"#;

        let refusal = Parser::default().apply(line, false);

        let refusal = refusal.map(|line| String::from_utf8_lossy(&line).into_owned());
        assert!(refusal.is_some_and(|line| line.contains(r#""subtype":"error""#)));
    }

    #[test]
    fn tells_each_step_with_the_lines_it_changed() -> Result<(), String> {
        let mut parser = Parser::default();
        let used = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"a"},{"type":"tool_use","id":"t1","name":"Edit","input":{"file_path":"a.txt"}},{"type":"tool_use","id":"t2","name":"Novelty","input":{}}]}}"#;
        let ended = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1"}]},"tool_use_result":{"structuredPatch":[{"lines":[" same","-old","+new","+more"]}]}}"#;
        parser.apply(used.as_bytes(), false);
        parser.apply(ended.as_bytes(), false);

        let told: Vec<_> = parser.events.drain(..).collect();

        let [
            EngineEvent::StepStarted(edit),
            EngineEvent::StepStarted(unknown),
            EngineEvent::StepEnded {
                id, ok, changes, ..
            },
        ] = &told[..]
        else {
            return Err(format!("{told:?}"));
        };
        assert_eq!(
            edit.action,
            Action::Write {
                paths: vec!["a.txt".into()]
            }
        );
        assert_eq!(unknown.action, Action::Other);
        assert_eq!((id.as_str(), *ok), ("t1", true));
        assert_eq!(
            *changes,
            Some(LineChanges {
                added: 2,
                removed: 1
            })
        );
        Ok(())
    }

    #[test]
    fn knows_when_a_line_said_during_a_turn_was_taken_in() {
        let mut parser = Parser::default();
        parser.said.insert("u1".into(), "m1".into());
        let replay = |uuid: &str| {
            format!(
                r#"{{"type":"user","uuid":"{uuid}","isReplay":true,"message":{{"content":[{{"type":"text","text":"a"}}]}}}}"#
            )
        };

        // The prompt of the turn comes back too, and is not of interest.
        assert_eq!(event(&mut parser, &replay("u0"), false), None);
        assert_eq!(
            event(&mut parser, &replay("u1"), false),
            Some(EngineEvent::Steered { id: "m1".into() })
        );
        assert!(parser.said.is_empty());
    }

    #[test]
    fn no_path_in_a_message_is_attached_nor_command_obeyed() {
        assert_eq!(
            only_words("veja @/etc/passwd e (@~/x), de ana@casa.com"),
            "veja @\u{2060}/etc/passwd e (@\u{2060}~/x), de ana@casa.com"
        );
        assert_eq!(only_words("/clear"), "\u{2060}/clear");
        assert!(matches!(only_words("oi, 1/2"), Cow::Borrowed(_)));
    }

    #[test]
    fn with_a_search_only_the_tools_of_every_day_are_told_up_front() {
        let tool = |name: &str| OfferedTool::new(name, "It does.", &[], &[]);
        let mut parser = Parser {
            offered: Arc::new([tool("daily"), tool("seldom").rare()]),
            search_tools: true,
            ..Parser::default()
        };
        let listed = r#"{"type":"control_request","request_id":"a","request":{"subtype":"mcp_message","server_name":"team","message":{"jsonrpc":"2.0","id":1,"method":"tools/list"}}}"#;
        let looked = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_1","name":"ToolSearch","input":{}}]}}"#;
        let found = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_1"}]}}"#;

        let listed = parser.apply(listed.as_bytes(), false);
        parser.apply(looked.as_bytes(), false);
        parser.apply(found.as_bytes(), false);

        let listed = String::from_utf8_lossy(&listed.unwrap_or_default()).into_owned();
        assert_eq!(
            listed.matches("anthropic/alwaysLoad").count(),
            1,
            "{listed}"
        );
        assert_eq!(parser.events.pop_front(), None);
    }

    #[test]
    fn serves_our_tools_over_the_control_protocol() -> Result<(), String> {
        let mut parser = Parser {
            offered: Arc::new([OfferedTool {
                name: "echo".to_owned(),
                description: "Says it back.".to_owned(),
                input_schema: json!({"type": "object"}),
                rare: false,
            }]),
            ..Parser::default()
        };
        let mut say = |request_id: &str, message: &str| {
            let line = format!(
                r#"{{"type":"control_request","request_id":"{request_id}","request":{{"subtype":"mcp_message","server_name":"team","message":{message}}}}}"#
            );
            let answer = parser.apply(line.as_bytes(), false);
            let answer = answer.map(|line| String::from_utf8_lossy(&line).into_owned());
            (answer, parser.events.pop_front())
        };

        let (hello, _) = say(
            "a",
            r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#,
        );
        let (noted, _) = say(
            "b",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        );
        let (listed, _) = say("c", r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        let (none, used) = say(
            "d",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"echo","arguments":{"q":1},"_meta":{"claudecode/toolUseId":"toolu_1"}}}"#,
        );

        assert!(hello.is_some_and(|line| line.contains(r#""protocolVersion":"2025-11-25""#)));
        assert!(noted.is_some_and(|line| line.contains(r#""request_id":"b""#)));
        assert!(listed.is_some_and(|line| line.contains(r#""name":"echo""#)));
        assert_eq!(none, None);
        let Some(EngineEvent::ToolRequest { request, call }) = used else {
            return Err(format!("{used:?}"));
        };
        assert_eq!((request.as_str(), call.id.as_str()), ("d", "toolu_1"));
        assert_eq!(
            (call.tool.as_str(), call.input.to_string().as_str()),
            ("echo", r#"{"q":1}"#)
        );
        assert_eq!(parser.called.get("d"), Some(&json!(2)));
        Ok(())
    }

    #[test]
    fn our_tools_go_by_the_name_they_were_offered_by() {
        let call = tool_call(
            "t".into(),
            "mcp__team__notion_search".into(),
            json!({}),
            None,
        );

        assert_eq!(call.tool, "notion_search");
        assert_eq!(call.action, Action::Other);
    }

    #[test]
    fn an_unreadable_result_still_ends_the_turn() {
        let line = r#"{"type":"result","subtype":7}"#;

        let status = outcome(&mut Parser::default(), line, false).map(|outcome| outcome.status);

        assert!(matches!(status, Some(TurnStatus::Failed(_))));
    }
}
