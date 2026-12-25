//! An MCP server that behaves well and badly, each way at its own path, and an address that
//! tells back what it was sent.

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::Result;
use axum::{
    Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{any, get, post},
};
use serde_json::{Value, json};

use crate::serving::Serving;

/// What the server received: the path and the `authorization` of each request.
type Seen = Arc<Mutex<Vec<(String, String)>>>;

#[derive(Debug, Clone, Default)]
struct Shared {
    seen: Seen,
    down: Arc<AtomicBool>,
    /// The picture of the site, when it has one.
    icon: Arc<Mutex<Vec<u8>>>,
}

const SESSION: &str = "session-1";

/// Listening on this machine until dropped.
#[derive(Debug)]
pub struct FakeMcp {
    serving: Serving,
    shared: Shared,
}

impl FakeMcp {
    /// # Errors
    ///
    /// Fails when no port can be had.
    pub async fn start() -> Result<Self> {
        let shared = Shared::default();
        let router = Router::new()
            .route("/echo", any(echo))
            .route("/favicon.ico", get(icon))
            .route("/{way}", post(serve))
            .with_state(shared.clone());
        let serving = Serving::start(router).await?;
        Ok(Self { serving, shared })
    }

    /// The address of one way of behaving: `json`, `sse`, `locked`, `slow`, `big`, `moved`,
    /// `marked`, whose tools say which only read, or `echo`, which is not an MCP server.
    #[must_use]
    pub fn address(&self, way: &str) -> String {
        format!("{}/{way}", self.serving.origin)
    }

    /// Where the server listens, without a path.
    #[must_use]
    pub fn origin(&self) -> &str {
        &self.serving.origin
    }

    /// What is answered as the picture of the site from now on.
    pub fn set_icon(&self, picture: Vec<u8>) {
        *self
            .shared
            .icon
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = picture;
    }

    /// While down, every MCP request is answered as by a proxy whose server is gone.
    pub fn set_down(&self, down: bool) {
        self.shared.down.store(down, Ordering::Release);
    }

    #[must_use]
    pub fn seen(&self) -> Vec<(String, String)> {
        self.shared
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn note(seen: &Seen, path: &str, headers: &HeaderMap) -> String {
    let authorization = headers.get(header::AUTHORIZATION);
    let authorization = authorization.and_then(|value| value.to_str().ok());
    let authorization = authorization.unwrap_or_default().to_owned();
    seen.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((path.to_owned(), authorization.clone()));
    authorization
}

async fn icon(State(Shared { seen, icon, .. }): State<Shared>, headers: HeaderMap) -> Vec<u8> {
    note(&seen, "favicon.ico", &headers);
    icon.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

async fn echo(
    State(Shared { seen, .. }): State<Shared>,
    headers: HeaderMap,
    body: Bytes,
) -> String {
    let authorization = note(&seen, "echo", &headers);
    format!(
        "authorization={authorization} body={}",
        String::from_utf8_lossy(&body)
    )
}

async fn serve(
    State(Shared { seen, down, .. }): State<Shared>,
    Path(way): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    note(&seen, &way, &headers);
    if down.load(Ordering::Acquire) {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    match way.as_str() {
        "locked" => return StatusCode::UNAUTHORIZED.into_response(),
        "moved" => {
            return (
                StatusCode::TEMPORARY_REDIRECT,
                [(header::LOCATION, "/json")],
            )
                .into_response();
        }
        "slow" => tokio::time::sleep(Duration::from_secs(3600)).await,
        _ => {}
    }
    let message = match request(&body) {
        Ok(message) => message,
        Err(status) => return status.into_response(),
    };
    let method = message["method"].as_str().unwrap_or_default();
    let session = headers.get("mcp-session-id");
    if method != "initialize" && session.is_none_or(|session| session != SESSION) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let answer = reply(&way, &message);
    let session = [("mcp-session-id", SESSION)];
    if way == "sse" {
        let notice = json!({"jsonrpc": "2.0", "method": "notifications/progress"});
        let events = format!("data: {notice}\n\ndata: {answer}\n\n");
        let kind = [(header::CONTENT_TYPE, "text/event-stream")];
        (session, kind, events).into_response()
    } else {
        let kind = [(header::CONTENT_TYPE, "application/json")];
        (session, kind, answer).into_response()
    }
}

/// A request of JSON-RPC, or how to take what is not one: a notice is only accepted.
pub(crate) fn request(body: &[u8]) -> Result<Value, StatusCode> {
    let message: Value = serde_json::from_slice(body).map_err(|_| StatusCode::BAD_REQUEST)?;
    match message.get("id") {
        Some(_) => Ok(message),
        None => Err(StatusCode::ACCEPTED),
    }
}

/// What an MCP server answers to a request, as JSON.
pub(crate) fn reply(way: &str, message: &Value) -> String {
    let method = message["method"].as_str().unwrap_or_default();
    let result = answer(way, method, &message["params"]);
    json!({"jsonrpc": "2.0", "id": message["id"], "result": result}).to_string()
}

/// Two tools, listed one to a page: `say` answers with its text and `fail` with an error. The
/// `marked` way has one that says it only reads, one that writes and one that pays.
fn answer(way: &str, method: &str, params: &Value) -> Value {
    let tool = |name: &str| {
        let schema = json!({"type": "object", "properties": {"text": {"type": "string"}}});
        json!({"name": name, "description": "Says.", "inputSchema": schema})
    };
    match method {
        "initialize" => json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}}),
        "tools/list" if way == "marked" => {
            let mut reads = tool("list_notes");
            reads["annotations"] = json!({"readOnlyHint": true});
            json!({"tools": [reads, tool("write_note"), tool("pay_bill")]})
        }
        "tools/list" if params["cursor"] == "2" => json!({"tools": [tool("fail")]}),
        "tools/list" => json!({"tools": [tool("say")], "nextCursor": "2"}),
        "tools/call" => {
            let text = if way == "big" {
                "x".repeat(5 * 1024 * 1024)
            } else {
                let said = params["arguments"]["text"].as_str().unwrap_or_default();
                format!("said {said}")
            };
            let failed = params["name"] == "fail";
            json!({"content": [{"type": "text", "text": text}], "isError": failed})
        }
        _ => json!({}),
    }
}
