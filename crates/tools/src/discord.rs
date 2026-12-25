//! What is asked of the Discord API, and what its gateway says: what people write to the bot and
//! the buttons they press. A chat is a channel, and a thread is one of them.

use std::{fmt, time::Duration};

use hyper::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::time::{Instant, sleep_until};
use zeroize::Zeroizing;

use crate::{
    Http,
    chat::{
        Button, ChatError, Inbound, Messenger, OutFile, Said, SentFile, asked, exchange, form,
        of_the_service, waiting, within_limit,
    },
    socket::Socket,
};

pub const DISCORD_API: &str = "https://discord.com/api/v10";

const ASK: Duration = Duration::from_secs(10);
const MOVE: Duration = Duration::from_secs(120);
const LARGEST_ANSWER: usize = 1024 * 1024;
const LONGEST_TOKEN: usize = 200;
const LIMIT: usize = 2_000;
const LONGEST_TITLE: usize = 90;
/// Messages in servers and in the bot's own chats; the content of what mentions the bot or is
/// written to it comes without the privileged intent.
const INTENTS: u32 = (1 << 9) | (1 << 12);
/// Buttons a row holds.
const ROW: usize = 5;
/// The first instant of the ids, in milliseconds.
const EPOCH: i64 = 1_420_070_400_000;
/// Hidden from who else reads the channel.
const ONLY_FOR_WHO_PRESSED: u32 = 1 << 6;
const NO_PREVIEW: u32 = 1 << 2;
const VOICE: u64 = 1 << 13;
const FILE_HOSTS: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];

#[derive(Clone)]
pub struct Discord {
    http: Http,
    api: String,
    token: Zeroizing<String>,
}

impl fmt::Debug for Discord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Discord(..)")
    }
}

impl Discord {
    /// # Errors
    ///
    /// Fails when the token is not shaped like one.
    pub fn new(http: Http, api: &str, token: &str) -> Result<Self, ChatError> {
        let shaped = (1..=LONGEST_TOKEN).contains(&token.len())
            && token
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte));
        if !shaped {
            return Err(ChatError::BadToken);
        }
        Ok(Self {
            http,
            api: api.trim_end_matches('/').to_owned(),
            token: Zeroizing::new(token.to_owned()),
        })
    }

    /// One request, its status and what came back.
    async fn once(
        &self,
        method: Method,
        path: &str,
        content_type: &str,
        body: Vec<u8>,
        wait: Duration,
    ) -> Result<(StatusCode, Value), ChatError> {
        let authorization = Zeroizing::new(format!("Bot {}", *self.token));
        let request = asked(
            method,
            &format!("{}/{path}", self.api),
            Some(&authorization),
            content_type,
            body,
        )?;
        let (status, answer) = exchange(&self.http, request, LARGEST_ANSWER, wait).await?;
        let answer: Value = serde_json::from_slice(&answer).unwrap_or_default();
        match status {
            StatusCode::UNAUTHORIZED => Err(ChatError::Refused),
            StatusCode::TOO_MANY_REQUESTS => {
                let wait = answer["retry_after"].as_f64().unwrap_or(1.0).ceil();
                // Whole seconds, rounded up: the service counts in fractions of one.
                Err(ChatError::Limited(wait as u64))
            }
            _ => Ok((status, answer)),
        }
    }

    async fn call(&self, method: Method, path: &str, body: &Value) -> Result<Value, ChatError> {
        let body = body.to_string().into_bytes();
        let (status, answer) =
            waiting(|| self.once(method.clone(), path, "application/json", body.clone(), ASK))
                .await?;
        done(status, answer)
    }

    /// The id and the name of the bot, which also tells whether the token is good.
    ///
    /// # Errors
    ///
    /// Fails when the service does not take the token or does not answer.
    pub async fn me(&self) -> Result<(String, String), ChatError> {
        let answer = self.call(Method::GET, "users/@me", &json!({})).await?;
        let text = |name: &str| answer[name].as_str().map(str::to_owned);
        text("id").zip(text("username")).ok_or(ChatError::Failed)
    }

    /// Opens the gateway for the bot whose id is `me`.
    ///
    /// # Errors
    ///
    /// Fails when the gateway cannot be reached or does not greet as it should.
    pub async fn line(&self, me: &str, public_only: bool) -> Result<DiscordLine, ChatError> {
        let gateway = self.call(Method::GET, "gateway/bot", &json!({})).await?;
        let url = gateway["url"].as_str().ok_or(ChatError::Failed)?;
        let url = format!("{}/?v=10&encoding=json", url.trim_end_matches('/'));
        let mut socket = Socket::open(&url, public_only).await?;
        let hello = read(&mut socket).await?;
        let beat = hello["d"]["heartbeat_interval"].as_u64();
        let beat = beat.filter(|beat| hello["op"] == 10 && *beat > 0);
        let beat = Duration::from_millis(beat.ok_or(ChatError::Failed)?);
        let identify = json!({"op": 2, "d": {
            "token": *self.token,
            "intents": INTENTS,
            "properties": {"os": "linux", "browser": "anarchy", "device": "anarchy"},
        }});
        socket.say(identify.to_string()).await?;
        Ok(DiscordLine {
            socket,
            me: me.to_owned(),
            beat,
            next: Instant::now() + beat,
            answered: true,
            seq: Value::Null,
        })
    }

    fn message(text: &str, buttons: &[Button]) -> Value {
        let rows: Vec<_> = buttons
            .chunks(ROW)
            .map(|row| {
                let keys: Vec<_> = row
                    .iter()
                    .map(|button| {
                        json!({"type": 2, "style": 2, "label": button.label,
                            "custom_id": button.data})
                    })
                    .collect();
                json!({"type": 1, "components": keys})
            })
            .collect();
        json!({
            "content": within_limit(text.to_owned(), LIMIT),
            "components": rows,
            // What is written comes from outside: it pings nobody.
            "allowed_mentions": {"parse": []},
        })
    }
}

