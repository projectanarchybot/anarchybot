//! The other tools, by the Agent Client Protocol: one process per conversation, JSON-RPC over
//! its pipes. What a tool can do is what it said when greeted, never supposed.
//!
//! Every use of a tool it asks about waits for our yes, and so does every file and command it
//! asks us for. A change it made with no request is told as [`EngineEvent::Unasked`].

mod bridge;
mod calls;
mod client;
mod wire;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    mem::take,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json, value::RawValue};
use tokio::{sync::mpsc, task::JoinHandle, time::timeout};
use tokio_util::sync::{CancellationToken, DropGuard};

use self::{
    calls::Call,
    wire::{CallFields, CreateTerminal, News, PermissionOption, ReadFile, WriteFile},
};
use crate::{
    Action, Conversation, Decision, EngineError, EngineEvent, ExitInfo, FailureKind,
    InterruptHandle, Launch, OfferedTool, TokenUsage, ToolCall, ToolReply, TurnFailure,
    TurnOutcome, TurnStatus,
    conversation::InterruptTarget,
    lines::{LineWriter, encode},
    mcp::{self, SERVER},
    pool::{Kept, PoolLimits, Waiting},
    process::CliProcess,
    rpc::{
        self, Answer, BAD_PARAMS, FAILED, Incoming, Notification, PARSE_ERROR, Request, RpcError,
        UNKNOWN_METHOD,
    },
};

pub use bridge::{BRIDGE_COMMAND, tools_bridge};
pub use wire::{AUTH_REQUIRED, AuthMethod};

/// Starting a tool, and opening a conversation in it, may take a while: it may fetch its models.
const SETUP_TIMEOUT: Duration = Duration::from_secs(60);
/// What of the tool waits to be read.
const NOTES: usize = 1024;
/// The modes of a tool in which it changes nothing.
const READING_MODES: [&str; 5] = ["plan", "read-only", "readonly", "read_only", "chat"];
/// The modes in which a tool asks before it acts.
const ASKING_MODES: [&str; 4] = ["ask", "approve", "manual", "default"];

/// How a tool is started and what a conversation in it is given.
#[derive(Debug, Clone, PartialEq)]
pub struct AcpOptions {
    /// The program, where the conversation works and what of the environment it sees.
    pub launch: Launch,
    /// The words after the program that start it in this protocol.
    pub args: Vec<String>,
    /// The program that carries our tools, when there are any to offer.
    pub bridge: Option<PathBuf>,
    pub offered: Arc<[OfferedTool]>,
    pub instructions: String,
    /// A conversation to continue, instead of starting a new one.
    pub resume: Option<String>,
    /// The model to answer with. Empty: the tool's own choice.
    pub model: String,
    /// It may only run in a mode of its own in which it changes nothing.
    pub read_only: bool,
    /// Whether it may ask us for files and commands. Only where it runs as our own user.
    pub serve_client: bool,
}

/// What a tool said of itself when greeted.
#[derive(Debug, Clone, Default)]
pub struct Greeting {
    pub version: String,
    pub auth_methods: Vec<AuthMethod>,
    pub models: Vec<String>,
    pub signed_in: bool,
}

/// What arrives for a conversation.
#[derive(Debug)]
enum Note {
    /// A line of the tool.
    Line(Vec<u8>),
    Ended(ExitInfo),
    Broken(EngineError),
    /// A line of the program that carries our tools.
    Tools(Vec<u8>),
    /// A command we ran for the tool ended.
    Exited(String),
}

/// Where requests to the tool go, numbered.
#[derive(Debug)]
struct Wire {
    writer: LineWriter,
    next: u64,
}

impl Wire {
    async fn request(
        &mut self,
        method: &'static str,
        params: &(impl Serialize + Sync),
    ) -> Result<u64, EngineError> {
        self.next += 1;
        let line = encode(&Request {
            jsonrpc: rpc::VERSION,
            id: self.next,
            method,
            params,
        })?;
        self.writer.send(line).await?;
        Ok(self.next)
    }

    /// Answers a request of the tool without waiting, so that cancelling never leaves one out.
    fn answer(&self, id: &RawValue, result: Result<Value, (i64, String)>) {
        let (result, error) = match result {
            Ok(result) => (Some(result), None),
            Err((code, message)) => (None, Some(RpcError { code, message })),
        };
        let line = encode(&Answer {
            jsonrpc: rpc::VERSION,
            id,
            result,
            error,
        });
        if !line.is_ok_and(|line| self.writer.try_send(line)) {
            tracing::warn!("could not answer a request of the tool");
        }
    }
}

#[derive(Debug, Default)]
struct TurnState {
    running: AtomicBool,
    cancelled: AtomicBool,
}

/// A use of a tool as followed during a turn.
#[derive(Debug, Default)]
struct Tracked {
    call: Call,
    announced: bool,
    asked: bool,
    ended: bool,
}

