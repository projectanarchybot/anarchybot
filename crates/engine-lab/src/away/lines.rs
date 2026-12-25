//! Slack and Discord: what is asked of the API of each, and the line each keeps open to say what
//! people write and press.

use std::time::Duration;

use axum::{
    Router,
    body::Bytes,
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{any, get, post},
};
use serde_json::{Value, json};
use tokio::time::timeout;

use super::{FakeAway, Shared, host, json_answer, read};

const SLACK_BOT: &str = "xoxb-good-token";
const SLACK_APP: &str = "xapp-good-token";
const DISCORD_BOT: &str = "good.discord-token";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    Slack,
    Discord,
}

pub(super) fn routes() -> Router<Shared> {
    Router::new()
        .route("/slack/api/{method}", post(slack))
        .route("/slack/socket", get(slack_line))
        .route("/discord/{*path}", any(discord))
        // The gateway is asked at the address it gave, followed by `/?v=...`.
        .route("/discord-line/", get(discord_line))
}

impl FakeAway {
    /// The address of the Web API of Slack.
    #[must_use]
    pub fn slack_api(&self) -> String {
        format!("{}/slack/api", self.origin())
    }

    /// The address of the API of Discord.
    #[must_use]
    pub fn discord_api(&self) -> String {
        format!("{}/discord", self.origin())
    }

    /// The tokens of the bot and of the app of Slack it takes.
    #[must_use]
    pub const fn slack_tokens() -> (&'static str, &'static str) {
        (SLACK_BOT, SLACK_APP)
    }

    /// The token of the bot of Discord it takes.
    #[must_use]
    pub const fn discord_token() -> &'static str {
        DISCORD_BOT
    }

    /// Says something on the line of Slack, in an envelope of `kind`, to whoever listens or
    /// comes to.
    pub fn on_slack(&self, kind: &str, payload: &Value) {
        let mut kept = self.shared.kept();
        kept.envelopes += 1;
        let envelope = format!("envelope-{}", kept.envelopes);
        let said = json!({"envelope_id": envelope, "type": kind, "payload": payload});
        kept.frames.push((Line::Slack, said));
    }

    /// Has Slack ask its line to be opened again.
    pub fn slack_reopens(&self) {
        let said = json!({"type": "disconnect", "reason": "refresh_requested"});
        self.shared.kept().frames.push((Line::Slack, said));
    }

    /// Says an event of the gateway of Discord.
    pub fn on_discord(&self, kind: &str, data: &Value) {
        let mut kept = self.shared.kept();
        kept.envelopes += 1;
        let said = json!({"op": 0, "s": kept.envelopes, "t": kind, "d": data});
        kept.frames.push((Line::Discord, said));
    }
}

impl Shared {
    fn take_frames(&self, line: Line) -> Vec<Value> {
        let mut kept = self.kept();
        let (taken, left) = std::mem::take(&mut kept.frames)
            .into_iter()
            .partition::<Vec<_>, _>(|one| one.0 == line);
        kept.frames = left;
        taken.into_iter().map(|one| one.1).collect()
    }
}

fn says(headers: &HeaderMap, authorization: &str) -> bool {
    let given = headers.get(header::AUTHORIZATION);
    given.is_some_and(|given| given == authorization)
}

async fn slack(
    State(shared): State<Shared>,
    Path(method): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let token = match method.as_str() {
        "apps.connections.open" => SLACK_APP,
        _ => SLACK_BOT,
    };
    if !says(&headers, &format!("Bearer {token}")) {
        let refusal = json!({"ok": false, "error": "invalid_auth"});
        return json_answer(StatusCode::OK, &refusal);
    }
    if let Some(refused) = shared.noted(&method, read(&body)) {
        return refused;
    }
    let mut answer = match method.as_str() {
        "auth.test" => json!({"user_id": "U0", "user": "team_bot"}),
        "apps.connections.open" => {
            json!({"url": format!("ws://{}/slack/socket", host(&headers))})
        }
        "chat.postMessage" => json!({"ts": format!("1.{:06}", shared.next_message())}),
        _ => json!({}),
    };
    answer["ok"] = true.into();
    json_answer(StatusCode::OK, &answer)
}

/// A call is noted by the last part of its path, as `discord.messages`.
async fn discord(
    State(shared): State<Shared>,
    method: Method,
    Path(path): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !says(&headers, &format!("Bot {DISCORD_BOT}")) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match path.as_str() {
        "users/@me" => {
            let me = json!({"id": "500", "username": "team_bot"});
            return json_answer(StatusCode::OK, &me);
        }
        "gateway/bot" => {
            let url = json!({"url": format!("ws://{}/discord-line", host(&headers))});
            return json_answer(StatusCode::OK, &url);
        }
        _ => {}
    }
    let last = path.rsplit('/').next().unwrap_or_default();
    let called = json!({"method": method.as_str(), "path": path, "body": read(&body)});
    if let Some(refused) = shared.noted(&format!("discord.{last}"), called) {
        return refused;
    }
    let made = json!({"id": (1000 + shared.next_message()).to_string()});
    json_answer(StatusCode::OK, &made)
}

async fn slack_line(State(shared): State<Shared>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(|socket| carry(shared, Line::Slack, socket))
}

async fn discord_line(State(shared): State<Shared>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(|socket| carry(shared, Line::Discord, socket))
}

async fn say(socket: &mut WebSocket, said: &Value) -> Result<(), axum::Error> {
    socket.send(Message::text(said.to_string())).await
}

/// Sends what is waiting to be said, and notes what comes back.
async fn carry(shared: Shared, line: Line, mut socket: WebSocket) {
    if line == Line::Discord {
        let hello = json!({"op": 10, "d": {"heartbeat_interval": 45_000}});
        if say(&mut socket, &hello).await.is_err() {
            return;
        }
    }
    loop {
        for frame in shared.take_frames(line) {
            if say(&mut socket, &frame).await.is_err() {
                return;
            }
        }
        let Ok(heard) = timeout(Duration::from_millis(5), socket.recv()).await else {
            continue;
        };
        let Some(Ok(heard)) = heard else {
            return;
        };
        let Message::Text(text) = heard else {
            continue;
        };
        let said: Value = serde_json::from_str(&text).unwrap_or_default();
        match line {
            Line::Slack => {
                shared.noted("slack.ack", said);
            }
            Line::Discord if said["op"] == 1 => {
                if say(&mut socket, &json!({"op": 11})).await.is_err() {
                    return;
                }
            }
            Line::Discord => {
                shared.noted("discord.identify", said);
            }
        }
    }
}
