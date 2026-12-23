//! The real Codex answered by a service that only speaks Chat Completions, imitated here, through
//! our translator: tools of both kinds, a long answer, a stream that breaks and refusals.

use std::{
    net::Ipv4Addr,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use anarchy_engine::{
    Conversation, Decision, EngineEvent, Launch, OfferedTool, ToolReply, TurnStatus,
    codex::{
        CodexAccess, CodexConversation, CodexOptions, CodexProvider, CodexServer, PROVIDER_KEY,
        clean_home,
    },
    text_property,
};
use anarchy_tools::{Address, Http, Translator};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use futures_util::stream;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::report;

const KEY: &str = "trial-key";
const WORDS: usize = 3_000;
/// The names Codex may give to what runs commands, and the field each takes one in.
const SHELLS: [&str; 4] = ["exec_command", "shell_command", "shell", "local_shell"];

/// What the imitated service was asked.
type Asked = Arc<Mutex<Vec<Value>>>;

fn lock(asked: &Asked) -> MutexGuard<'_, Vec<Value>> {
    asked.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the person said last, of a request of Chat Completions.
fn said(request: &Value) -> String {
    let messages = request["messages"].as_array().into_iter().flatten();
    let last = messages.filter(|message| message["role"] == "user").last();
    last.map(|message| message["content"].to_string())
        .unwrap_or_default()
}

fn stream_of(chunks: Vec<Value>, done: bool) -> Response {
    let mut events: Vec<String> = chunks
        .into_iter()
        .map(|chunk| format!("data: {chunk}\n\n"))
        .collect();
    if done {
        events.push("data: [DONE]\n\n".to_owned());
    }
    let events = stream::iter(events.into_iter().map(Ok::<_, std::io::Error>));
    let kind = [(header::CONTENT_TYPE, "text/event-stream")];
    (kind, Body::from_stream(events)).into_response()
}

fn delta(delta: Value, finish: Option<&str>) -> Value {
    json!({"choices": [{"index": 0, "delta": delta, "finish_reason": finish}]})
}

fn text(pieces: impl IntoIterator<Item = String>) -> Response {
    let mut chunks: Vec<Value> = pieces
        .into_iter()
        .map(|piece| delta(json!({"content": piece}), None))
        .collect();
    chunks.push(delta(json!({}), Some("stop")));
    chunks.push(json!({"choices": [], "usage": {"prompt_tokens": 7, "completion_tokens": 5}}));
    stream_of(chunks, true)
}

fn call(name: &str, arguments: &Value) -> Response {
    let call = json!({"index": 0, "id": "call_1", "type": "function",
        "function": {"name": name, "arguments": arguments.to_string()}});
    let first = delta(json!({"tool_calls": [call]}), None);
    stream_of(vec![first, delta(json!({}), Some("tool_calls"))], true)
}

/// A command for whatever shell the request offers.
fn command(request: &Value) -> Option<Response> {
    let tools = request["tools"].as_array()?;
    let shell = SHELLS.iter().find_map(|name| {
        tools
            .iter()
            .find(|tool| tool["function"]["name"] == *name)
            .map(|tool| &tool["function"])
    })?;
    let fields = &shell["parameters"]["properties"];
    let line = "echo translated";
    let arguments = if !fields["cmd"].is_null() {
        json!({"cmd": line})
    } else if fields["command"]["type"] == "array" {
        json!({"command": ["sh", "-c", line]})
    } else {
        json!({"command": line})
    };
    Some(call(shell["name"].as_str()?, &arguments))
}

async fn answer(
    State(asked): State<Asked>,
    headers: HeaderMap,
    Json(request): Json<Value>,
) -> Response {
    let user = said(&request);
    let times = {
        let mut asked = lock(&asked);
        asked.push(request.clone());
        asked.iter().filter(|one| said(one) == user).count()
    };
    let key = headers.get(header::AUTHORIZATION);
    if key.is_none_or(|key| *key != format!("Bearer {KEY}")) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let last = request["messages"].as_array().and_then(|all| all.last());
    if let Some(result) = last.filter(|last| last["role"] == "tool") {
        return text([format!("done: {}", result["content"])]);
    }
    let refuse = |status: StatusCode, code: &str| {
        let error = json!({"error": {"message": "refused by the trial", "type": code,
            "code": code}});
        (status, Json(error)).into_response()
    };
    if user.contains("run it") {
        command(&request).unwrap_or_else(|| text(["no shell was offered".to_owned()]))
    } else if user.contains("note it") {
        call("note", &json!({"text": "kept"}))
    } else if user.contains("go long") {
        text((0..WORDS).map(|n| format!("w{n} ")))
    } else if user.contains("break once") && times == 1 {
        stream_of(vec![delta(json!({"content": "half"}), None)], false)
    } else if user.contains("be limited") {
        refuse(StatusCode::TOO_MANY_REQUESTS, "rate_limit_exceeded")
    } else if user.contains("fail") {
        refuse(StatusCode::INTERNAL_SERVER_ERROR, "server_error")
    } else {
        text(["whole".to_owned()])
    }
}

/// One turn, saying yes to what is asked. Returns the answer, how it ended and how many times it
/// was asked.
async fn turn(
    conversation: &mut CodexConversation,
    prompt: &str,
) -> Result<(String, TurnStatus, usize)> {
    let started = Instant::now();
    conversation.send(prompt).await?;
    let (mut answered, mut asked) = (String::new(), 0);
    loop {
        match conversation.next_event().await? {
            EngineEvent::Text(piece) => answered.push_str(&piece),
            EngineEvent::Permission { request, .. } => {
                asked += 1;
                conversation.answer(&request, Decision::Allow).await?;
            }
            EngineEvent::ToolRequest { request, call } => {
                ensure!(call.tool == "note", "used {}", call.tool);
                asked += 1;
                let noted = ToolReply::done("noted");
                conversation.reply(&request, noted).await?;
            }
            EngineEvent::Done(outcome) => {
                report(&format!("translated: {prompt}"), started.elapsed());
                return Ok((answered, outcome.status, asked));
            }
            _ => {}
        }
    }
}

pub(crate) async fn run(program: &Path) -> Result<()> {
    let asked = Asked::default();
    let routes = Router::new()
        .route("/v1/chat/completions", post(answer))
        .with_state(Arc::clone(&asked));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let service = format!("http://{}/v1", listener.local_addr()?);
    tokio::spawn(async move { axum::serve(listener, routes).await });
    let translator = Translator::start(Http::new()?).await?;

    let home = tempfile::tempdir()?;
    clean_home(home.path())?;
    let folder = tempfile::tempdir()?;
    let mut launch = Launch::new(program, folder.path());
    launch.env.push(("CODEX_HOME".into(), home.path().into()));
    launch.env.push((PROVIDER_KEY.into(), KEY.into()));
    let server = CodexServer::start(&launch).await?;
    let provider = CodexProvider {
        name: "Trial".to_owned(),
        base_url: translator.address_for("trial", Address::parse(&service)?),
        has_key: true,
    };
    let note = OfferedTool::new(
        "note",
        "Keeps a note.",
        &[("text", text_property("What to keep."))],
        &["text"],
    );
    let options = CodexOptions {
        model: Some("trial-model".to_owned()),
        access: CodexAccess::AskEverything,
        shell: true,
        offered: [note].into(),
        provider: Some(provider),
        ..CodexOptions::default()
    };
    let mut conversation = server.open(folder.path(), &options).await?;
    let tried = trial(&mut conversation).await;
    if tried.is_err() {
        // What Codex said to it shows why.
        for request in lock(&asked).iter().rev().take(2) {
            println!("asked: {request}");
        }
    }
    server.shutdown().await;
    tried
}

async fn trial(conversation: &mut CodexConversation) -> Result<()> {
    let completed = TurnStatus::Completed;

    let (answered, status, asked) = turn(conversation, "say hello").await?;
    ensure!(
        answered == "whole" && status == completed,
        "{answered:?} {status:?}"
    );
    ensure!(asked == 0, "asked {asked} times");

    let (answered, status, asked) = turn(conversation, "run it").await?;
    ensure!(
        answered.starts_with("done:") && status == completed,
        "{answered:?} {status:?}"
    );
    ensure!(asked >= 1, "a command ran without asking");

    let (answered, status, asked) = turn(conversation, "note it").await?;
    ensure!(
        answered.contains("noted") && status == completed,
        "{answered:?} {status:?}"
    );
    ensure!(asked == 1, "asked {asked} times");

    let (answered, status, _) = turn(conversation, "go long").await?;
    let words = answered.split_whitespace().count();
    ensure!(
        words == WORDS && status == completed,
        "{words} words, {status:?}"
    );

    let (answered, status, _) = turn(conversation, "break once").await?;
    ensure!(
        answered.ends_with("whole") && status == completed,
        "{answered:?} {status:?}"
    );

    for refused in ["be limited", "fail"] {
        let (_, status, _) = turn(conversation, refused).await?;
        let TurnStatus::Failed(failure) = status else {
            bail!("{refused}: {status:?}");
        };
        println!("{refused}: {:?} {}", failure.kind, failure.message);
    }

    let (answered, status, _) = turn(conversation, "say hello again")
        .await
        .context("after a refusal")?;
    ensure!(
        answered == "whole" && status == completed,
        "{answered:?} {status:?}"
    );
    Ok(())
}