/// A request of the tool waiting for our decision.
#[derive(Debug)]
enum Pending {
    Permission {
        id: Box<RawValue>,
        options: Vec<PermissionOption>,
    },
    Client {
        id: Box<RawValue>,
        operation: Operation,
    },
}

/// What the tool asks us to do for it.
#[derive(Debug)]
enum Operation {
    Read(ReadFile),
    Write(WriteFile),
    Run(CreateTerminal),
}

/// One conversation with a tool.
#[derive(Debug)]
pub struct AcpConversation {
    wire: Wire,
    notes: mpsc::Receiver<Note>,
    note_sender: mpsc::Sender<Note>,
    options: AcpOptions,
    listener: Option<bridge::Listener>,
    session_id: String,
    greeting: Greeting,
    turn: Arc<TurnState>,
    /// The request of the running turn.
    prompt_id: Option<u64>,
    /// The instructions go with the first prompt, where the tool takes no system prompt.
    say_instructions: bool,
    events: VecDeque<EngineEvent>,
    calls: HashMap<String, Tracked>,
    pending: HashMap<String, Pending>,
    /// The uses of our tools waiting for what they answer, by the name they were told by.
    used: HashMap<String, Box<RawValue>>,
    asked: u64,
    /// What was done through us, which needed no further request.
    written: HashSet<String>,
    ran: HashSet<String>,
    ran_in: HashSet<String>,
    terminals: client::Terminals,
    /// Requests that wait for a command to end.
    awaited: Vec<(Box<RawValue>, String)>,
    /// What the conversation cost so far, and whether the tool told it in this turn.
    cost: f64,
    cost_before: f64,
    cost_told: bool,
    context: u64,
    window: u64,
    alive: Arc<AtomicBool>,
    exit: Option<ExitInfo>,
    _stops_with_this: DropGuard,
    /// Takes in what it says, and ends it when told to stop.
    reader: JoinHandle<()>,
}

impl AcpConversation {
    /// Starts the tool, greets it and opens or continues a conversation.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be started, speaks another version, wants to be signed in first
    /// ([`EngineError::Refused`]), no longer has the session, or must only read and has no mode
    /// for that.
    pub async fn start(options: AcpOptions) -> Result<Self, EngineError> {
        let mut conversation = Self::spawn(options).await?;
        let abilities = conversation.greet().await?;
        let opened = conversation.open_session(&abilities).await?;
        conversation.settle(opened).await?;
        Ok(conversation)
    }

    /// Starts the tool only to hear what it says of itself and whether it wants a sign-in.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be started, does not answer or speaks another version.
    pub async fn greeting(options: AcpOptions) -> Result<Greeting, EngineError> {
        let mut conversation = Self::spawn(options).await?;
        let greeting = conversation.hear().await;
        conversation.close().await;
        greeting
    }

    async fn hear(&mut self) -> Result<Greeting, EngineError> {
        let abilities = self.greet().await?;
        match self.open_session(&abilities).await {
            Ok(opened) => {
                self.greeting.signed_in = true;
                self.greeting.models = models_of(&opened);
            }
            // Whatever it refuses with, it cannot answer yet: not every tool says it is for want
            // of an account.
            Err(EngineError::Refused { .. }) => {}
            Err(error) => return Err(error),
        }
        Ok(take(&mut self.greeting))
    }

    /// Ends the tool and returns once it is gone: Windows holds the files of what still runs.
    async fn close(self) {
        // Nothing more is taken from it, so that its last words are not waited for.
        drop(self.notes);
        drop(self._stops_with_this);
        if let Err(error) = self.reader.await {
            tracing::debug!(%error, "could not wait for a tool to end");
        }
    }

    async fn spawn(options: AcpOptions) -> Result<Self, EngineError> {
        let mut launch = options.launch.clone();
        launch.harden();
        let args: Vec<_> = options.args.iter().map(String::as_str).collect();
        let process = CliProcess::spawn(&launch, &args)?;
        let writer = process.stdin.clone();
        let (note_sender, notes) = mpsc::channel(NOTES);
        let stop = CancellationToken::new();
        let alive = Arc::new(AtomicBool::new(true));
        let reader = tokio::spawn(read_output(
            process,
            note_sender.clone(),
            stop.clone(),
            Arc::clone(&alive),
        ));
        let listener = match &options.bridge {
            Some(_) if !options.offered.is_empty() => {
                Some(bridge::Listener::open(note_sender.clone()).await?)
            }
            _ => None,
        };
        Ok(Self {
            wire: Wire { writer, next: 0 },
            notes,
            note_sender,
            options,
            listener,
            session_id: String::new(),
            greeting: Greeting::default(),
            turn: Arc::default(),
            prompt_id: None,
            say_instructions: false,
            events: VecDeque::new(),
            calls: HashMap::new(),
            pending: HashMap::new(),
            used: HashMap::new(),
            asked: 0,
            written: HashSet::new(),
            ran: HashSet::new(),
            ran_in: HashSet::new(),
            terminals: client::Terminals::default(),
            awaited: Vec::new(),
            cost: 0.0,
            cost_before: 0.0,
            cost_told: false,
            context: 0,
            window: 0,
            alive,
            exit: None,
            _stops_with_this: stop.drop_guard(),
            reader,
        })
    }