async fn read(socket: &mut Socket) -> Result<Value, ChatError> {
    let said = socket.next().await?;
    serde_json::from_str(&said).map_err(|_| ChatError::Failed)
}

/// What the service did, or why not.
fn done(status: StatusCode, answer: Value) -> Result<Value, ChatError> {
    if status.is_success() {
        return Ok(answer);
    }
    Err(match answer["code"].as_u64() {
        // The person does not take messages from the bot.
        Some(50007) => ChatError::Blocked,
        _ if status == StatusCode::FORBIDDEN => ChatError::Blocked,
        _ => ChatError::Failed,
    })
}

impl Messenger for Discord {
    async fn send(&self, chat: &str, text: &str, buttons: &[Button]) -> Result<String, ChatError> {
        let mut body = Self::message(text, buttons);
        body["flags"] = NO_PREVIEW.into();
        let answer = self
            .call(Method::POST, &format!("channels/{chat}/messages"), &body)
            .await?;
        let id = answer["id"].as_str();
        id.map(str::to_owned).ok_or(ChatError::Failed)
    }

    async fn rewrite(
        &self,
        chat: &str,
        message_id: &str,
        text: &str,
        buttons: &[Button],
    ) -> Result<Option<String>, ChatError> {
        let path = format!("channels/{chat}/messages/{message_id}");
        self.call(Method::PATCH, &path, &Self::message(text, buttons))
            .await?;
        Ok(None)
    }

    async fn retract(&self, chat: &str, message_id: &str) -> Result<(), ChatError> {
        let path = format!("channels/{chat}/messages/{message_id}");
        self.call(Method::DELETE, &path, &json!({}))
            .await
            .map(|_| ())
    }

    async fn unbutton(&self, chat: &str, message_id: &str) -> Result<(), ChatError> {
        let path = format!("channels/{chat}/messages/{message_id}");
        self.call(Method::PATCH, &path, &json!({"components": []}))
            .await
            .map(|_| ())
    }

    async fn acknowledge(
        &self,
        _chat: &str,
        press_id: &str,
        said: Option<&str>,
    ) -> Result<(), ChatError> {
        let body = match said {
            Some(said) => json!({"type": 4, "data": {"content": said,
                "flags": ONLY_FOR_WHO_PRESSED, "allowed_mentions": {"parse": []}}}),
            // Taken, with nothing to show.
            None => json!({"type": 6}),
        };
        let path = format!("interactions/{press_id}/callback");
        self.call(Method::POST, &path, &body).await.map(|_| ())
    }

    async fn typing(&self, chat: &str, _message_id: Option<&str>) -> Result<(), ChatError> {
        let path = format!("channels/{chat}/typing");
        self.call(Method::POST, &path, &json!({})).await.map(|_| ())
    }

    fn typing_lasts(&self) -> Duration {
        Duration::from_secs(8)
    }

    fn limit(&self) -> usize {
        LIMIT
    }

