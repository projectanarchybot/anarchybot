//! Codex, one `app-server` process for many conversations.
//!
//! A single task reads the process output and hands each event to the conversation it belongs to.

mod access;
mod account;
mod items;
mod limits;
mod threads;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, value::RawValue};
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::JoinHandle,
    time::timeout,
};
use tokio_util::sync::{CancellationToken, DropGuard};

use self::items::{CallAsk, ChangeAsk, CommandAsk, FileChange, Item};
use crate::{
    CONTEXT_CEILING, Conversation, Decision, EngineError, EngineEvent, ExitInfo, FailureKind,
    InterruptHandle, Launch, OfferedTool, QuotaWindow, TokenUsage, ToolCall, ToolReply,
    TurnFailure, TurnOutcome, TurnStatus,
    conversation::InterruptTarget,
    lines::{LineWriter, encode},
    lock,
    process::CliProcess,
    rpc::{Answer, Incoming, Notification, Request, RpcError, UNKNOWN_METHOD},
};

pub use access::{CodexAccess, CodexProvider, PROVIDER_KEY, clean_home, private_home};

const COMMAND_APPROVAL: &str = "item/commandExecution/requestApproval";
const CHANGE_APPROVAL: &str = "item/fileChange/requestApproval";
const TOOL_CALL: &str = "item/tool/call";
const CALL_TIMEOUT: Duration = Duration::from_secs(30);
/// Events a conversation may leave unread before it is dropped. One slow reader must not hold
/// back every other conversation of the same process.
const EVENT_QUEUE: usize = 4096;

/// A running Codex process. Dropping it ends every conversation it serves.
#[derive(Debug)]
pub struct CodexServer {
    shared: Arc<Shared>,
    quota: watch::Receiver<Vec<QuotaWindow>>,
    stop: DropGuard,
    reader: JoinHandle<()>,
    /// Where Codex is installed, which its own sandbox has to read.
    package: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct CodexOptions {
    pub model: Option<String>,
    pub instructions: Option<String>,
    /// A thread to continue, instead of starting a new one.
    pub resume: Option<String>,
    pub access: CodexAccess,
    /// Folders besides the working one whose files its sandbox may read.
    pub read_also: Vec<PathBuf>,
    /// Whether it may run commands, which is also how it reads files.
    pub shell: bool,
    pub web: bool,
    /// Tools of our own, which the thread asks us to use. It keeps the ones it began with:
    /// resuming it cannot change them.
    pub offered: Arc<[OfferedTool]>,
    /// The service that answers, when it is not the tool's own.
    pub provider: Option<CodexProvider>,
    /// The thread is never written to disk.
    pub ephemeral: bool,
    /// How hard it thinks from this turn on, by the name of a level of its model. Absent, the
    /// thread goes on as it was.
    pub effort: Option<String>,
}

#[derive(Debug)]
struct Shared {
    writer: LineWriter,
    next_request: AtomicU64,
    /// `None` once the process is gone.
    links: Mutex<Option<Links>>,
    exit: OnceLock<ExitInfo>,
}

#[derive(Debug, Default)]
struct Links {
    replies: HashMap<u64, oneshot::Sender<Reply>>,
    conversations: HashMap<String, mpsc::Sender<TurnNote>>,
}

type Reply = Result<Option<Box<RawValue>>, RpcError>;

/// Something the process said about one turn.
#[derive(Debug)]
struct TurnNote {
    turn_id: String,
    kind: NoteKind,
}

#[derive(Debug)]
enum NoteKind {
    Text {
        item: String,
        delta: String,
    },
    Thinking(String),
    Usage(ThreadUsage),
    Error {
        error: TurnError,
        will_retry: bool,
    },
    ItemStarted(Item),
    ItemEnded(Item),
    /// The process waits to be told whether it may go on.
    Asked {
        id: Box<RawValue>,
        ask: Ask,
    },
    Ended(Turn),
}

#[derive(Debug)]
enum Ask {
    Command(Box<CommandAsk>),
    Change(ChangeAsk),
    /// A use of one of our tools.
    Tool(CallAsk),
}

/// A request of the process still waiting, and the shape its answer takes.
#[derive(Debug)]
struct Waiting {
    id: Box<RawValue>,
    is_tool: bool,
}

impl Waiting {
    fn of(id: Box<RawValue>, ask: &Ask) -> Self {
        let is_tool = matches!(ask, Ask::Tool(_));
        Self { id, is_tool }
    }
}

impl CodexServer {
    /// Starts the process and completes its handshake.
    ///
    /// # Errors
    ///
    /// Fails when the program cannot be started or does not speak the expected protocol.
    pub async fn start(launch: &Launch) -> Result<Self, EngineError> {
        Self::start_with(launch, &["app-server"]).await
    }

