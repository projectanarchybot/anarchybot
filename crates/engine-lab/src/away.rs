//! What reaches a person who is away, on this machine: the Bot API of Telegram, the WhatsApp
//! Cloud API, Slack, Discord and the push service of a browser.

mod lines;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::serving::Serving;

/// The one bot token the fake takes.
const TOKEN: &str = "123456:good-token";
/// The one key of a number of WhatsApp it takes, and how it names that number.
const KEY: &str = "good-key";
const PHONE_ID: &str = "100200300";
const NUMBER: &str = "+55 11 90000-0000";
/// The app the key is of, its secret, and the account of WhatsApp the number is in.
const APP_ID: &str = "777";
const APP_SECRET: &str = "app-secret";
const ACCOUNT: &str = "555";
const PATIENCE: Duration = Duration::from_secs(20);
/// The keys of the subscription in the example of RFC 8291.
pub const PUSH_KEYS: (&str, &str) = (
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
    "BTBZMqHH6r4Tts7J_aSIgg",
);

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
    /// What was asked of the chat services, besides for who they are and what arrived: the
    /// method and what was sent.
    calls: Vec<(String, Value)>,
    /// What is answered to the next call of a method instead of doing it, once each.
    refusals: Vec<(String, StatusCode, Value)>,
    /// What people sent, by the id a chat service gave it.
    files: HashMap<String, Vec<u8>>,
    pushed: Vec<Pushed>,
    /// The ready messages of the account: name, language and how its review stands.
    templates: Vec<[String; 3]>,
    /// How the review of a message made from now on stands. Absent: approved at once.
    review: Option<String>,
    /// What waits to be said on the line of a chat service.
    frames: Vec<(lines::Line, Value)>,
    /// What was said on those lines, which numbers each envelope and event.
    envelopes: u64,
}

#[derive(Debug, Clone, Default)]
struct Shared(Arc<Mutex<Kept>>);

impl Shared {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes a call, and gives the answer that takes the place of doing it, when one was set.
    fn noted(&self, method: &str, body: Value) -> Option<Response> {
        let mut kept = self.kept();
        kept.calls.push((method.to_owned(), body));
        let at = kept.refusals.iter().position(|one| one.0 == method)?;
        let (_, status, answer) = kept.refusals.remove(at);
        Some(json_answer(status, &answer))
    }

    /// The number of a new message.
    fn next_message(&self) -> i64 {
        let mut kept = self.kept();
        kept.last_message += 1;
        kept.last_message
    }

    fn file(&self, id: &str) -> Response {
        let kept = self.kept().files.get(id).cloned();
        kept.map_or_else(
            || StatusCode::NOT_FOUND.into_response(),
            IntoResponse::into_response,
        )
    }
}

fn json_answer(status: StatusCode, answer: &Value) -> Response {
    let headers = [(header::CONTENT_TYPE, "application/json")];
    (status, headers, answer.to_string()).into_response()
}

/// The host a request was sent to.
fn host(headers: &HeaderMap) -> &str {
    let host = headers.get(header::HOST);
    host.and_then(|host| host.to_str().ok()).unwrap_or_default()
}