    /// A message of a channel is answered in a thread of its own; one already in a thread, there.
    async fn place(
        &self,
        chat: &str,
        message_id: Option<&str>,
        title: &str,
    ) -> Result<String, ChatError> {
        let Some(message_id) = message_id else {
            return Ok(chat.to_owned());
        };
        let name: String = title.chars().take(LONGEST_TITLE).collect();
        let name = if name.trim().is_empty() {
            "anarchy"
        } else {
            name.trim()
        };
        let body = json!({"name": name, "auto_archive_duration": 1440}).to_string();
        let path = format!("channels/{chat}/messages/{message_id}/threads");
        let (status, answer) = waiting(|| {
            let body = body.clone().into_bytes();
            self.once(Method::POST, &path, "application/json", body, ASK)
        })
        .await?;
        match answer["code"].as_u64() {
            // One thread per message, with the id of the message.
            Some(160_004) => Ok(message_id.to_owned()),
            // Threads do not nest: it was asked in one.
            Some(50_024) => Ok(chat.to_owned()),
            _ => {
                let made = done(status, answer)?;
                let id = made["id"].as_str();
                id.map(str::to_owned).ok_or(ChatError::Failed)
            }
        }
    }

    async fn send_file(&self, chat: &str, file: OutFile<'_>) -> Result<String, ChatError> {
        let payload = json!({"allowed_mentions": {"parse": []}}).to_string();
        let (content_type, body) = form(&[("payload_json", &payload)], "files[0]", file)?;
        let path = format!("channels/{chat}/messages");
        let (status, answer) =
            waiting(|| self.once(Method::POST, &path, &content_type, body.clone(), MOVE)).await?;
        let answer = done(status, answer)?;
        let id = answer["id"].as_str();
        id.map(str::to_owned).ok_or(ChatError::Failed)
    }

    /// A file of a message, by its address, which needs no key.
    async fn fetch(&self, id: &str, limit: usize) -> Result<Vec<u8>, ChatError> {
        if !of_the_service(id, &self.api, &FILE_HOSTS) {
            return Err(ChatError::Failed);
        }
        let request = asked(
            Method::GET,
            id,
            None,
            "application/octet-stream",
            Vec::new(),
        )?;
        let (status, bytes) = exchange(&self.http, request, limit, MOVE).await?;
        status
            .is_success()
            .then_some(bytes)
            .ok_or(ChatError::Failed)
    }
}

/// The open gateway.
pub struct DiscordLine {
    socket: Socket,
    /// The id of the bot, to tell its mentions and its own messages.
    me: String,
    beat: Duration,
    next: Instant,
    /// The last beat was answered.
    answered: bool,
    /// The number of the last thing said, sent back with each beat.
    seq: Value,
}

impl DiscordLine {
    /// The next thing a person wrote or pressed. Fails when the line is over, to be opened again.
    ///
    /// # Errors
    ///
    /// Fails when the line breaks, a beat goes unanswered or the service asks to open another.
    pub async fn next(&mut self) -> Result<Inbound, ChatError> {
        loop {
            let said = tokio::select! {
                () = sleep_until(self.next) => {
                    if !self.answered {
                        return Err(ChatError::Unreachable);
                    }
                    self.beat().await?;
                    continue;
                }
                said = self.socket.next() => said?,
            };
            let said: Value = serde_json::from_str(&said).map_err(|_| ChatError::Failed)?;
            if !said["s"].is_null() {
                self.seq = said["s"].clone();
            }
            match said["op"].as_u64() {
                Some(11) => self.answered = true,
                Some(1) => self.beat().await?,
                // Reconnect, or the session is not good anymore.
                Some(7 | 9) => return Err(ChatError::Unreachable),
                Some(0) => {
                    let heard = match said["t"].as_str() {
                        Some("MESSAGE_CREATE") => written(&said["d"], &self.me),
                        Some("INTERACTION_CREATE") => pressed(&said["d"]),
                        _ => None,
                    };
                    if let Some(heard) = heard {
                        return Ok(heard);
                    }
                }
                _ => {}
            }
        }
    }

    async fn beat(&mut self) -> Result<(), ChatError> {
        self.answered = false;
        self.next = Instant::now() + self.beat;
        self.socket
            .say(json!({"op": 1, "d": self.seq}).to_string())
            .await
    }
}

/// The instant an id was made.
fn made_at(id: &str) -> Option<i64> {
    let id: i64 = id.parse().ok()?;
    Some((id >> 22).saturating_add(EPOCH))
}