    /// The id that [`AcpOptions::resume`] takes to continue this conversation later.
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Whether it can take another turn.
    fn is_ready(&self) -> bool {
        self.alive.load(Ordering::Acquire) && !self.turn.running.load(Ordering::Acquire)
    }

    fn same_process(&self, options: &AcpOptions) -> bool {
        let mut options = options.clone();
        options.resume.clone_from(&self.options.resume);
        self.options == options
    }

    /// Sends a request while no turn runs and waits for its answer. Anything the tool asks
    /// meanwhile is refused.
    async fn call<R: DeserializeOwned>(
        &mut self,
        method: &'static str,
        params: &(impl Serialize + Sync),
    ) -> Result<R, EngineError> {
        let id = self.wire.request(method, params).await?;
        let waited = timeout(SETUP_TIMEOUT, async {
            loop {
                match self.notes.recv().await {
                    Some(Note::Line(line)) => {
                        let Ok(message) = serde_json::from_slice::<Incoming>(&line) else {
                            continue;
                        };
                        match (&message.method, message.id) {
                            (Some(_), Some(asked)) => {
                                let refusal = "not now".to_owned();
                                self.wire.answer(asked, Err((UNKNOWN_METHOD, refusal)));
                            }
                            (None, Some(answered)) if answered.get() == id.to_string() => {
                                if let Some(error) = message.error {
                                    return Err(EngineError::Refused {
                                        method,
                                        code: error.code,
                                        message: error.message,
                                    });
                                }
                                let result = message.result.map_or("null", RawValue::get);
                                return serde_json::from_str(result).map_err(|source| {
                                    EngineError::UnreadableReply { method, source }
                                });
                            }
                            _ => {}
                        }
                    }
                    Some(Note::Ended(exit)) => return Err(EngineError::Exited(exit)),
                    Some(Note::Broken(error)) => return Err(error),
                    Some(Note::Tools(line)) => self.tools_line(&line),
                    Some(Note::Exited(_)) => {}
                    None => return Err(EngineError::Exited(ExitInfo::default())),
                }
            }
        });
        waited.await.map_err(|_| EngineError::TimedOut { method })?
    }

    async fn greet(&mut self) -> Result<wire::AgentCapabilities, EngineError> {
        let serve = self.options.serve_client;
        let params = wire::Initialize {
            protocol_version: wire::VERSION,
            client_capabilities: wire::ClientCapabilities {
                fs: wire::FileSystem {
                    read_text_file: serve,
                    write_text_file: serve,
                },
                terminal: serve,
            },
            client_info: wire::ClientInfo {
                name: "anarchy",
                version: env!("CARGO_PKG_VERSION"),
            },
        };
        let said: wire::Initialized = self.call("initialize", &params).await?;
        if said.protocol_version != wire::VERSION {
            return Err(EngineError::Version(said.protocol_version));
        }
        self.greeting.version = said.agent_info.map(|info| info.version).unwrap_or_default();
        self.greeting.auth_methods = said.auth_methods;
        let abilities = said.agent_capabilities;
        self.say_instructions = abilities.session_capabilities.system_prompt.is_none();
        Ok(abilities)
    }

    /// Opens a new session, or continues the one asked for by the way the tool has.
    async fn open_session(
        &mut self,
        abilities: &wire::AgentCapabilities,
    ) -> Result<wire::Opened, EngineError> {
        let resume = self.options.resume.clone();
        let method = match &resume {
            None => "session/new",
            Some(_) if abilities.session_capabilities.resume.is_some() => "session/resume",
            Some(_) if abilities.load_session => "session/load",
            Some(_) => return Err(EngineError::SessionLost),
        };
        let cwd = self.options.launch.cwd.to_string_lossy().into_owned();
        let bridge = self.options.bridge.clone().unwrap_or_default();
        let bridge = bridge.to_string_lossy();
        let mcp_servers = self
            .listener
            .iter()
            .map(|listener| wire::McpServer {
                name: SERVER,
                command: &bridge,
                args: [BRIDGE_COMMAND],
                env: listener.env(),
            })
            .collect();
        let instructions = self.options.instructions.clone();
        let system_prompt =
            (!self.say_instructions && !instructions.is_empty()).then(|| wire::SystemPrompt {
                mode: "append",
                content: [wire::Text::new(&instructions)],
            });
        let params = wire::SessionSetup {
            session_id: resume.as_deref(),
            cwd: &cwd,
            mcp_servers,
            system_prompt,
        };
        let opened: Result<Option<wire::Opened>, _> = self.call(method, &params).await;
        let opened = match opened {
            Ok(opened) => opened.unwrap_or_default(),
            // Any other refusal to continue means the session is gone.
            Err(EngineError::Refused { code, .. }) if resume.is_some() && code != AUTH_REQUIRED => {
                return Err(EngineError::SessionLost);
            }
            Err(error) => return Err(error),
        };
        // One that goes on was told when it began.
        self.say_instructions &= resume.is_none();
        self.session_id =
            resume
                .or_else(|| opened.session_id.clone())
                .ok_or(EngineError::Refused {
                    method,
                    code: 0,
                    message: "no session was given".to_owned(),
                })?;
        Ok(opened)
    }