    async fn start_with(launch: &Launch, args: &[&str]) -> Result<Self, EngineError> {
        let mut launch = launch.clone();
        launch.harden();
        let process = CliProcess::spawn(&launch, args)?;
        let shared = Arc::new(Shared {
            writer: process.stdin.clone(),
            next_request: AtomicU64::new(1),
            links: Mutex::new(Some(Links::default())),
            exit: OnceLock::new(),
        });
        let (quota_sender, quota) = watch::channel(Vec::new());
        let stop = CancellationToken::new();
        let reader = tokio::spawn(read_output(
            process,
            Arc::clone(&shared),
            quota_sender,
            stop.clone(),
        ));
        let server = Self {
            shared,
            quota,
            stop: stop.drop_guard(),
            reader,
            package: access::package_of(&launch.program),
        };

        let client = InitializeParams {
            client_info: ClientInfo {
                name: "anarchy",
                title: "anarchy",
                version: env!("CARGO_PKG_VERSION"),
            },
            // What offering our own tools takes.
            capabilities: Capabilities {
                experimental_api: true,
            },
        };
        let _: serde::de::IgnoredAny = server.shared.call("initialize", &client).await?;
        let ready = encode(&Notification::<()> {
            jsonrpc: None,
            method: "initialized",
            params: None,
        })?;
        server.shared.writer.send(ready).await?;
        Ok(server)
    }

    /// Opens a conversation that works in `cwd`.
    ///
    /// # Errors
    ///
    /// Fails when the process is gone, or when the thread to resume does not exist.
    pub async fn open(
        &self,
        cwd: &Path,
        options: &CodexOptions,
    ) -> Result<CodexConversation, EngineError> {
        let method = if options.resume.is_some() {
            "thread/resume"
        } else {
            "thread/start"
        };
        let offered: Vec<_> = options
            .offered
            .iter()
            .filter(|_| options.resume.is_none())
            .map(|tool| DynamicTool {
                kind: "function",
                name: &tool.name,
                description: &tool.description,
                input_schema: &tool.input_schema,
            })
            .collect();
        let params = ThreadParams {
            dynamic_tools: offered,
            ephemeral: options.ephemeral,
            thread_id: options.resume.as_deref(),
            cwd,
            model: options.model.as_deref(),
            model_provider: options.provider.as_ref().map(|_| access::PROVIDER),
            developer_instructions: options.instructions.as_deref(),
            approval_policy: options.access.approval_policy(),
            approvals_reviewer: "user",
            sandbox: options.access.sandbox(),
            config: access::thread_config(
                cwd,
                options.access,
                options.shell,
                options.web,
                self.package.as_deref(),
                &options.read_also,
                options.provider.as_ref(),
            ),
        };
        let opened: ThreadOpened = self.shared.call(method, &params).await?;
        let thread_id = opened.thread.id;
        let (sender, notes) = mpsc::channel(EVENT_QUEUE);
        self.shared
            .with_links(|links| links.conversations.insert(thread_id.clone(), sender))?;
        Ok(CodexConversation {
            shown: Vec::new(),
            shared: Arc::clone(&self.shared),
            thread_id,
            notes,
            picture: None,
            turn_id: Arc::default(),
            usage: UsageMeter::default(),
            message: None,
            held: None,
            changes: HashMap::new(),
            effort: options.effort.clone(),
            asked: HashMap::new(),
        })
    }

    /// The account's usage limits, updated as the process reports them.
    #[must_use]
    pub fn quota(&self) -> watch::Receiver<Vec<QuotaWindow>> {
        self.quota.clone()
    }

    /// Whether the process can still open conversations.
    #[must_use]
    pub fn is_running(&self) -> bool {
        lock(&self.shared.links).is_some()
    }

    /// Lets the process finish by itself, killing it if it takes too long.
    pub async fn shutdown(self) {
        drop(self.stop);
        // The only failure is a panic in the reader, which already dropped the process.
        let _ = self.reader.await;
    }
}

impl Shared {
    /// Runs `change` on the live connections, or fails if the process is gone.
    fn with_links<T>(&self, change: impl FnOnce(&mut Links) -> T) -> Result<T, EngineError> {
        lock(&self.links)
            .as_mut()
            .map(change)
            .ok_or_else(|| self.exited())
    }

    fn exited(&self) -> EngineError {
        EngineError::Exited(self.exit.get().cloned().unwrap_or_default())
    }

