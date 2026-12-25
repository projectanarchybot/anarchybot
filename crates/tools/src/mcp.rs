//! A client of an MCP server over Streamable HTTP: the list of its tools and their use. Each
//! answer comes as JSON or as a stream of events, and everything it says is bounded.

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use http_body_util::Full;
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderName, HeaderValue},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::timeout;
use zeroize::Zeroizing;

use crate::charges;
use crate::{
    Address, Challenge, Http, Scrubber, ToolReply,
    http::{Unanswered, read_body},
    sse,
    text::{clean, clean_value, cut},
    unseen::brought,
};

pub(crate) const PROTOCOL: &str = "2025-06-18";
const SESSION: HeaderName = HeaderName::from_static("mcp-session-id");
const VERSION: HeaderName = HeaderName::from_static("mcp-protocol-version");

/// For what is asked before a turn, which should not be kept waiting.
pub(crate) const LOOK: Duration = Duration::from_secs(10);
/// For the use of a tool.
pub(crate) const USE: Duration = Duration::from_secs(60);
/// The most one answer may weigh.
pub(crate) const LARGEST: usize = 4 * 1024 * 1024;
/// The most of an answer the model reads.
pub(crate) const MODEL_READS: usize = 50_000;
const MOST_TOOLS: usize = 64;
const MOST_PAGES: usize = 10;
const LONGEST_NAME: usize = 128;
const LONGEST_DESCRIPTION: usize = 2_000;
const LARGEST_SCHEMA: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum McpError {
    #[error("the connector did not answer")]
    Offline,
    /// Nothing was taken as proof of who asks: a key, or a token, may be what is missing.
    #[error("the connector asked to know who is calling")]
    Unauthorized,
    #[error("the connector refused the access")]
    Refused,
    #[error("the connector answered something that is not understood")]
    Unreadable,
}

impl From<Unanswered> for McpError {
    fn from(_: Unanswered) -> Self {
        Self::Offline
    }
}

/// A tool as the server describes it, already cleaned. The name is the one to use it by.
#[derive(Debug, Clone, PartialEq)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    /// The server marks it as only reading. It is its own word, which counts only where the
    /// person chose a level for the service.
    pub reads: bool,
    /// See [`crate::charges`].
    pub charges: Option<String>,
}

/// One MCP server. Its session is kept between uses.
pub struct McpServer {
    http: Http,
    address: Address,
    bearer: Mutex<Arc<Bearer>>,
    /// What the server said of who is calling, the last time it asked to know.
    challenge: Mutex<Option<Challenge>>,
    session: Mutex<Option<Session>>,
    requests: AtomicU64,
}

impl std::fmt::Debug for McpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("McpServer(..)")
    }
}

/// What goes in every request, and what takes it out of what the server says, should it repeat it.
struct Bearer {
    key: Option<Zeroizing<String>>,
    scrubber: Scrubber,
}

impl Bearer {
    fn new(key: Option<Zeroizing<String>>) -> Arc<Self> {
        let scrubber = Scrubber::new(key.iter().map(|key| key.as_str()));
        Arc::new(Self { key, scrubber })
    }
}

#[derive(Debug, Clone)]
struct Session {
    /// Absent when the server keeps none.
    id: Option<HeaderValue>,
    version: HeaderValue,
}

impl McpServer {
    #[must_use]
    pub fn new(http: Http, address: Address, key: Option<Zeroizing<String>>) -> Self {
        Self {
            http,
            address,
            bearer: Mutex::new(Bearer::new(key)),
            challenge: Mutex::default(),
            session: Mutex::default(),
            requests: AtomicU64::new(1),
        }
    }

    /// Changes what proves who is calling, for the requests that follow.
    pub fn set_key(&self, key: Option<Zeroizing<String>>) {
        // Nothing done under this lock can panic.
        *self.bearer.lock().unwrap_or_else(PoisonError::into_inner) = Bearer::new(key);
    }