    /// Puts the session in the mode it has to be in and on the model asked for.
    async fn settle(&mut self, opened: wire::Opened) -> Result<(), EngineError> {
        let option = |category: &str| {
            let category = Some(category);
            opened
                .config_options
                .iter()
                .find(|option| option.category.as_deref() == category)
        };
        let (current, available): (String, Vec<String>) = match option("mode") {
            Some(mode) => (
                mode.current_value.as_str().unwrap_or_default().to_owned(),
                values(&mode.options),
            ),
            None => opened
                .modes
                .as_ref()
                .map_or_else(Default::default, |modes| {
                    let ids = modes.available_modes.iter().map(|mode| mode.id.clone());
                    (modes.current_mode_id.clone(), ids.collect())
                }),
        };
        let pick = |wanted: &[&str]| {
            wanted
                .iter()
                .find_map(|wanted| available.iter().find(|one| one == wanted))
                .cloned()
        };
        let mode = if self.options.read_only {
            Some(pick(&READING_MODES).ok_or(EngineError::NoReadOnlyMode)?)
        } else if ASKING_MODES.contains(&current.as_str()) {
            None
        } else {
            pick(&ASKING_MODES)
        };
        let session_id = self.session_id.clone();
        if let Some(mode) = mode.filter(|mode| *mode != current) {
            match option("mode") {
                Some(option) => self.set_config(&option.id, &mode).await?,
                None => {
                    let params = wire::SetMode {
                        session_id: &session_id,
                        mode_id: &mode,
                    };
                    let _: serde::de::IgnoredAny = self.call("session/set_mode", &params).await?;
                }
            }
        }
        let model = self.options.model.clone();
        if let Some(option) = option("model")
            && option.current_value.as_str() != Some(&model)
            && values(&option.options).contains(&model)
        {
            self.set_config(&option.id, &model).await?;
        }
        Ok(())
    }

    async fn set_config(&mut self, config_id: &str, value: &str) -> Result<(), EngineError> {
        let session_id = self.session_id.clone();
        let params = wire::SetConfig {
            session_id: &session_id,
            config_id,
            value,
        };
        let _: serde::de::IgnoredAny = self.call("session/set_config_option", &params).await?;
        Ok(())
    }

    /// Takes in one thing that arrived.
    fn apply(&mut self, note: Note) -> Result<(), EngineError> {
        match note {
            Note::Line(line) => self.line(&line),
            Note::Tools(line) => self.tools_line(&line),
            Note::Exited(id) => self.tell_ended(&id),
            Note::Ended(exit) => {
                self.exit = Some(exit.clone());
                return Err(EngineError::Exited(exit));
            }
            Note::Broken(error) => return Err(error),
        }
        Ok(())
    }

    fn line(&mut self, line: &[u8]) {
        let Ok(message) = serde_json::from_slice::<Incoming>(line) else {
            // The line may hold private text, so only that it was not read is logged.
            tracing::warn!("the tool sent a line that is not a message");
            if let Ok(id) = serde_json::value::to_raw_value(&()) {
                let refusal = "not a message".to_owned();
                self.wire.answer(&id, Err((PARSE_ERROR, refusal)));
            }
            return;
        };
        match (message.method.as_deref(), message.id) {
            (Some(method), Some(id)) => self.asked(method, id, message.params),
            (Some("session/update"), None) => self.update(message.params),
            (None, Some(id))
                if self
                    .prompt_id
                    .is_some_and(|prompt| id.get() == prompt.to_string()) =>
            {
                self.finish(message.result, message.error)
            }
            _ => {}
        }
    }