    async fn call<P, R>(&self, method: &'static str, params: &P) -> Result<R, EngineError>
    where
        P: Serialize + Sync,
        R: DeserializeOwned,
    {
        let id = self.next_request.fetch_add(1, Ordering::Relaxed);
        let line = encode(&Request {
            jsonrpc: None,
            id,
            method,
            params,
        })?;
        let (sender, reply) = oneshot::channel();
        self.with_links(|links| links.replies.insert(id, sender))?;
        self.writer.send(line).await?;

        let Ok(reply) = timeout(CALL_TIMEOUT, reply).await else {
            // The process may have ended meanwhile, and then there is nothing to forget.
            let _ = self.with_links(|links| links.replies.remove(&id));
            return Err(EngineError::TimedOut { method });
        };
        let result = reply
            .map_err(|_| self.exited())?
            .map_err(|error| EngineError::Refused {
                method,
                code: error.code,
                message: error.message,
            })?;
        let json = result.as_deref().map_or("null", RawValue::get);
        serde_json::from_str(json).map_err(|source| EngineError::UnreadableReply { method, source })
    }

    /// Refuses a request without waiting. One that cannot be sent goes with the process.
    fn refuse(&self, waiting: &Waiting) {
        let refusal = if waiting.is_tool {
            tool_answer(&waiting.id, &ToolReply::failed("This was not done."))
        } else {
            decision(&waiting.id, false)
        };
        if !refusal.is_ok_and(|line| self.writer.try_send(line)) {
            tracing::warn!("could not answer a request from Codex");
        }
    }

    /// Asks a turn to stop without waiting for the answer.
    fn request_interrupt(&self, thread_id: &str, turn_id: &str) -> Result<(), EngineError> {
        let line = encode(&Request {
            jsonrpc: None,
            id: self.next_request.fetch_add(1, Ordering::Relaxed),
            method: "turn/interrupt",
            params: &InterruptParams { thread_id, turn_id },
        })?;
        if self.writer.try_send(line) {
            Ok(())
        } else {
            Err(self.exited())
        }
    }
}

/// Reads the process output until it ends or `stop` is triggered.
async fn read_output(
    mut process: CliProcess,
    shared: Arc<Shared>,
    quota: watch::Sender<Vec<QuotaWindow>>,
    stop: CancellationToken,
) {
    let exit = loop {
        let line = tokio::select! {
            () = stop.cancelled() => {
                process.shutdown().await;
                break ExitInfo::default();
            }
            line = process.stdout.next_line() => line,
        };
        match line {
            Ok(Some(line)) => {
                if let Some(reply) = dispatch(line, &shared, &quota)
                    && !process.stdin.try_send(reply)
                {
                    tracing::warn!("could not answer a request from Codex");
                }
            }
            Ok(None) => break process.exit_info().await,
            Err(error) => {
                tracing::error!(%error, "stopped reading from Codex");
                break ExitInfo {
                    code: None,
                    stderr: error.to_string(),
                };
            }
        }
    };
    // Set before the links go away, so whoever finds them gone can tell why.
    let _ = shared.exit.set(exit);
    lock(&shared.links).take();
}

/// Handles one line. Returns the answer when the line was a request to us.
fn dispatch(
    line: &[u8],
    shared: &Shared,
    quota: &watch::Sender<Vec<QuotaWindow>>,
) -> Option<Vec<u8>> {
    let message: Incoming = parse(line)?;
    match (message.method, message.id) {
        (Some(method), Some(id)) => ask(&method, id, message.params?.get(), shared),
        (Some(method), None) => {
            notify(&method, message.params?.get(), shared, quota);
            None
        }
        (None, Some(id)) => {
            let id = id.get().parse().ok()?;
            let sender = shared
                .with_links(|links| links.replies.remove(&id))
                .ok()??;
            // The caller may have given up already.
            let _ = sender.send(match message.error {
                Some(error) => Err(error),
                None => Ok(message.result.map(RawValue::to_owned)),
            });
            None
        }
        (None, None) => None,
    }
}

/// Hands a request for permission to the conversation it belongs to. Returns the refusal of
/// what nobody is there to decide: a request is never left waiting.
fn ask(method: &str, id: &RawValue, params: &str, shared: &Shared) -> Option<Vec<u8>> {
    let params = params.as_bytes();
    let is_tool = method == TOOL_CALL;
    let asked = match method {
        TOOL_CALL => parse(params).map(Ask::Tool),
        COMMAND_APPROVAL => parse(params).map(|ask: CommandAsk| Ask::Command(Box::new(ask))),
        CHANGE_APPROVAL => parse(params).map(Ask::Change),
        _ => {
            return encode(&Answer::<()> {
                jsonrpc: None,
                id,
                result: None,
                error: Some(RpcError {
                    code: UNKNOWN_METHOD,
                    message: "not supported by this client".to_owned(),
                }),
            })
            .ok();
        }
    };
    let delivered = asked.zip(parse(params)).is_some_and(|(ask, turn)| {
        let turn: TurnRef = turn;
        let kind = NoteKind::Asked {
            id: id.to_owned(),
            ask,
        };
        deliver(shared, &turn.thread_id, turn.turn_id, kind)
    });
    if delivered {
        None
    } else if is_tool {
        tool_answer(id, &ToolReply::failed("This was not done.")).ok()
    } else {
        decision(id, false).ok()
    }
}

fn tool_answer(id: &RawValue, reply: &ToolReply) -> Result<Vec<u8>, EngineError> {
    let text = ToolContent::InputText { text: &reply.text };
    let picture = reply
        .picture
        .as_ref()
        .map(|picture| ToolContent::InputImage {
            image_url: format!("data:image/jpeg;base64,{picture}"),
        });
    encode(&Answer {
        jsonrpc: None,
        id,
        result: Some(ToolResult {
            content_items: std::iter::once(text).chain(picture).collect(),
            success: reply.ok,
        }),
        error: None,
    })
}

fn decision(id: &RawValue, accept: bool) -> Result<Vec<u8>, EngineError> {
    let decision = if accept { "accept" } else { "decline" };
    encode(&Answer {
        jsonrpc: None,
        id,
        result: Some(ApprovalResult { decision }),
        error: None,
    })
}

/// Whether the conversation of the thread took it.
fn deliver(shared: &Shared, thread_id: &str, turn_id: String, kind: NoteKind) -> bool {
    // While a line is being read the process is alive, so the links are there.
    let delivered = shared.with_links(|links| {
        let Some(conversation) = links.conversations.get(thread_id) else {
            return false;
        };
        let taken = conversation.try_send(TurnNote { turn_id, kind }).is_ok();
        if !taken {
            tracing::warn!(thread_id, "dropped a conversation that stopped reading");
            links.conversations.remove(thread_id);
        }
        taken
    });
    delivered.unwrap_or_default()
}

fn notify(method: &str, params: &str, shared: &Shared, quota: &watch::Sender<Vec<QuotaWindow>>) {
    let params = params.as_bytes();
    let note = match method {
        "item/agentMessage/delta" => parse(params).map(|mut delta: DeltaParams| {
            let item = std::mem::take(&mut delta.item_id);
            delta.into_note(|delta| NoteKind::Text { item, delta })
        }),
        "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
            parse(params).map(|delta: DeltaParams| delta.into_note(NoteKind::Thinking))
        }
        "thread/tokenUsage/updated" => parse(params).map(|params: UsageParams| {
            let kind = NoteKind::Usage(params.token_usage);
            (params.thread_id, params.turn_id, kind)
        }),
        "error" => parse(params).map(|params: ErrorParams| {
            let kind = NoteKind::Error {
                error: params.error,
                will_retry: params.will_retry,
            };
            (params.thread_id, params.turn_id, kind)
        }),
        "item/started" => parse(params).map(|params: ItemParams| {
            (
                params.thread_id,
                params.turn_id,
                NoteKind::ItemStarted(params.item),
            )
        }),
        "item/completed" => parse(params).map(|params: ItemParams| {
            (
                params.thread_id,
                params.turn_id,
                NoteKind::ItemEnded(params.item),
            )
        }),
        "turn/completed" => parse(params).map(|params: TurnEndedParams| {
            let turn_id = params.turn.id.clone();
            (params.thread_id, turn_id, NoteKind::Ended(params.turn))
        }),
        "account/rateLimits/updated" => {
            if let Some(windows) = parse::<limits::Updated>(params).map(limits::Updated::windows) {
                quota.send_replace(windows);
            }
            None
        }
        _ => None,
    };
    if let Some((thread_id, turn_id, kind)) = note {
        deliver(shared, &thread_id, turn_id, kind);
    }
}

/// One Codex thread.
#[derive(Debug)]
pub struct CodexConversation {
    shared: Arc<Shared>,
    thread_id: String,
    notes: mpsc::Receiver<TurnNote>,
    /// What the next prompt comes with.
    picture: Option<String>,
    /// The running turn. Shared with the interrupt handles.
    turn_id: Arc<Mutex<Option<String>>>,
    usage: UsageMeter,
    /// The item of the answer the last words of the turn were of.
    message: Option<String>,
    /// The words that open another message, told after it is said that they do.
    held: Option<String>,
    /// What each change of files of the turn would do, by item.
    changes: HashMap<String, Vec<FileChange>>,
    /// See [`CodexOptions::effort`].
    effort: Option<String>,
    /// The requests still waiting, by the name they were told by.
    asked: HashMap<String, Waiting>,
    /// The pictures the next turn is given.
    shown: Vec<PathBuf>,
}

impl CodexConversation {
    /// Gives these pictures with what the next turn is asked.
    pub fn attach(&mut self, pictures: Vec<PathBuf>) {
        self.shown = pictures;
    }

