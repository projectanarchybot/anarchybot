//! Where other programs ask the bots, by the protocol of tools (MCP) over HTTP, with a key.
//!
//! The key is all that lets them in, and it lets them in nowhere else. There is nothing here until
//! the person makes one.

use std::{sync::Arc, time::Duration};

use anarchy_core::CoreError;
use anarchy_engine::{OfferedTool, ToolReply, answer_as_tools, text_property, tool_result};
use anarchy_store::{AppAnswer, AppKey};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use tokio::time::{Instant, timeout_at};

use crate::{App, access, calls};

/// What a key begins with, which tells it from other secrets.
pub(crate) const KEY_PREFIX: &str = "anb-";
/// How long one request waits for an answer before saying it is still coming.
const WAITS: Duration = Duration::from_secs(50);
const STILL: &str = "Still being answered. Ask for it with `read` and this number:";
const REFUSED: &str = "Refused: this app may not do that.";

/// A new key, shown once, and what is kept of it.
pub(crate) fn new_key() -> anyhow::Result<(String, Vec<u8>)> {
    let key = format!("{KEY_PREFIX}{}", access::random_hex::<32>()?);
    let hash = access::hash(&key).to_vec();
    Ok((key, hash))
}

/// `POST /mcp`, with the key as a bearer.
pub(crate) async fn mcp(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let key = bearer(&headers).filter(|key| key.starts_with(KEY_PREFIX));
    let Some(hash) = key.map(|key| access::hash(key).to_vec()) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let key = match app.core.app_key(hash.clone()).await {
        Ok(Some(key)) => key,
        Ok(None) => return StatusCode::UNAUTHORIZED.into_response(),
        Err(error) => return failed(&error),
    };
    if let Err(refusal) = calls::limited(&app, &key.id) {
        return refusal;
    }
    let Ok(message) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let method = message["method"].as_str().unwrap_or_default();
    // What asks for no answer, gets none.
    let Some(id) = message.get("id") else {
        return StatusCode::ACCEPTED.into_response();
    };
    let params = &message["params"];
    let result = match answer_as_tools(method, params, &offered(), |_, _| {}) {
        Some(result) => result,
        None => {
            let arguments = &params["arguments"];
            let name = params["name"].as_str().unwrap_or_default();
            match used(&app, key, &hash, name, arguments).await {
                Ok(reply) => tool_result(reply),
                Err(error) => return failed(&error),
            }
        }
    };
    Json(json!({"jsonrpc": "2.0", "id": id, "result": result})).into_response()
}

/// What whoever asks shows: the key of an app, or what another server of the account was given.
pub(crate) fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

pub(crate) fn failed(error: &CoreError) -> Response {
    tracing::error!(
        error = error as &dyn std::error::Error,
        "could not answer an app"
    );
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

fn offered() -> [OfferedTool; 3] {
    [
        OfferedTool::new("bots", "The bots this key may ask.", &[], &[]),
        OfferedTool::new(
            "ask",
            "Asks a bot something and reads its answer. It only reads: it changes nothing.",
            &[
                ("bot", text_property("The name of the bot.")),
                ("message", text_property("What to ask.")),
            ],
            &["bot", "message"],
        ),
        OfferedTool::new(
            "read",
            "Reads the answer to what was asked before.",
            &[("number", json!({"type": "integer"}))],
            &["number"],
        ),
    ]
}

async fn used(
    app: &App,
    key: AppKey,
    hash: &[u8],
    name: &str,
    arguments: &Value,
) -> Result<ToolReply, CoreError> {
    match name {
        "bots" => {
            let bots = app.core.app_bots(&key).await?;
            let names: Vec<_> = bots.iter().map(|bot| bot.profile.name.as_str()).collect();
            Ok(ToolReply::done(names.join("\n")))
        }
        "ask" => {
            let (asked, text) = (arguments["bot"].as_str(), arguments["message"].as_str());
            let (Some(asked), Some(text)) = (asked, text) else {
                return Ok(ToolReply::failed("Say which bot, and what."));
            };
            // Among those of the key: a name is one only for who sees the bots.
            let bots = app.core.app_bots(&key).await?;
            let bot = bots
                .into_iter()
                .find(|bot| bot.profile.name.eq_ignore_ascii_case(asked))
                .map(|bot| bot.id);
            let ending = app.core.turns_ending();
            let done = app
                .core
                .ask_for_app(key.clone(), bot.clone(), text.to_owned());
            let done = match done.await {
                Ok(done) => done,
                Err(CoreError::Invalid(why)) => return Ok(ToolReply::failed(why)),
                Err(error) => return Err(error),
            };
            let reply = awaited(app, &key.id, done.number, ending).await?;
            // A key that ended while the bot answered hears nothing of it.
            if app.core.app_key(hash.to_vec()).await?.is_none() {
                if let Some(bot) = bot {
                    app.core.stop(done.conversation_id, bot).await?;
                }
                return Ok(ToolReply::failed("This key has ended."));
            }
            Ok(reply)
        }
        "read" => {
            let Some(number) = arguments["number"].as_i64() else {
                return Ok(ToolReply::failed("Say the number."));
            };
            match app.core.app_answer(key.id, number).await {
                Ok(answer) => Ok(told(answer, number)),
                Err(CoreError::Store(_)) => Ok(ToolReply::failed("There is no such request.")),
                Err(error) => Err(error),
            }
        }
        _ => Ok(ToolReply::failed("There is no such tool.")),
    }
}

/// Waits for the answer as long as one request may.
async fn awaited(
    app: &App,
    key: &str,
    number: i64,
    mut ending: tokio::sync::watch::Receiver<()>,
) -> Result<ToolReply, CoreError> {
    let until = Instant::now() + WAITS;
    loop {
        let answer = app.core.app_answer(key.to_owned(), number).await?;
        if answer != AppAnswer::Working || timeout_at(until, ending.changed()).await.is_err() {
            return Ok(told(answer, number));
        }
    }
}

fn told(answer: AppAnswer, number: i64) -> ToolReply {
    match answer {
        AppAnswer::Working => ToolReply::done(format!("{STILL} {number}")),
        AppAnswer::Done(text) => ToolReply::done(text),
        AppAnswer::Refused => ToolReply::failed(REFUSED),
        AppAnswer::Failed => ToolReply::failed("The bot could not answer."),
    }
}