    fn update(&mut self, params: Option<&RawValue>) {
        let update = params
            .and_then(parse::<wire::Notified>)
            .and_then(|notified| parse::<News>(notified.update));
        match update {
            Some(News::AgentMessageChunk { content }) if !content.text.is_empty() => {
                self.events.push_back(EngineEvent::Text(content.text));
            }
            Some(News::AgentThoughtChunk { content }) if !content.text.is_empty() => {
                self.events.push_back(EngineEvent::Thinking(content.text));
            }
            Some(News::ToolCall(fields) | News::ToolCallUpdate(fields)) => self.track(fields),
            Some(News::UsageUpdate { used, size, cost }) => {
                self.context = used;
                self.window = size;
                if let Some(cost) = cost.filter(|cost| cost.currency == "USD") {
                    self.cost = cost.amount;
                    self.cost_told = true;
                }
            }
            _ => {}
        }
    }

    /// Follows a use of a tool: tells when it starts and ends, and whether it changed something
    /// nobody allowed.
    fn track(&mut self, fields: CallFields) {
        let id = fields.tool_call_id.clone();
        let tracked = self.calls.entry(id.clone()).or_default();
        tracked.call.merge(fields);
        if !tracked.announced {
            tracked.announced = true;
            let call = tracked.call.tool_call(&id, &self.options.offered);
            self.events.push_back(EngineEvent::StepStarted(call));
        }
        let ok = tracked.call.status == "completed";
        if tracked.ended || !(ok || tracked.call.status == "failed") {
            return;
        }
        tracked.ended = true;
        let call = tracked.call.tool_call(&id, &self.options.offered);
        let through_us = match &call.action {
            Action::Write { paths } => {
                !paths.is_empty() && paths.iter().all(|path| self.written.contains(path))
            }
            Action::Command { command, .. } => {
                self.ran.contains(command)
                    || tracked
                        .call
                        .terminals()
                        .any(|one| self.ran_in.contains(one))
            }
            // What changes nothing needs no yes.
            _ => true,
        };
        let ours = tracked.call.ours(&self.options.offered).is_some();
        let changes = tracked.call.line_changes().filter(|_| ok);
        let result = tracked.call.result();
        let text = tracked.call.text();
        if ok && !tracked.asked && !through_us && !ours {
            self.events.push_back(EngineEvent::Unasked(call));
        }
        self.events.push_back(EngineEvent::StepEnded {
            id,
            ok,
            changes,
            result,
            text,
        });
    }

    /// A request of the tool.
    fn asked(&mut self, method: &str, id: &RawValue, params: Option<&RawValue>) {
        let Some(params) = params else {
            let refusal = "no parameters".to_owned();
            return self.wire.answer(id, Err((BAD_PARAMS, refusal)));
        };
        let serve = self.options.serve_client;
        let done = match method {
            "session/request_permission" => self.permission(id, params),
            "fs/read_text_file" if serve => parse(params).and_then(|asked: ReadFile| {
                let action = Action::Read {
                    path: absolute(&asked.path)?,
                };
                let input = json!({"path": asked.path});
                self.ask_for(id, "read_text_file", input, action, Operation::Read(asked));
                Some(())
            }),
            "fs/write_text_file" if serve => parse(params).and_then(|asked: WriteFile| {
                let action = Action::Write {
                    paths: vec![absolute(&asked.path)?],
                };
                let input = json!({"path": asked.path, "content": asked.content});
                self.ask_for(
                    id,
                    "write_text_file",
                    input,
                    action,
                    Operation::Write(asked),
                );
                Some(())
            }),
            "terminal/create" if serve => parse(params).map(|asked: CreateTerminal| {
                let command = client::line(&asked);
                let env: Vec<_> = asked
                    .env
                    .iter()
                    .map(|one| [&one.name, &one.value])
                    .collect();
                let input = json!({"command": command, "cwd": asked.cwd, "env": env});
                let action = Action::Command {
                    command,
                    cwd: asked.cwd.clone(),
                    // Variables of its own can change what a harmless command does.
                    escalated: !asked.env.is_empty(),
                };
                self.ask_for(id, "terminal", input, action, Operation::Run(asked));
            }),
            "terminal/output" | "terminal/wait_for_exit" | "terminal/kill" | "terminal/release"
                if serve =>
            {
                parse(params).map(|asked: wire::TerminalRef| {
                    self.terminal(method, id, asked.terminal_id);
                })
            }
            _ => {
                let refusal = "not supported by this client".to_owned();
                return self.wire.answer(id, Err((UNKNOWN_METHOD, refusal)));
            }
        };
        if done.is_none() {
            let refusal = "not understood".to_owned();
            self.wire.answer(id, Err((BAD_PARAMS, refusal)));
        }
    }

    fn permission(&mut self, id: &RawValue, params: &RawValue) -> Option<()> {
        let asked: wire::PermissionRequest = parse(params)?;
        let call_id = asked.tool_call.tool_call_id.clone();
        self.calls.entry(call_id.clone()).or_default().asked = true;
        self.track(asked.tool_call);
        let tracked = self.calls.get(&call_id)?;
        let pending = Pending::Permission {
            id: id.to_owned(),
            options: asked.options,
        };
        // A use of one of our tools is judged when it arrives, not here.
        if tracked.call.ours(&self.options.offered).is_some() {
            self.decide(pending, true);
            return Some(());
        }
        let call = tracked.call.tool_call(&call_id, &self.options.offered);
        let request = self.hold(pending);
        self.events
            .push_back(EngineEvent::Permission { request, call });
        Some(())
    }

