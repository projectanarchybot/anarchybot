//! Codex, one `app-server` process for many conversations.
//!
//! A single task reads the process output and hands each event to the conversation it belongs to.

mod account;

use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::value::RawValue;
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::JoinHandle,
    time::timeout,
};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::{
    Conversation, EngineError, EngineEvent, ExitInfo, FailureKind, InterruptHandle, Launch,
    QuotaWindow, TokenUsage, TurnFailure, TurnOutcome, TurnStatus,
    conversation::InterruptTarget,
    lines::{LineWriter, encode},
    lock,
    process::CliProcess,
};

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
}

#[derive(Debug, Clone, Default)]
pub struct CodexOptions {
    pub model: Option<String>,
    pub instructions: Option<String>,
    /// A thread to continue, instead of starting a new one.
    pub resume: Option<String>,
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
    Text(String),
    Thinking(String),
    Usage(ThreadUsage),
    Error { error: TurnError, will_retry: bool },
    Ended(Turn),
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
        let process = CliProcess::spawn(launch, args)?;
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
        };

        let client = InitializeParams {
            client_info: ClientInfo {
                name: "anarchy",
                title: "anarchy",
                version: env!("CARGO_PKG_VERSION"),
            },
        };
        let _: serde::de::IgnoredAny = server.shared.call("initialize", &client).await?;
        let ready = encode(&Notification {
            method: "initialized",
        })?;
        server.shared.writer.send(ready).await?;
        Ok(server)
    }

    /// Opens a conversation that works in `cwd`, read-only and without asking for approvals.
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
        let params = ThreadParams {
            thread_id: options.resume.as_deref(),
            cwd,
            model: options.model.as_deref(),
            developer_instructions: options.instructions.as_deref(),
            approval_policy: "never",
            sandbox: "read-only",
        };
        let opened: ThreadOpened = self.shared.call(method, &params).await?;
        let thread_id = opened.thread.id;
        let (sender, notes) = mpsc::channel(EVENT_QUEUE);
        self.shared
            .with_links(|links| links.conversations.insert(thread_id.clone(), sender))?;
        Ok(CodexConversation {
            shared: Arc::clone(&self.shared),
            thread_id,
            notes,
            turn_id: Arc::default(),
            usage: UsageMeter::default(),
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
        let line = encode(&Request { id, method, params })?;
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

    /// Asks a turn to stop without waiting for the answer.
    fn request_interrupt(&self, thread_id: &str, turn_id: &str) -> Result<(), EngineError> {
        let line = encode(&Request {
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
        (Some(method), Some(id)) => answer(&method, id),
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

/// Answers a request from Codex. Nothing is ever approved here.
fn answer(method: &str, id: &RawValue) -> Option<Vec<u8>> {
    let encoded = match method {
        "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
            encode(&Answer {
                id,
                result: Some(Decision {
                    decision: "decline",
                }),
                error: None,
            })
        }
        _ => encode(&Answer {
            id,
            result: None,
            error: Some(RpcError {
                code: -32601,
                message: "not supported by this client".to_owned(),
            }),
        }),
    };
    encoded.ok()
}

fn notify(method: &str, params: &str, shared: &Shared, quota: &watch::Sender<Vec<QuotaWindow>>) {
    let params = params.as_bytes();
    let note = match method {
        "item/agentMessage/delta" => {
            parse(params).map(|delta: DeltaParams| delta.into_note(NoteKind::Text))
        }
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
        "turn/completed" => parse(params).map(|params: TurnEndedParams| {
            let turn_id = params.turn.id.clone();
            (params.thread_id, turn_id, NoteKind::Ended(params.turn))
        }),
        "account/rateLimits/updated" => {
            if let Some(params) = parse::<QuotaParams>(params) {
                quota.send_replace(params.rate_limits.into_windows());
            }
            None
        }
        _ => None,
    };
    let Some((thread_id, turn_id, kind)) = note else {
        return;
    };
    // While a line is being read the process is alive, so the links are there.
    let _ = shared.with_links(|links| {
        let Some(conversation) = links.conversations.get(&thread_id) else {
            return;
        };
        if conversation.try_send(TurnNote { turn_id, kind }).is_err() {
            tracing::warn!(thread_id, "dropped a conversation that stopped reading");
            links.conversations.remove(&thread_id);
        }
    });
}

/// One Codex thread.
#[derive(Debug)]
pub struct CodexConversation {
    shared: Arc<Shared>,
    thread_id: String,
    notes: mpsc::Receiver<TurnNote>,
    /// The running turn. Shared with the interrupt handles.
    turn_id: Arc<Mutex<Option<String>>>,
    usage: UsageMeter,
}

impl CodexConversation {
    /// The id that [`CodexOptions::resume`] takes to continue this conversation later.
    #[must_use]
    pub fn thread_id(&self) -> &str {
        &self.thread_id
    }

    fn end_turn(&mut self, status: TurnStatus) -> EngineEvent {
        lock(&self.turn_id).take();
        EngineEvent::Done(TurnOutcome {
            status,
            usage: self.usage.finish_turn(),
            cost_usd: None,
        })
    }

    /// Turns a note about `turn_id`, the running turn, into an event.
    fn apply(&mut self, turn_id: &str, kind: NoteKind) -> Option<EngineEvent> {
        match kind {
            NoteKind::Text(text) => Some(EngineEvent::Text(text)),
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
        // When the process is gone there is nothing to remove.
        let _ = self
            .shared
            .with_links(|links| links.conversations.remove(&self.thread_id));
    }
}

impl Conversation for CodexConversation {
    async fn send(&mut self, prompt: &str) -> Result<(), EngineError> {
        if lock(&self.turn_id).is_some() {
            return Err(EngineError::TurnInProgress);
        }
        let params = TurnParams {
            thread_id: &self.thread_id,
            input: [TextInput {
                kind: "text",
                text: prompt,
            }],
        };
        let started: TurnStarted = self.shared.call("turn/start", &params).await?;
        *lock(&self.turn_id) = Some(started.turn.id);
        Ok(())
    }

    async fn next_event(&mut self) -> Result<EngineEvent, EngineError> {
        let current = lock(&self.turn_id).clone();
        let Some(current) = current else {
            return Err(EngineError::NoActiveTurn);
        };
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
                continue;
            }
            if let Some(event) = self.apply(&current, note.kind) {
                return Ok(event);
            }
        }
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
}

impl UsageMeter {
    fn update(&mut self, usage: &ThreadUsage) {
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
struct Request<'a, P> {
    id: u64,
    method: &'static str,
    params: &'a P,
}

#[derive(Serialize)]
struct Notification {
    method: &'static str,
}

#[derive(Serialize)]
struct Answer<'a> {
    id: &'a RawValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Decision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<RpcError>,
}

#[derive(Serialize)]
struct Decision {
    decision: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InitializeParams {
    client_info: ClientInfo,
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
    developer_instructions: Option<&'a str>,
    approval_policy: &'static str,
    sandbox: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TurnParams<'a> {
    thread_id: &'a str,
    input: [TextInput<'a>; 1],
}

#[derive(Serialize)]
struct TextInput<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InterruptParams<'a> {
    thread_id: &'a str,
    turn_id: &'a str,
}

#[derive(Deserialize)]
struct Incoming<'a> {
    #[serde(borrow, default)]
    id: Option<&'a RawValue>,
    #[serde(default)]
    method: Option<String>,
    #[serde(borrow, default)]
    params: Option<&'a RawValue>,
    #[serde(borrow, default)]
    result: Option<&'a RawValue>,
    #[serde(default)]
    error: Option<RpcError>,
}

#[derive(Debug, Serialize, Deserialize)]
struct RpcError {
    code: i64,
    message: String,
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
    delta: String,
}

impl DeltaParams {
    fn into_note(self, kind: impl FnOnce(String) -> NoteKind) -> (String, String, NoteKind) {
        (self.thread_id, self.turn_id, kind(self.delta))
    }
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
    codex_error_info: serde_json::Value,
}

impl TurnError {
    fn kind(&self) -> FailureKind {
        let (code, details) = match &self.codex_error_info {
            serde_json::Value::String(code) => (code.as_str(), None),
            serde_json::Value::Object(fields) => match fields.iter().next() {
                Some((code, details)) => (code.as_str(), Some(details)),
                None => return FailureKind::Other,
            },
            _ => return FailureKind::Other,
        };
        let http_status = details
            .and_then(|details| details.get("httpStatusCode"))
            .and_then(serde_json::Value::as_u64);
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
            | (_, Some(429)) => FailureKind::QuotaExceeded,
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuotaParams {
    rate_limits: RateLimits,
}

#[derive(Deserialize)]
struct RateLimits {
    #[serde(default)]
    primary: Option<RateLimitWindow>,
    #[serde(default)]
    secondary: Option<RateLimitWindow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RateLimitWindow {
    used_percent: f64,
    #[serde(default)]
    window_duration_mins: Option<u64>,
    #[serde(default)]
    resets_at: Option<u64>,
}

impl RateLimits {
    fn into_windows(self) -> Vec<QuotaWindow> {
        [self.primary, self.secondary]
            .into_iter()
            .flatten()
            .map(|window| QuotaWindow {
                minutes: window.window_duration_mins,
                used_percent: window.used_percent,
                resets_at: window.resets_at,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn kind(info: serde_json::Value) -> FailureKind {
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
            }
        };
        let mut meter = UsageMeter::default();

        meter.update(&report(1_010, 10));
        meter.update(&report(1_030, 20));
        assert_eq!(meter.finish_turn().input, 30);

        meter.update(&report(1_035, 5));
        assert_eq!(meter.finish_turn().input, 5);
    }

    #[test]
    fn never_approves_a_request() {
        let id = RawValue::from_string("7".to_owned()).ok();
        let answers: Vec<_> = ["item/commandExecution/requestApproval", "something/new"]
            .into_iter()
            .filter_map(|method| answer(method, id.as_deref()?))
            .map(|line| String::from_utf8_lossy(&line).into_owned())
            .collect();

        assert_eq!(
            answers,
            [
                "{\"id\":7,\"result\":{\"decision\":\"decline\"}}\n",
                "{\"id\":7,\"error\":{\"code\":-32601,\"message\":\"not supported by this client\"}}\n",
            ]
        );
    }
}