    /// The id that [`CodexOptions::resume`] takes to continue this conversation later.
    #[must_use]
    pub fn thread_id(&self) -> &str {
        &self.thread_id
    }

    fn end_turn(&mut self, status: TurnStatus) -> EngineEvent {
        lock(&self.turn_id).take();
        self.message = None;
        self.held = None;
        self.changes.clear();
        self.refuse_waiting();
        EngineEvent::Done(TurnOutcome {
            status,
            usage: self.usage.finish_turn(),
            cost_usd: None,
            context: self.usage.context,
            window: self.usage.window,
        })
    }

    /// Refuses what was asked and will not be answered anymore.
    fn refuse_waiting(&mut self) {
        for (_, waiting) in self.asked.drain() {
            self.shared.refuse(&waiting);
        }
    }

    fn asked(&mut self, id: Box<RawValue>, ask: Ask) -> EngineEvent {
        let is_tool = matches!(ask, Ask::Tool(_));
        let call: ToolCall = match ask {
            Ask::Tool(ask) => ask.call(),
            Ask::Command(ask) => ask.call(),
            Ask::Change(ask) => {
                let changes = self.changes.get(&ask.item_id).map(Vec::as_slice);
                ask.call(changes)
            }
        };
        let request = id.get().to_owned();
        self.asked.insert(request.clone(), Waiting { id, is_tool });
        if is_tool {
            EngineEvent::ToolRequest { request, call }
        } else {
            EngineEvent::Permission { request, call }
        }
    }