    /// Keeps a request until it is decided, under the name its event carries.
    fn hold(&mut self, pending: Pending) -> String {
        self.asked += 1;
        let request = format!("p{}", self.asked);
        self.pending.insert(request.clone(), pending);
        request
    }

    /// Asks our yes for something the tool wants us to do.
    fn ask_for(
        &mut self,
        id: &RawValue,
        tool: &str,
        input: Value,
        action: Action,
        operation: Operation,
    ) {
        let request = self.hold(Pending::Client {
            id: id.to_owned(),
            operation,
        });
        let call = ToolCall {
            id: request.clone(),
            tool: tool.to_owned(),
            input,
            action,
            reason: None,
        };
        self.events
            .push_back(EngineEvent::Permission { request, call });
    }

    /// Answers a request for permission. Only yes once and no once are ever said: what is
    /// allowed for good is remembered here, not by the tool.
    fn decide(&self, pending: Pending, allow: bool) {
        match pending {
            Pending::Permission { id, options } => {
                let kind = if allow { "allow_once" } else { "reject_once" };
                let cancelled = self.turn.cancelled.load(Ordering::Acquire);
                let outcome = options
                    .iter()
                    .find(|option| !cancelled && option.kind == kind)
                    .map_or(wire::Outcome::Cancelled, |option| wire::Outcome::Selected {
                        option_id: &option.option_id,
                    });
                let answer = serde_json::to_value(wire::PermissionAnswer { outcome });
                let answer = answer.map_err(|error| (FAILED, error.to_string()));
                self.wire.answer(&id, answer);
            }
            Pending::Client { id, .. } => {
                let refusal = "not allowed".to_owned();
                self.wire.answer(&id, Err((FAILED, refusal)));
            }
        }
    }

    fn terminal(&mut self, method: &str, id: &RawValue, terminal: String) {
        let unknown = || (BAD_PARAMS, "no such terminal".to_owned());
        let answer = match method {
            "terminal/output" => self.terminals.output(&terminal).ok_or_else(unknown),
            "terminal/wait_for_exit" => match self.terminals.ended(&terminal) {
                Some(ended) => ended.ok_or_else(unknown),
                None => {
                    self.awaited.push((id.to_owned(), terminal));
                    return;
                }
            },
            _ if !self.terminals.has(&terminal) => Err(unknown()),
            "terminal/kill" => {
                self.terminals.kill(&terminal);
                Ok(json!({}))
            }
            _ => {
                self.terminals.release(&terminal);
                Ok(json!({}))
            }
        };
        self.wire.answer(id, answer);
    }

    /// Answers those waiting for a command that ended.
    fn tell_ended(&mut self, terminal: &str) {
        let Some(Some(ended)) = self.terminals.ended(terminal) else {
            return;
        };
        let wire = &self.wire;
        self.awaited.retain(|(id, awaited)| {
            let done = awaited == terminal;
            if done {
                wire.answer(id, Ok(ended.clone()));
            }
            !done
        });
    }

    /// A message for our server of tools.
    fn tools_line(&mut self, line: &[u8]) {
        let Ok(message) = serde_json::from_slice::<Incoming>(line) else {
            return;
        };
        // A notice has no id, and takes no answer.
        let (Some(method), Some(id)) = (message.method, message.id) else {
            return;
        };
        let params: Value = message.params.and_then(parse).unwrap_or_default();
        match mcp::answer(&method, &params, &self.options.offered, |_, _| {}) {
            Some(result) => self.answer_tools(id, result),
            None => {
                self.asked += 1;
                let request = format!("t{}", self.asked);
                self.used.insert(request.clone(), id.to_owned());
                let call = ToolCall {
                    id: request.clone(),
                    tool: params["name"].as_str().unwrap_or_default().to_owned(),
                    input: params["arguments"].clone(),
                    action: Action::Other,
                    reason: None,
                };
                self.events
                    .push_back(EngineEvent::ToolRequest { request, call });
            }
        }
    }

    fn answer_tools(&self, id: &RawValue, result: Value) {
        let line = encode(&Answer {
            jsonrpc: rpc::VERSION,
            id,
            result: Some(result),
            error: None,
        });
        let sent = line.is_ok_and(|line| {
            self.listener
                .as_ref()
                .is_some_and(|listener| listener.send(line))
        });
        if !sent {
            tracing::warn!("could not answer a use of our tools");
        }
    }