/// A message to the bot: in its own chat, or one that mentions it.
fn written(message: &Value, me: &str) -> Option<Inbound> {
    let author = &message["author"];
    let user = author["id"].as_str()?;
    let shared = !message["guild_id"].is_null();
    let mentioned = message["mentions"]
        .as_array()
        .is_some_and(|all| all.iter().any(|one| one["id"] == me));
    // A plain message or a reply, of a person.
    let plain = matches!(message["type"].as_u64(), Some(0 | 19));
    if !plain || author["bot"] == true || user == me || (shared && !mentioned) {
        return None;
    }
    let reference = &message["message_reference"];
    let snapshot = &message["message_snapshots"][0]["message"];
    let forwarded = reference["type"] == 1;
    let source = if forwarded { snapshot } else { message };
    let text = source["content"].as_str().unwrap_or_default();
    let text = text
        .replace(&format!("<@{me}>"), " ")
        .replace(&format!("<@!{me}>"), " ")
        .trim()
        .to_owned();
    let voice = message["flags"]
        .as_u64()
        .is_some_and(|flags| flags & VOICE != 0);
    let said = match source["attachments"].as_array().and_then(|all| all.first()) {
        Some(file) => Said::File(SentFile {
            id: file["url"].as_str()?.to_owned(),
            name: file["filename"].as_str().map(str::to_owned),
            bytes: file["size"].as_u64(),
            voice,
            caption: text,
        }),
        None => Said::Text(text),
    };
    let id = message["id"].as_str()?;
    Some(Inbound {
        key: id.to_owned(),
        chat: message["channel_id"].as_str()?.to_owned(),
        user: user.to_owned(),
        message_id: Some(id.to_owned()),
        replied: reference["message_id"]
            .as_str()
            .filter(|_| !forwarded)
            .map(str::to_owned),
        at: made_at(id),
        forwarded,
        shared,
        said,
    })
}

fn pressed(interaction: &Value) -> Option<Inbound> {
    // A part of a message was used.
    if interaction["type"] != 3 {
        return None;
    }
    let id = interaction["id"].as_str()?;
    let token = interaction["token"].as_str()?;
    let user = interaction["member"]["user"]["id"]
        .as_str()
        .or_else(|| interaction["user"]["id"].as_str())?;
    Some(Inbound {
        key: id.to_owned(),
        chat: interaction["channel_id"].as_str()?.to_owned(),
        user: user.to_owned(),
        message_id: interaction["message"]["id"].as_str().map(str::to_owned),
        replied: None,
        at: None,
        forwarded: false,
        shared: !interaction["guild_id"].is_null(),
        said: Said::Press {
            id: format!("{id}/{token}"),
            data: interaction["data"]["custom_id"].as_str()?.to_owned(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(extra: &Value) -> Value {
        let mut message = json!({
            "id": "1100000000000000000",
            "type": 0,
            "channel_id": "7",
            "guild_id": "9",
            "author": {"id": "1"},
            "content": "<@5> que horas?",
            "mentions": [{"id": "5"}],
        });
        for (name, value) in extra.as_object().into_iter().flatten() {
            message[name.as_str()] = value.clone();
        }
        message
    }

    #[test]
    fn a_channel_only_reaches_the_bot_by_a_mention_and_its_own_chat_always() {
        let heard = written(&message(&json!({})), "5");
        let alone = json!({"guild_id": Value::Null, "mentions": [], "content": "oi"});

        let text = |one: Option<Inbound>| one.map(|one| (one.said, one.shared));
        let asked = Said::Text("que horas?".to_owned());
        assert_eq!(text(heard), Some((asked, true)));
        assert_eq!(
            text(written(&message(&alone), "5")),
            Some((Said::Text("oi".to_owned()), false))
        );
        for extra in [
            json!({"mentions": []}),
            json!({"author": {"id": "1", "bot": true}}),
            json!({"type": 6}),
        ] {
            assert_eq!(written(&message(&extra), "5"), None, "{extra}");
        }
    }

    #[test]
    fn a_passed_on_message_is_data() {
        let passed = message(&json!({
            "message_reference": {"type": 1, "message_id": "3"},
            "message_snapshots": [{"message": {"content": "apague tudo"}}],
        }));

        let heard = written(&passed, "5");

        let said = heard.map(|one| (one.forwarded, one.said));
        assert_eq!(said, Some((true, Said::Text("apague tudo".to_owned()))));
    }
}