/// What was sent, read as JSON, or else as text.
fn read(body: &Bytes) -> Value {
    let text = || String::from_utf8_lossy(body).into_owned().into();
    serde_json::from_slice(body).unwrap_or_else(|_| text())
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
            .route("/ping", get(take_ping))
            // An AI of this machine: it lists one model and takes requests for answers.
            .route(
                "/local-ai/v1/models",
                get(|| async { Json(json!({ "data": [{ "id": "little:3b" }] })) }),
            )
            .route(
                "/local-ai/v1/responses",
                post(|| async { StatusCode::BAD_REQUEST }),
            )
            .route("/{bot}/{method}", post(answer_bot))
            .route("/file/{bot}/docs/{id}", get(bot_file))
            .route("/v23.0/debug_token", get(inspect_key))
            .route(
                "/v23.0/{id}/subscriptions",
                get(app_calls).post(set_app_calls),
            )
            .route("/v23.0/{id}/subscribed_apps", post(subscribe_account))
            .route("/v23.0/{id}/phone_numbers", get(account_numbers))
            .route(
                "/v23.0/{id}/message_templates",
                get(list_templates).post(make_template),
            )
            .route("/v23.0/{id}", get(look_up))
            .route("/v23.0/{id}/messages", post(take_message))
            .route("/v23.0/{id}/media", post(take_media))
            .route("/media/{id}", get(download))
            .merge(lines::routes())
            .with_state(shared.clone());
        let serving = Serving::start(router).await?;
        Ok(Self { serving, shared })
    }

    /// The address of every service.
    #[must_use]
    pub fn origin(&self) -> &str {
        &self.serving.origin
    }

    /// The token the fake takes.
    #[must_use]
    pub const fn token() -> &'static str {
        TOKEN
    }

    /// The key and the id of the number of WhatsApp it takes.
    #[must_use]
    pub const fn number_keys() -> (&'static str, &'static str) {
        (KEY, PHONE_ID)
    }

    /// Has the ready messages stand at this in the review, those kept and those made next.
    pub fn review(&self, status: &str) {
        let mut kept = self.shared.kept();
        kept.review = Some(status.to_owned());
        for template in &mut kept.templates {
            status.clone_into(&mut template[2]);
        }
    }

    /// Keeps a ready message the account already has, approved.
    pub fn keep_template(&self, name: &str, language: &str) {
        let template = [name, language, "APPROVED"].map(str::to_owned);
        self.shared.kept().templates.push(template);
    }

    /// The names of the ready messages of the account.
    #[must_use]
    pub fn templates(&self) -> Vec<String> {
        let kept = self.shared.kept();
        kept.templates.iter().map(|one| one[0].clone()).collect()
    }

    /// Keeps a file a person sent. A media nobody kept is said to be on another host.
    pub fn keep_file(&self, id: &str, bytes: &[u8]) {
        let mut kept = self.shared.kept();
        kept.files.insert(id.to_owned(), bytes.to_vec());
    }

    /// Answers the next call of a method with this instead of doing it.
    ///
    /// # Errors
    ///
    /// Fails when it is not a status.
    pub fn refuse(&self, method: &str, status: u16, answer: Value) -> Result<()> {
        let status = StatusCode::from_u16(status)?;
        let refusal = (method.to_owned(), status, answer);
        self.shared.kept().refusals.push(refusal);
        Ok(())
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

    /// Waits until so many were pushed there, and returns all of them.
    ///
    /// # Errors
    ///
    /// Fails when they are not.
    pub async fn pushes(&self, way: &str, times: usize) -> Result<Vec<Pushed>> {
        awaited(|| Some(self.pushed(way)).filter(|all| all.len() >= times))
            .await
            .with_context(|| format!("{} of {times} pushed to {way}", self.pushed(way).len()))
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

/// The address that waits for signs of life: what came with the call is kept as the names of its
/// headers, under the method `ping`.
async fn take_ping(State(shared): State<Shared>, headers: HeaderMap) -> Response {
    let names: Vec<&str> = headers.keys().map(header::HeaderName::as_str).collect();
    let refused = shared.noted("ping", json!(names));
    refused.unwrap_or_else(|| StatusCode::OK.into_response())
}

async fn answer_bot(
    State(shared): State<Shared>,
    Path((bot, method)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    if bot.strip_prefix("bot") != Some(TOKEN) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let body = read(&body);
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
            let file = body["file_id"].as_str().map(str::to_owned);
            if let Some(refused) = shared.noted(&method, body) {
                return refused;
            }
            match method.as_str() {
                "sendMessage" | "sendDocument" => json!({"message_id": shared.next_message()}),
                "getFile" => json!({"file_path": format!("docs/{}", file.unwrap_or_default())}),
                _ => Value::Bool(true),
            }
        }
    };
    json_answer(StatusCode::OK, &json!({"ok": true, "result": result}))
}

async fn bot_file(State(shared): State<Shared>, Path((_, id)): Path<(String, String)>) -> Response {
    shared.file(&id)
}

/// The refusal of whoever does not come with the key.
fn without_key(headers: &HeaderMap) -> Option<Response> {
    let given = headers.get(header::AUTHORIZATION);
    let right = given.is_some_and(|given| *given == format!("Bearer {KEY}"));
    let refusal = || json_answer(StatusCode::UNAUTHORIZED, &json!({"error": {"code": 190}}));
    (!right).then(refusal)
}

/// The number itself, or where a media is.
async fn look_up(
    State(shared): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = without_key(&headers) {
        return refused;
    }
    if id == PHONE_ID {
        return json_answer(StatusCode::OK, &json!({"display_phone_number": NUMBER}));
    }
    let mut host = host(&headers).to_owned();
    if !shared.kept().files.contains_key(&id) {
        host = host.replace("127.0.0.1", "localhost");
    }
    let url = format!("http://{host}/media/{id}");
    json_answer(StatusCode::OK, &json!({"url": url}))
}

async fn download(
    State(shared): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = without_key(&headers) {
        return refused;
    }
    let refused = shared.noted("download", id.as_str().into());
    refused.unwrap_or_else(|| shared.file(&id))
}

/// A message to send, noted as `messages`, or what was read, noted as `read`.
async fn take_message(State(shared): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    if let Some(refused) = without_key(&headers) {
        return refused;
    }
    let body = read(&body);
    let marks = body["status"] == "read";
    let method = if marks { "read" } else { "messages" };
    if let Some(refused) = shared.noted(method, body) {
        return refused;
    }
    let answer = if marks {
        json!({"success": true})
    } else {
        let id = format!("wamid.{}", shared.next_message());
        json!({"messages": [{"id": id}]})
    };
    json_answer(StatusCode::OK, &answer)
}

async fn take_media(State(shared): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    if let Some(refused) = without_key(&headers) {
        return refused;
    }
    let refused = shared.noted("media", read(&body));
    refused.unwrap_or_else(|| json_answer(StatusCode::OK, &json!({"id": "uploaded"})))
}

/// What the key is of and may do.
async fn inspect_key(State(shared): State<Shared>, headers: HeaderMap) -> Response {
    if let Some(refused) = without_key(&headers) {
        return refused;
    }
    let scopes = [
        "whatsapp_business_management",
        "whatsapp_business_messaging",
    ];
    let granted = json!([{"scope": scopes[0], "target_ids": [ACCOUNT]}]);
    let answer = json!({"data": {"app_id": APP_ID, "scopes": scopes, "granular_scopes": granted}});
    let refused = shared.noted("debug_token", Value::Null);
    refused.unwrap_or_else(|| json_answer(StatusCode::OK, &answer))
}

/// The refusal of whoever does not come as the app itself.
fn without_app(headers: &HeaderMap) -> Option<Response> {
    let given = headers.get(header::AUTHORIZATION);
    let as_app = format!("Bearer {APP_ID}|{APP_SECRET}");
    let refusal = || json_answer(StatusCode::UNAUTHORIZED, &json!({"error": {"code": 190}}));
    (!given.is_some_and(|given| *given == as_app)).then(refusal)
}

/// Where the app is called: nowhere until it was said.
async fn app_calls(State(shared): State<Shared>, headers: HeaderMap) -> Response {
    if let Some(refused) = without_app(&headers) {
        return refused;
    }
    let kept = shared.kept();
    let said = kept.calls.iter().any(|(name, _)| name == "subscriptions");
    let of_messages =
        json!({"object": "whatsapp_business_account", "fields": [{"name": "messages"}]});
    let data = if said { vec![of_messages] } else { Vec::new() };
    json_answer(StatusCode::OK, &json!({"data": data}))
}

async fn set_app_calls(State(shared): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    if let Some(refused) = without_app(&headers) {
        return refused;
    }
    done(&shared, "subscriptions", &body)
}

/// Notes a call that only has to be done.
fn done(shared: &Shared, method: &str, body: &Bytes) -> Response {
    let refused = shared.noted(method, read(body));
    refused.unwrap_or_else(|| json_answer(StatusCode::OK, &json!({"success": true})))
}

async fn subscribe_account(
    State(shared): State<Shared>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(refused) = without_key(&headers) {
        return refused;
    }
    done(&shared, "subscribed_apps", &body)
}

async fn account_numbers(headers: HeaderMap) -> Response {
    let answer = || json_answer(StatusCode::OK, &json!({"data": [{"id": PHONE_ID}]}));
    without_key(&headers).unwrap_or_else(answer)
}

async fn list_templates(State(shared): State<Shared>, headers: HeaderMap) -> Response {
    if let Some(refused) = without_key(&headers) {
        return refused;
    }
    let kept = shared.kept();
    let data: Vec<Value> = kept
        .templates
        .iter()
        .map(|[name, language, status]| {
            json!({"name": name, "language": language, "status": status})
        })
        .collect();
    json_answer(StatusCode::OK, &json!({"data": data}))
}

async fn make_template(State(shared): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    if let Some(refused) = without_key(&headers) {
        return refused;
    }
    let body = read(&body);
    if let Some(refused) = shared.noted("message_templates", body.clone()) {
        return refused;
    }
    let text = |field: &str| body[field].as_str().unwrap_or_default().to_owned();
    let mut kept = shared.kept();
    let status = kept.review.clone().unwrap_or_else(|| "APPROVED".to_owned());
    let template = [text("name"), text("language"), status.clone()];
    kept.templates.push(template);
    json_answer(StatusCode::OK, &json!({"id": "1", "status": status}))
}