    /// The end of the running turn, told by the answer to its prompt.
    fn finish(&mut self, result: Option<&RawValue>, error: Option<RpcError>) {
        let status = match error {
            Some(error) => TurnStatus::Failed(TurnFailure {
                kind: failure_of(&error),
                message: error.message,
            }),
            None => match result
                .and_then(parse::<wire::Stopped>)
                .map(|stopped| stopped.stop_reason)
                .as_deref()
            {
                Some("cancelled") => TurnStatus::Interrupted,
                Some("refusal") => TurnStatus::Failed(TurnFailure {
                    kind: FailureKind::Other,
                    message: "the tool refused to go on".to_owned(),
                }),
                _ => TurnStatus::Completed,
            },
        };
        self.prompt_id = None;
        for pending in take(&mut self.pending).into_values() {
            self.decide(pending, false);
        }
        let cost_usd = self
            .cost_told
            .then(|| (self.cost - self.cost_before).max(0.0));
        self.events.push_back(EngineEvent::Done(TurnOutcome {
            status,
            // This version of the protocol tells no tokens of a turn.
            usage: TokenUsage::default(),
            cost_usd,
            context: self.context,
            window: self.window,
        }));
    }

    async fn perform(&mut self, operation: Operation) -> Result<Value, String> {
        match operation {
            Operation::Read(asked) => client::read(asked).await,
            Operation::Write(asked) => {
                let done = client::write(&asked.path, &asked.content).await;
                self.written.insert(asked.path);
                done
            }
            Operation::Run(asked) => {
                let line = client::line(&asked);
                let notes = self.note_sender.clone();
                let id = self.terminals.create(&self.options.launch, asked, notes)?;
                self.ran.insert(line);
                self.ran_in.insert(id.clone());
                Ok(json!({"terminalId": id}))
            }
        }
    }

    fn exited(&self) -> EngineError {
        EngineError::Exited(self.exit.clone().unwrap_or_default())
    }
}

impl Conversation for AcpConversation {
    async fn send(&mut self, prompt: &str) -> Result<(), EngineError> {
        if self.turn.running.load(Ordering::Acquire) {
            return Err(EngineError::TurnInProgress);
        }
        let told;
        let text = if take(&mut self.say_instructions) && !self.options.instructions.is_empty() {
            told = format!("{}\n\n{prompt}", self.options.instructions);
            &told
        } else {
            prompt
        };
        self.turn.cancelled.store(false, Ordering::Release);
        self.calls.clear();
        self.events.clear();
        self.written.clear();
        self.ran.clear();
        self.cost_before = self.cost;
        self.cost_told = false;
        let params = wire::Prompt {
            session_id: &self.session_id,
            prompt: [wire::Text::new(text)],
        };
        self.prompt_id = Some(self.wire.request("session/prompt", &params).await?);
        self.turn.running.store(true, Ordering::Release);
        Ok(())
    }

    /// The protocol has no way to say more during a turn: what was not taken in goes with the
    /// next one.
    async fn steer(&mut self, _id: &str, _text: &str) -> Result<(), EngineError> {
        Ok(())
    }

    async fn next_event(&mut self) -> Result<EngineEvent, EngineError> {
        if !self.turn.running.load(Ordering::Acquire) {
            return Err(EngineError::NoActiveTurn);
        }
        loop {
            if let Some(event) = self.events.pop_front() {
                if matches!(event, EngineEvent::Done(_)) {
                    self.turn.running.store(false, Ordering::Release);
                }
                return Ok(event);
            }
            let Some(note) = self.notes.recv().await else {
                return Err(self.exited());
            };
            self.apply(note)?;
        }
    }

    async fn answer(&mut self, request: &str, decision: Decision) -> Result<(), EngineError> {
        match self.pending.remove(request) {
            Some(Pending::Client { id, operation }) => {
                let done = match decision {
                    Decision::Allow => self.perform(operation).await,
                    Decision::Deny(why) => Err(why),
                };
                let ok = done.is_ok();
                self.wire.answer(&id, done.map_err(|why| (FAILED, why)));
                // Tells whoever allowed it that it is over.
                self.events.push_back(EngineEvent::StepEnded {
                    id: request.to_owned(),
                    ok,
                    changes: None,
                    result: None,
                    text: None,
                });
            }
            // The protocol has no room for the reason of a refusal.
            Some(pending) => self.decide(pending, decision == Decision::Allow),
            None => {}
        }
        Ok(())
    }

    async fn reply(&mut self, request: &str, reply: ToolReply) -> Result<(), EngineError> {
        if let Some(id) = self.used.remove(request) {
            self.answer_tools(&id, mcp::result(reply));
        }
        Ok(())
    }