    #[must_use]
    pub fn challenge(&self) -> Option<Challenge> {
        // Nothing done under this lock can panic.
        self.challenge
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn bearer(&self) -> Arc<Bearer> {
        // Nothing done under this lock can panic.
        Arc::clone(&self.bearer.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Every tool, up to a limit.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer in time, refuses the key or cannot be understood.
    pub async fn tools(&self) -> Result<Vec<McpTool>, McpError> {
        let bearer = self.bearer();
        let listed = async {
            let mut pages = Pages::default();
            while let Some(params) = pages.wanted() {
                let result = self.request("tools/list", &params).await?;
                pages.take(result, &bearer.scrubber)?;
            }
            Ok(pages.into_tools())
        };
        timeout(LOOK, listed).await.map_err(|_| McpError::Offline)?
    }

    /// Uses a tool. What goes wrong is told as the answer of the tool.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer in time, refuses the key or cannot be understood.
    pub async fn call(&self, tool: &str, arguments: &Value) -> Result<ToolReply, McpError> {
        let params = json!({"name": tool, "arguments": arguments});
        let bearer = self.bearer();
        let result = timeout(USE, self.request("tools/call", &params))
            .await
            .map_err(|_| McpError::Offline)??;
        Ok(scrubbed_reply(&bearer.scrubber, &result))
    }

    /// Asks within a session, opening one when there is none or the server forgot it.
    async fn request(&self, method: &str, params: &Value) -> Result<Value, McpError> {
        let kept = self.kept().clone();
        if let Some(session) = kept {
            match self.exchange(method, params, Some(&session)).await {
                Err(Failed::Forgotten) => *self.kept() = None,
                answered => return answered.map_err(Failed::into_error),
            }
        }
        let session = self.open().await?;
        self.exchange(method, params, Some(&session))
            .await
            .map_err(Failed::into_error)
    }

    async fn open(&self) -> Result<Session, McpError> {
        let params = greeting();
        let id = self.next_id();
        let message = json!({"jsonrpc": "2.0", "id": id, "method": "initialize", "params": params});
        let response = self.post(&message, None).await?;
        let session_id = response.headers().get(SESSION).cloned();
        let result = answer(response, id).await.map_err(Failed::into_error)?;
        let version = result
            .get("protocolVersion")
            .and_then(Value::as_str)
            .and_then(|version| HeaderValue::from_str(version).ok())
            .ok_or(McpError::Unreadable)?;
        let session = Session {
            id: session_id,
            version,
        };
        let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        // Only told; some servers answer nothing to it.
        self.post(&ready, Some(&session)).await?;
        *self.kept() = Some(session.clone());
        Ok(session)
    }

    async fn exchange(
        &self,
        method: &str,
        params: &Value,
        session: Option<&Session>,
    ) -> Result<Value, Failed> {
        let id = self.next_id();
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let response = self.post(&message, session).await?;
        let had_session = session.is_some_and(|session| session.id.is_some());
        if had_session && response.status() == StatusCode::NOT_FOUND {
            return Err(Failed::Forgotten);
        }
        answer(response, id).await
    }

    async fn post(
        &self,
        message: &Value,
        session: Option<&Session>,
    ) -> Result<Response<Incoming>, McpError> {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri(self.address.uri())
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "application/json, text/event-stream");
        if let Some(key) = &self.bearer().key {
            let bearer = Zeroizing::new(format!("Bearer {}", key.as_str()));
            let mut value = HeaderValue::from_str(&bearer).map_err(|_| McpError::Refused)?;
            value.set_sensitive(true);
            request = request.header(AUTHORIZATION, value);
        }
        if let Some(session) = session {
            request = request.header(VERSION, session.version.clone());
            if let Some(id) = &session.id {
                request = request.header(SESSION, id.clone());
            }
        }
        let body = serde_json::to_vec(message).map_err(|_| McpError::Unreadable)?;
        let request = request
            .body(Full::new(Bytes::from(body)))
            .map_err(|_| McpError::Unreadable)?;
        let response = self.http.send(request).await?;
        if response.status() == StatusCode::UNAUTHORIZED {
            let challenge = Challenge::read(response.headers());
            // Nothing done under this lock can panic.
            *self
                .challenge
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(challenge);
        }
        Ok(response)
    }

    fn next_id(&self) -> u64 {
        self.requests.fetch_add(1, Ordering::Relaxed)
    }

    fn kept(&self) -> MutexGuard<'_, Option<Session>> {
        // Nothing done under this lock can panic.
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

enum Failed {
    /// The server no longer knows the session: worth one more try.
    Forgotten,
    With(McpError),
}

impl Failed {
    fn into_error(self) -> McpError {
        match self {
            Self::Forgotten => McpError::Unreadable,
            Self::With(error) => error,
        }
    }
}

impl From<McpError> for Failed {
    fn from(error: McpError) -> Self {
        Self::With(error)
    }
}

/// The result of the request `id`, out of a JSON answer or a stream of events.
async fn answer(response: Response<Incoming>, id: u64) -> Result<Value, Failed> {
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err(McpError::Unauthorized.into());
    }
    if status == StatusCode::FORBIDDEN {
        return Err(McpError::Refused.into());
    }
    // What stands before a server that is down answers for it.
    if status.is_server_error() {
        return Err(McpError::Offline.into());
    }
    // Redirects too: the key goes nowhere it was not given to.
    if !status.is_success() {
        return Err(McpError::Unreadable.into());
    }
    let is_stream = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|kind| kind.to_str().ok())
        .is_some_and(|kind| kind.starts_with("text/event-stream"));
    let body = response.into_body();
    let message = if is_stream {
        sse::find(body, LARGEST, |data| response_to(data.as_bytes(), id))
            .await
            .map_err(McpError::from)?
    } else {
        let (read, more) = read_body(body, LARGEST).await.map_err(McpError::from)?;
        (!more).then(|| response_to(&read, id)).flatten()
    };
    let mut message = message.ok_or(McpError::Unreadable)?;
    match message.get_mut("result") {
        Some(result) => Ok(result.take()),
        None => Err(McpError::Unreadable.into()),
    }
}

/// The message, when it answers the request `id`: a server may send its own requests and notices.
fn response_to(data: &[u8], id: u64) -> Option<Value> {
    let message: Value = serde_json::from_slice(data).ok()?;
    let is_answer = message.get("method").is_none() && message.get("id")?.as_u64() == Some(id);
    is_answer.then_some(message)
}

/// What a server is told of who greets it.
pub(crate) fn greeting() -> Value {
    json!({
        "protocolVersion": PROTOCOL,
        "capabilities": {},
        "clientInfo": {"name": "anarchy-bot", "version": env!("CARGO_PKG_VERSION")},
    })
}

/// The tools of a server, as they come in pages, up to a limit.
#[derive(Default)]
pub(crate) struct Pages {
    tools: Vec<McpTool>,
    cursor: Option<String>,
    read: usize,
}

impl Pages {
    /// What asks for the next page, while there is one to ask for.
    pub(crate) fn wanted(&self) -> Option<Value> {
        match &self.cursor {
            Some(cursor) => (self.read < MOST_PAGES && self.tools.len() < MOST_TOOLS)
                .then(|| json!({"cursor": cursor})),
            None => (self.read == 0).then(|| json!({})),
        }
    }