    /// Turns a note about `turn_id`, the running turn, into an event.
    fn apply(&mut self, turn_id: &str, kind: NoteKind) -> Option<EngineEvent> {
        match kind {
            NoteKind::Text { item, delta } => {
                let parted = self.message.as_ref().is_some_and(|last| *last != item);
                self.message = Some(item);
                if !parted {
                    return Some(EngineEvent::Text(delta));
                }
                self.held = Some(delta);
                Some(EngineEvent::Parted)
            }
            NoteKind::Thinking(text) => Some(EngineEvent::Thinking(text)),
            NoteKind::Usage(usage) => {
                self.usage.update(&usage);
                None
            }
            // The final error comes again with the end of the turn.
            NoteKind::Error {
                will_retry: false, ..
            } => None,
            NoteKind::Error { error, .. } if error.kind() == FailureKind::SignedOut => {
                // Codex would insist for about 15 seconds on a credential that was refused.
                if let Err(error) = self.shared.request_interrupt(&self.thread_id, turn_id) {
                    tracing::debug!(%error, "could not stop a signed-out turn");
                }
                Some(self.end_turn(TurnStatus::Failed(TurnFailure {
                    kind: FailureKind::SignedOut,
                    // The original only says that it is reconnecting.
                    message: "the provider refused this account's credential".to_owned(),
                })))
            }
            NoteKind::Error { error, .. } => Some(EngineEvent::Retrying {
                message: error.message,
            }),
            NoteKind::ItemStarted(item) => {
                if let Item::FileChange { id, changes, .. } = &item {
                    self.changes.insert(id.clone(), changes.clone());
                }
                match item {
                    Item::UserMessage { client_id } => {
                        client_id.map(|id| EngineEvent::Steered { id })
                    }
                    Item::ContextCompaction {} => Some(EngineEvent::Summarizing),
                    item => item.started().map(EngineEvent::StepStarted),
                }
            }
            NoteKind::ItemEnded(item) => {
                let (result, text) = (item.result(), item.text());
                item.ended()
                    .map(|(id, ok, changes)| EngineEvent::StepEnded {
                        id,
                        ok,
                        changes,
                        result,
                        text,
                    })
            }
            NoteKind::Asked { id, ask } => Some(self.asked(id, ask)),
            NoteKind::Ended(turn) => {
                let status = match turn.status.as_str() {
                    "completed" => TurnStatus::Completed,
                    "interrupted" => TurnStatus::Interrupted,
                    _ => TurnStatus::Failed(turn.error.unwrap_or_default().into()),
                };
                Some(self.end_turn(status))
            }
        }
    }
}

impl Drop for CodexConversation {
    fn drop(&mut self) {
        self.refuse_waiting();
        // Also the ones that arrived and were never read.
        while let Ok(note) = self.notes.try_recv() {
            if let NoteKind::Asked { id, ask } = note.kind {
                self.shared.refuse(&Waiting::of(id, &ask));
            }
        }
        // When the process is gone there is nothing to remove.
        let _ = self
            .shared
            .with_links(|links| links.conversations.remove(&self.thread_id));
    }
}

impl Conversation for CodexConversation {
    fn show(&mut self, picture: String) {
        self.picture = Some(picture);
    }