    fn interrupt_handle(&self) -> InterruptHandle {
        InterruptHandle(InterruptTarget::Acp(AcpInterrupt {
            writer: self.wire.writer.clone(),
            session_id: self.session_id.clone(),
            turn: Arc::clone(&self.turn),
        }))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AcpInterrupt {
    writer: LineWriter,
    session_id: String,
    turn: Arc<TurnState>,
}

impl AcpInterrupt {
    pub(crate) async fn interrupt(&self) -> Result<bool, EngineError> {
        if !self.turn.running.load(Ordering::Acquire) {
            return Ok(false);
        }
        self.turn.cancelled.store(true, Ordering::Release);
        let line = encode(&Notification {
            jsonrpc: rpc::VERSION,
            method: "session/cancel",
            params: Some(&wire::Cancel {
                session_id: &self.session_id,
            }),
        })?;
        self.writer.send(line).await?;
        Ok(true)
    }
}

impl Kept for AcpConversation {
    /// Dropping it closes the input of the tool, which is then ended.
    async fn end(self) {
        drop(self);
    }
}

/// Keeps the processes of conversations between turns, under the id of their session.
#[derive(Debug)]
pub struct AcpPool {
    waiting: Waiting<String, AcpConversation>,
}

impl Default for AcpPool {
    fn default() -> Self {
        let limits = PoolLimits {
            // Beside the ones of the other engines, which wait too.
            idle_processes: 4,
            ..PoolLimits::default()
        };
        Self {
            waiting: Waiting::new(limits),
        }
    }
}

impl AcpPool {
    /// Takes the waiting process of the session asked for, or starts one.
    ///
    /// # Errors
    ///
    /// As [`AcpConversation::start`].
    pub async fn checkout(&self, options: AcpOptions) -> Result<AcpConversation, EngineError> {
        if let Some(session) = &options.resume
            && let Some(conversation) = self.waiting.take(session)
        {
            if conversation.is_ready() && conversation.same_process(&options) {
                return Ok(conversation);
            }
            // Gone before a new one opens the same session.
            drop(conversation);
        }
        AcpConversation::start(options).await
    }

    /// Gives a conversation back after its turn. One that cannot serve another turn is ended.
    pub fn checkin(&self, conversation: AcpConversation) {
        if conversation.is_ready() {
            let session = conversation.session_id.clone();
            self.waiting.give(session, conversation);
        }
    }

    /// Ends the waiting process of a session, when there is one.
    pub fn end(&self, session: &str) {
        self.waiting.end(&session.to_owned());
    }

    /// Ends every waiting process.
    pub fn clear(&self) {
        self.waiting.clear();
    }

    /// Ends the processes that waited longer than the limit.
    pub fn evict_idle(&self) {
        self.waiting.evict_idle();
    }
}

/// Hands on what the tool writes until it ends.
async fn read_output(
    mut process: CliProcess,
    notes: mpsc::Sender<Note>,
    stop: CancellationToken,
    alive: Arc<AtomicBool>,
) {
    loop {
        let line = tokio::select! {
            () = stop.cancelled() => {
                process.shutdown().await;
                break;
            }
            line = process.stdout.next_line() => line.map(|line| line.map(<[u8]>::to_vec)),
        };
        let note = match line {
            Ok(Some(line)) => Note::Line(line),
            Ok(None) => Note::Ended(process.exit_info().await),
            Err(error) => Note::Broken(error),
        };
        let last = !matches!(note, Note::Line(_));
        if last {
            alive.store(false, Ordering::Release);
        }
        if notes.send(note).await.is_err() || last {
            break;
        }
    }
}

fn parse<'a, T: serde::Deserialize<'a>>(json: &'a RawValue) -> Option<T> {
    serde_json::from_str(json.get())
        .inspect_err(|error| tracing::warn!(%error, "skipped an unreadable message from the tool"))
        .ok()
}

/// A path the tool may name: only one that says where it is.
fn absolute(path: &str) -> Option<String> {
    Path::new(path).is_absolute().then(|| path.to_owned())
}

/// Every value of a setting, whether they come grouped or not.
fn values(options: &[wire::ConfigValue]) -> Vec<String> {
    options
        .iter()
        .flat_map(|option| match &option.value {
            Some(value) => vec![value.clone()],
            None => values(&option.options),
        })
        .collect()
}

fn models_of(opened: &wire::Opened) -> Vec<String> {
    opened
        .config_options
        .iter()
        .filter(|option| option.category.as_deref() == Some("model"))
        .flat_map(|option| values(&option.options))
        .collect()
}

/// What kind of failure an error of the prompt is, by what it says.
fn failure_of(error: &RpcError) -> FailureKind {
    let said = error.message.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| said.contains(word));
    if error.code == AUTH_REQUIRED {
        FailureKind::SignedOut
    } else if says(&["rate limit", "quota", "429"]) {
        FailureKind::QuotaExceeded
    } else if says(&["overloaded", "503", "529"]) {
        FailureKind::Overloaded
    } else if said.contains("context") && says(&["too long", "window", "length"]) {
        FailureKind::ContextFull
    } else {
        FailureKind::Other
    }
}