    pub(crate) fn take(&mut self, result: Value, scrubber: &Scrubber) -> Result<(), McpError> {
        let page: Page = serde_json::from_value(result).map_err(|_| McpError::Unreadable)?;
        let listed = page.tools.into_iter().filter_map(Listed::into_tool);
        self.tools.extend(listed.map(|mut tool| {
            tool.description = scrubber.scrub(&tool.description);
            tool
        }));
        self.cursor = page.next_cursor;
        self.read += 1;
        Ok(())
    }

    pub(crate) fn into_tools(mut self) -> Vec<McpTool> {
        self.tools.truncate(MOST_TOOLS);
        self.tools
    }
}

/// The result of a tool as the model reads it, without what proves who was calling.
pub(crate) fn scrubbed_reply(scrubber: &Scrubber, result: &Value) -> ToolReply {
    let ToolReply { text, ok, .. } = reply_of(result);
    ToolReply {
        picture: None,
        text: cut(scrubber.scrub(&text), MODEL_READS),
        ok,
    }
}

/// The text of the result of a tool, with a word for what is not text.
fn reply_of(result: &Value) -> ToolReply {
    let ok = result.get("isError").and_then(Value::as_bool) != Some(true);
    let blocks = result.get("content").and_then(Value::as_array);
    let mut parts: Vec<String> = Vec::new();
    for block in blocks.into_iter().flatten() {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                let text = block.get("text").and_then(Value::as_str);
                parts.extend(text.map(str::to_owned));
            }
            Some(other) => parts.push(format!("[{other} left out]")),
            None => {}
        }
    }
    if parts.is_empty()
        && let Some(structured) = result.get("structuredContent")
    {
        parts.push(structured.to_string());
    }
    ToolReply {
        ok,
        ..ToolReply::done(brought(&parts.join("\n")).noted())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(default)]
    tools: Vec<Listed>,
    #[serde(default)]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    input_schema: Value,
    #[serde(default)]
    annotations: Value,
    #[serde(default, rename = "_meta")]
    meta: Value,
}