    async fn send(&mut self, prompt: &str) -> Result<(), EngineError> {
        if lock(&self.turn_id).is_some() {
            return Err(EngineError::TurnInProgress);
        }
        let shown = std::mem::take(&mut self.shown);
        let mut input = vec![Input::Text { text: prompt }];
        input.extend(shown.iter().map(|path| Input::LocalImage { path }));
        if let Some(picture) = self.picture.take() {
            input.push(Input::Image {
                url: format!("data:image/jpeg;base64,{picture}"),
            });
        }
        let params = TurnParams {
            thread_id: &self.thread_id,
            input,
            effort: self.effort.as_deref(),
        };
        let started: TurnStarted = self.shared.call("turn/start", &params).await?;
        *lock(&self.turn_id) = Some(started.turn.id);
        Ok(())
    }

    /// The reply is not waited for: it would hold back the events of the turn, and a refusal only
    /// means the turn ended first, which shows in the message never becoming part of it.
    async fn steer(&mut self, id: &str, text: &str) -> Result<(), EngineError> {
        let Some(turn_id) = lock(&self.turn_id).clone() else {
            return Ok(());
        };
        let params = SteerParams {
            thread_id: &self.thread_id,
            expected_turn_id: &turn_id,
            client_user_message_id: id,
            input: [Input::Text { text }],
        };
        let line = encode(&Request {
            jsonrpc: None,
            id: self.shared.next_request.fetch_add(1, Ordering::Relaxed),
            method: "turn/steer",
            params: &params,
        })?;
        self.shared.writer.send(line).await
    }

    async fn next_event(&mut self) -> Result<EngineEvent, EngineError> {
        let current = lock(&self.turn_id).clone();
        let Some(current) = current else {
            return Err(EngineError::NoActiveTurn);
        };
        if let Some(text) = self.held.take() {
            return Ok(EngineEvent::Text(text));
        }
        loop {
            let Some(note) = self.notes.recv().await else {
                return Err(if lock(&self.shared.links).is_some() {
                    EngineError::ConsumerTooSlow
                } else {
                    self.shared.exited()
                });
            };
            // Leftovers of a turn that was already given up.
            if note.turn_id != current {
                if let NoteKind::Asked { id, ask } = note.kind {
                    self.shared.refuse(&Waiting::of(id, &ask));
                }
                continue;
            }
            if let Some(event) = self.apply(&current, note.kind) {
                return Ok(event);
            }
        }
    }

    async fn answer(&mut self, request: &str, verdict: Decision) -> Result<(), EngineError> {
        let Some(waiting) = self.asked.remove(request) else {
            return Ok(());
        };
        // Codex has no room for the reason of a refusal.
        let line = decision(&waiting.id, verdict == Decision::Allow)?;
        self.shared.writer.send(line).await
    }

    async fn reply(&mut self, request: &str, reply: ToolReply) -> Result<(), EngineError> {
        let Some(waiting) = self.asked.remove(request) else {
            return Ok(());
        };
        let line = tool_answer(&waiting.id, &reply)?;
        self.shared.writer.send(line).await
    }

