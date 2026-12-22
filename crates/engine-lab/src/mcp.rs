//! An MCP server that behaves well and badly, each way at its own path, and an address that
//! tells back what it was sent.

use std::{
    net::Ipv4Addr,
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
    routing::{any, post},
};
use serde_json::{Value, json};
use tokio::{net::TcpListener, task::JoinHandle};

/// What the server received: the path and the `authorization` of each request.
type Seen = Arc<Mutex<Vec<(String, String)>>>;

#[derive(Debug, Clone, Default)]
struct Shared {
    seen: Seen,
    down: Arc<AtomicBool>,
}

const SESSION: &str = "session-1";

/// Listening on this machine until dropped.
#[derive(Debug)]
pub struct FakeMcp {
    origin: String,
    shared: Shared,
    serving: JoinHandle<()>,
}

impl Drop for FakeMcp {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

impl FakeMcp {
    /// # Errors
    ///
    /// Fails when no port can be had.
    pub async fn start() -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let origin = format!("http://{}", listener.local_addr()?);
        let shared = Shared::default();
        let router = Router::new()
            .route("/echo", any(echo))
            .route("/{way}", post(serve))
            .with_state(shared.clone());
        let serving = tokio::spawn(async move {
            // Ends only when aborted.
            let _ = axum::serve(listener, router).await;
        });
        Ok(Self {
            origin,
            shared,
            serving,
        })
    }

    /// The address of one way of behaving: `json`, `sse`, `locked`, `slow`, `big`, `moved`, or
    /// `echo`, which is not an MCP server.
    #[must_use]
    pub fn address(&self, way: &str) -> String {
        format!("{}/{way}", self.origin)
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
    State(Shared { seen, down }): State<Shared>,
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
    let Ok(message) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(id) = message.get("id") else {
        return StatusCode::ACCEPTED.into_response();
    };
    let method = message["method"].as_str().unwrap_or_default();
    let session = headers.get("mcp-session-id");
    if method != "initialize" && session.is_none_or(|session| session != SESSION) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let result = answer(&way, method, &message["params"]);
    let answer = json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string();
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

/// Two tools, listed one to a page: `say` answers with its text and `fail` with an error.
fn answer(way: &str, method: &str, params: &Value) -> Value {
    let tool = |name: &str| {
        let schema = json!({"type": "object", "properties": {"text": {"type": "string"}}});
        json!({"name": name, "description": "Says.", "inputSchema": schema})
    };
    match method {
        "initialize" => json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}}),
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