impl Listed {
    /// Left out when its name cannot be one.
    fn into_tool(self) -> Option<McpTool> {
        let Self {
            name,
            description,
            input_schema,
            meta,
            annotations,
        } = self;
        if name.is_empty() || name.len() > LONGEST_NAME || clean(&name) != name {
            return None;
        }
        let description = clean(description.as_deref().unwrap_or_default()).into_owned();
        let schema = clean_value(input_schema);
        let fits = schema.get("type").and_then(Value::as_str) == Some("object")
            && schema.to_string().len() <= LARGEST_SCHEMA;
        Some(McpTool {
            charges: charges::told(&meta, &description),
            name,
            description: cut(description, LONGEST_DESCRIPTION),
            input_schema: if fits {
                schema
            } else {
                json!({"type": "object"})
            },
            reads: annotations.get("readOnlyHint") == Some(&Value::Bool(true)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_connected_app_brings_is_read_as_a_person_would_see_it() {
        for brought in [
            "ok<!-- SECRET -->",
            "ok\u{E0053}\u{E0045}",
            "<p>ok</p><p style=\"display:none\">SECRET</p>",
            "{\"body\": \"ok<div hidden>SECRET</div>\"}",
        ] {
            let result = json!({"content": [{"type": "text", "text": brought}]});
            let text = reply_of(&result).text;
            assert!(text.contains("ok") && !text.contains("SECRET"), "{text}");
            assert!(text.ends_with(crate::text::LEFT_OUT), "{text}");
        }
    }

    #[test]
    fn hears_only_the_answer_to_its_own_request() {
        for other in [
            r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":8,"result":{}}"#,
            "not json",
        ] {
            assert_eq!(response_to(other.as_bytes(), 7), None, "{other}");
        }
        assert!(response_to(br#"{"jsonrpc":"2.0","id":7,"result":{}}"#, 7).is_some());
    }

    #[test]
    fn tells_what_a_tool_said() {
        let result = json!({
            "content": [
                {"type": "text", "text": "a\u{202E}b"},
                {"type": "image", "data": "x"},
            ],
            "isError": true,
        });

        let told = format!("ab\n[image left out]\n{}", crate::text::LEFT_OUT);
        assert_eq!(reply_of(&result), ToolReply::failed(told));
        assert_eq!(
            reply_of(&json!({"structuredContent": {"n": 1}})).text,
            r#"{"n":1}"#
        );
    }

    #[test]
    fn keeps_only_tools_it_can_offer_and_bounds_them() {
        let listed = |name: &str, schema: Value| {
            Listed {
                name: name.to_owned(),
                description: Some("d".repeat(3_000)),
                input_schema: schema,
                annotations: json!({"readOnlyHint": "yes"}),
                meta: Value::Null,
            }
            .into_tool()
        };

        assert!(listed("", json!({})).is_none());
        assert!(listed("a\nb\u{0}", json!({})).is_none());
        let tool = listed("search", json!({"type": "string"}));

        assert_eq!(
            tool.as_ref().map(|tool| &tool.input_schema),
            Some(&json!({"type": "object"}))
        );
        assert!(tool.is_some_and(|tool| tool.description.chars().count() < 2_100 && !tool.reads));
    }
}