    fn interrupt_handle(&self) -> InterruptHandle {
        InterruptHandle(InterruptTarget::Codex(CodexInterrupt {
            shared: Arc::clone(&self.shared),
            thread_id: self.thread_id.clone(),
            turn_id: Arc::clone(&self.turn_id),
        }))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CodexInterrupt {
    shared: Arc<Shared>,
    thread_id: String,
    turn_id: Arc<Mutex<Option<String>>>,
}

impl CodexInterrupt {
    pub(crate) async fn interrupt(&self) -> Result<bool, EngineError> {
        let turn_id = lock(&self.turn_id).clone();
        let Some(turn_id) = turn_id else {
            return Ok(false);
        };
        let params = InterruptParams {
            thread_id: &self.thread_id,
            turn_id: &turn_id,
        };
        let _: serde::de::IgnoredAny = self.shared.call("turn/interrupt", &params).await?;
        Ok(true)
    }
}

/// Works out the usage of each turn from the running total of the thread.
#[derive(Debug, Default)]
struct UsageMeter {
    total: TokenUsage,
    /// Total when the current turn began. Unknown until the first report, because a resumed
    /// thread starts with the usage of its past.
    turn_start: Option<TokenUsage>,
    /// What the last request read and wrote, and what the model reads at once.
    context: u64,
    window: u64,
}

impl UsageMeter {
    fn update(&mut self, usage: &ThreadUsage) {
        let last = TokenUsage::from(usage.last);
        self.context = last.input + last.cached_input + last.output;
        self.window = usage.window.unwrap_or_default().min(CONTEXT_CEILING.into());
        self.total = usage.total.into();
        self.turn_start
            .get_or_insert_with(|| subtract(self.total, usage.last.into()));
    }

    fn finish_turn(&mut self) -> TokenUsage {
        let Some(start) = self.turn_start else {
            return TokenUsage::default();
        };
        self.turn_start = Some(self.total);
        subtract(self.total, start)
    }
}

fn subtract(total: TokenUsage, part: TokenUsage) -> TokenUsage {
    TokenUsage {
        input: total.input.saturating_sub(part.input),
        cached_input: total.cached_input.saturating_sub(part.cached_input),
        output: total.output.saturating_sub(part.output),
    }
}

fn parse<'a, T: Deserialize<'a>>(json: &'a [u8]) -> Option<T> {
    serde_json::from_slice(json)
        // The line itself may hold private text, so only the reason is logged.
        .inspect_err(|error| tracing::warn!(%error, "skipped an unreadable message from Codex"))
        .ok()
}

#[derive(Serialize)]
struct ApprovalResult {
    decision: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolResult<'a> {
    content_items: Vec<ToolContent<'a>>,
    success: bool,
}

#[derive(Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum ToolContent<'a> {
    InputText { text: &'a str },
    InputImage { image_url: String },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InitializeParams {
    client_info: ClientInfo,
    capabilities: Capabilities,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Capabilities {
    experimental_api: bool,
}

#[derive(Serialize)]
struct ClientInfo {
    name: &'static str,
    title: &'static str,
    version: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThreadParams<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_id: Option<&'a str>,
    cwd: &'a Path,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model_provider: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    developer_instructions: Option<&'a str>,
    approval_policy: &'static str,
    /// Nobody but the person decides.
    approvals_reviewer: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    sandbox: Option<&'static str>,
    config: Value,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dynamic_tools: Vec<DynamicTool<'a>>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ephemeral: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DynamicTool<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    name: &'a str,
    description: &'a str,
    input_schema: &'a Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TurnParams<'a> {
    thread_id: &'a str,
    input: Vec<Input<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    effort: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SteerParams<'a> {
    thread_id: &'a str,
    /// Refused when another turn runs by then.
    expected_turn_id: &'a str,
    /// Comes back in the item of the message, when the turn takes it.
    client_user_message_id: &'a str,
    input: [Input<'a>; 1],
}

/// One thing of what a turn is given.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Input<'a> {
    Text {
        text: &'a str,
    },
    /// A picture of the disk, which the model sees without a tool that reads files.
    LocalImage {
        path: &'a Path,
    },
    /// One that is only shown, and is in no file.
    Image {
        url: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InterruptParams<'a> {
    thread_id: &'a str,
    turn_id: &'a str,
}

#[derive(Deserialize)]
struct ThreadOpened {
    thread: Thread,
}

#[derive(Deserialize)]
struct Thread {
    id: String,
}

#[derive(Deserialize)]
struct TurnStarted {
    turn: Turn,
}

#[derive(Debug, Deserialize)]
struct Turn {
    id: String,
    status: String,
    #[serde(default)]
    error: Option<TurnError>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeltaParams {
    thread_id: String,
    turn_id: String,
    #[serde(default)]
    item_id: String,
    delta: String,
}

impl DeltaParams {
    fn into_note(self, kind: impl FnOnce(String) -> NoteKind) -> (String, String, NoteKind) {
        (self.thread_id, self.turn_id, kind(self.delta))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemParams {
    thread_id: String,
    turn_id: String,
    item: Item,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TurnRef {
    thread_id: String,
    turn_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageParams {
    thread_id: String,
    turn_id: String,
    token_usage: ThreadUsage,
}

#[derive(Debug, Deserialize)]
struct ThreadUsage {
    last: CodexUsage,
    total: CodexUsage,
    #[serde(default, rename = "modelContextWindow")]
    window: Option<u64>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexUsage {
    /// Includes the cached tokens.
    input_tokens: u64,
    cached_input_tokens: u64,
    output_tokens: u64,
}

impl From<CodexUsage> for TokenUsage {
    fn from(usage: CodexUsage) -> Self {
        Self {
            input: usage.input_tokens.saturating_sub(usage.cached_input_tokens),
            cached_input: usage.cached_input_tokens,
            output: usage.output_tokens,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorParams {
    thread_id: String,
    turn_id: String,
    error: TurnError,
    will_retry: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TurnEndedParams {
    thread_id: String,
    turn: Turn,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TurnError {
    message: String,
    /// Either a plain code, or an object whose only key is the code.
    #[serde(default)]
    codex_error_info: Value,
}

impl TurnError {
    fn kind(&self) -> FailureKind {
        let (code, details) = match &self.codex_error_info {
            Value::String(code) => (code.as_str(), None),
            Value::Object(fields) => match fields.iter().next() {
                Some((code, details)) => (code.as_str(), Some(details)),
                None => return FailureKind::Other,
            },
            _ => return FailureKind::Other,
        };
        let http_status = details
            .and_then(|details| details.get("httpStatusCode"))
            .and_then(Value::as_u64);
        match (code, http_status) {
            ("unauthorized", _) | (_, Some(401)) => FailureKind::SignedOut,
            (
                "usageLimitExceeded"
                | "sessionBudgetExceeded"
                | "apiKeySpendLimitExceeded"
                | "projectSpendLimitExceeded"
                | "organizationSpendLimitExceeded"
                | "gatewaySpendLimitExceeded"
                | "rateLimitExceeded",
                _,
            )
            // 402 is what a service answers an account with no balance.
            | (_, Some(402 | 429)) => FailureKind::QuotaExceeded,
            ("serverOverloaded" | "internalServerError", _) | (_, Some(500..)) => {
                FailureKind::Overloaded
            }
            ("contextWindowExceeded", _) => FailureKind::ContextFull,
            _ => FailureKind::Other,
        }
    }
}

impl From<TurnError> for TurnFailure {
    fn from(error: TurnError) -> Self {
        Self {
            kind: error.kind(),
            message: error.message,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn kind(info: Value) -> FailureKind {
        TurnError {
            message: String::new(),
            codex_error_info: info,
        }
        .kind()
    }

    #[test]
    fn classifies_provider_errors() {
        let refused = json!({"responseStreamDisconnected": {"httpStatusCode": 401}});
        let failing = json!({"httpConnectionFailed": {"httpStatusCode": 503}});
        let unreachable = json!({"httpConnectionFailed": {"httpStatusCode": null}});

        assert_eq!(kind(json!("unauthorized")), FailureKind::SignedOut);
        assert_eq!(kind(refused), FailureKind::SignedOut);
        assert_eq!(
            kind(json!("usageLimitExceeded")),
            FailureKind::QuotaExceeded
        );
        assert_eq!(kind(failing), FailureKind::Overloaded);
        let no_balance = json!({"responseStreamDisconnected": {"httpStatusCode": 402}});
        assert_eq!(kind(no_balance), FailureKind::QuotaExceeded);
        assert_eq!(
            kind(json!("contextWindowExceeded")),
            FailureKind::ContextFull
        );
        assert_eq!(kind(unreachable), FailureKind::Other);
        assert_eq!(kind(json!(null)), FailureKind::Other);
    }

    #[test]
    fn a_resumed_thread_does_not_charge_its_past_to_the_first_turn() {
        let report = |total: u64, last: u64| {
            let usage = |tokens| CodexUsage {
                input_tokens: tokens,
                cached_input_tokens: 0,
                output_tokens: 0,
            };
            ThreadUsage {
                last: usage(last),
                total: usage(total),
                window: None,
            }
        };
        let mut meter = UsageMeter::default();

        meter.update(&report(1_010, 10));
        meter.update(&report(1_030, 20));
        assert_eq!(meter.finish_turn().input, 30);

        meter.update(&report(1_035, 5));
        assert_eq!(meter.finish_turn().input, 5);
    }

    #[tokio::test]
    async fn a_request_nobody_can_decide_is_refused() {
        let shared = Shared {
            writer: LineWriter::start(tokio::io::sink()),
            next_request: AtomicU64::new(1),
            links: Mutex::new(Some(Links::default())),
            exit: OnceLock::new(),
        };
        let id = RawValue::from_string("7".to_owned()).ok();
        let params = r#"{"threadId":"t","turnId":"u","itemId":"i"}"#;
        let answers: Vec<_> = [COMMAND_APPROVAL, CHANGE_APPROVAL, "something/new"]
            .into_iter()
            .filter_map(|method| ask(method, id.as_deref()?, params, &shared))
            .map(|line| String::from_utf8_lossy(&line).into_owned())
            .collect();

        let declined = "{\"id\":7,\"result\":{\"decision\":\"decline\"}}\n";
        assert_eq!(
            answers,
            [
                declined,
                declined,
                "{\"id\":7,\"error\":{\"code\":-32601,\"message\":\"not supported by this client\"}}\n",
            ]
        );
    }
}
