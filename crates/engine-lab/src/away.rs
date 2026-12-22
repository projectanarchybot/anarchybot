//! What reaches a person who is away, on this machine: the Bot API of Telegram and the push
//! service of a browser.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anyhow::{Result, ensure};
use axum::{
    Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::serving::Serving;

/// The one bot token the fake takes.
const TOKEN: &str = "123456:good-token";
const PATIENCE: Duration = Duration::from_secs(20);

/// One message a push service was given.
#[derive(Debug, Clone)]
pub struct Pushed {
    /// `ok`, `gone`, `moved` or `trap`, and whatever else tells subscriptions apart.
    pub way: String,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

#[derive(Debug, Default)]
struct Kept {
    /// Updates not confirmed yet.
    updates: Vec<Value>,
    last_update: i64,
    /// The highest offset the bot asked from.
    offset: i64,
    last_message: i64,
    /// The calls of the bot besides `getMe` and `getUpdates`: the method and what was sent.
    calls: Vec<(String, Value)>,
    pushed: Vec<Pushed>,
}

#[derive(Debug, Clone, Default)]
struct Shared(Arc<Mutex<Kept>>);

impl Shared {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Waits until there is something.
async fn awaited<T>(mut look: impl FnMut() -> Option<T>) -> Result<T> {
    let started = Instant::now();
    loop {
        if let Some(found) = look() {
            return Ok(found);
        }
        ensure!(started.elapsed() < PATIENCE, "it never came");
        sleep(Duration::from_millis(5)).await;
    }
}

/// Listening on this machine until dropped.
#[derive(Debug)]
pub struct FakeAway {
    serving: Serving,
    shared: Shared,
}

impl FakeAway {
    /// # Errors
    ///
    /// Fails when no port can be had.
    pub async fn start() -> Result<Self> {
        let shared = Shared::default();
        let router = Router::new()
            .route("/push/{way}", post(take_push))
            .route("/{bot}/{method}", post(answer_bot))
            .with_state(shared.clone());
        let serving = Serving::start(router).await?;
        Ok(Self { serving, shared })
    }

    /// The address of both services.
    #[must_use]
    pub fn origin(&self) -> &str {
        &self.serving.origin
    }

    /// The token the fake takes.
    #[must_use]
    pub const fn token() -> &'static str {
        TOKEN
    }

    /// The address of a subscription that behaves in one way.
    #[must_use]
    pub fn endpoint(&self, way: &str) -> String {
        format!("{}/push/{way}", self.serving.origin)
    }

    /// Gives the bot an update, `message` or `callback_query`, and waits until it has dealt with
    /// it.
    ///
    /// # Errors
    ///
    /// Fails when the bot never asks past it.
    pub async fn hear(&self, kind: &str, what: Value) -> Result<()> {
        let id = {
            let mut kept = self.shared.kept();
            kept.last_update += 1;
            let id = kept.last_update;
            let mut update = json!({"update_id": id});
            update[kind] = what;
            kept.updates.push(update);
            id
        };
        awaited(|| (self.shared.kept().offset > id).then_some(())).await
    }

    /// The calls of one method so far.
    #[must_use]
    pub fn calls(&self, method: &str) -> Vec<Value> {
        let kept = self.shared.kept();
        let of_it = kept.calls.iter().filter(|(name, _)| name == method);
        of_it.map(|(_, body)| body.clone()).collect()
    }

    /// Waits until a method was called so many times, and returns the last one.
    ///
    /// # Errors
    ///
    /// Fails when it is not.
    pub async fn called(&self, method: &str, times: usize) -> Result<Value> {
        awaited(|| self.calls(method).into_iter().nth(times - 1)).await
    }

    /// What was pushed to the subscriptions of one way.
    #[must_use]
    pub fn pushed(&self, way: &str) -> Vec<Pushed> {
        let kept = self.shared.kept();
        let of_it = kept.pushed.iter().filter(|one| one.way == way);
        of_it.cloned().collect()
    }

    /// Waits until something was pushed there.
    ///
    /// # Errors
    ///
    /// Fails when nothing is.
    pub async fn first_push(&self, way: &str) -> Result<Pushed> {
        awaited(|| self.pushed(way).into_iter().next()).await
    }
}

/// Ways: `gone` no longer knows the subscription, `moved` sends elsewhere, the others take it.
async fn take_push(
    State(shared): State<Shared>,
    Path(way): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let answer = match way.as_str() {
        "gone" => StatusCode::GONE.into_response(),
        "moved" => (
            StatusCode::TEMPORARY_REDIRECT,
            [(header::LOCATION, "/push/trap")],
        )
            .into_response(),
        _ => StatusCode::CREATED.into_response(),
    };
    shared.kept().pushed.push(Pushed {
        way,
        headers,
        body: body.to_vec(),
    });
    answer
}

async fn answer_bot(
    State(shared): State<Shared>,
    Path((bot, method)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    if bot.strip_prefix("bot") != Some(TOKEN) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or_default();
    let result = match method.as_str() {
        "getMe" => json!({"username": "team_bot"}),
        "getUpdates" => {
            let offset = body["offset"].as_i64().unwrap_or_default();
            {
                let mut kept = shared.kept();
                kept.offset = kept.offset.max(offset);
                kept.updates
                    .retain(|update| update["update_id"].as_i64() >= Some(offset));
            }
            // Holds a little, as the real one holds for long.
            let started = Instant::now();
            while shared.kept().updates.is_empty() && started.elapsed() < Duration::from_millis(50)
            {
                sleep(Duration::from_millis(5)).await;
            }
            Value::Array(shared.kept().updates.clone())
        }
        _ => {
            let mut kept = shared.kept();
            kept.last_message += 1;
            let message_id = kept.last_message;
            kept.calls.push((method, body));
            json!({"message_id": message_id})
        }
    };
    let answer = json!({"ok": true, "result": result}).to_string();
    ([(header::CONTENT_TYPE, "application/json")], answer).into_response()
}
