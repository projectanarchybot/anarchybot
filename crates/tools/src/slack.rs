//! What is asked of the Web API of Slack, and what it says over Socket Mode, by which a server
//! with no public address hears what people write and press. A chat is a channel, or a thread of
//! one written as `channel:ts`. No error carries what the other side said.

use std::{fmt, time::Duration};

use hyper::{Method, StatusCode};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::{
    Http,
    chat::{
        Button, ChatError, Inbound, Messenger, OutFile, Said, SentFile, asked, exchange,
        of_the_service, waiting,
    },
    oauth::encode,
    socket::Socket,
};

pub const SLACK_API: &str = "https://slack.com/api";

const ASK: Duration = Duration::from_secs(10);
const MOVE: Duration = Duration::from_secs(120);
const LARGEST_ANSWER: usize = 1024 * 1024;
const LARGEST_TOKEN: usize = 400;
/// What a section of a message holds is less than what a message does.
const SECTION: usize = 3_000;
/// Past this with nothing said, the line is taken for dead: the service pings far more often.
const QUIET: Duration = Duration::from_secs(120);
/// The wait asked without saying how long.
const WAIT: u64 = 3;

#[derive(Clone)]
pub struct Slack {
    http: Http,
    api: String,
    token: Zeroizing<String>,
}

impl fmt::Debug for Slack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Slack(..)")
    }
}

impl Slack {
    /// With the token of a bot, or of the app where the line is asked.
    ///
    /// # Errors
    ///
    /// Fails when the token is not shaped like one.
    pub fn new(http: Http, api: &str, token: &str) -> Result<Self, ChatError> {
        let shaped = token.len() <= LARGEST_TOKEN
            && (token.starts_with("xoxb-") || token.starts_with("xapp-"))
            && token
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if !shaped {
            return Err(ChatError::BadToken);
        }
        Ok(Self {
            http,
            api: api.trim_end_matches('/').to_owned(),
            token: Zeroizing::new(token.to_owned()),
        })
    }

    fn bearer(&self) -> Zeroizing<String> {
        Zeroizing::new(format!("Bearer {}", *self.token))
    }

    async fn once(
        &self,
        method: &str,
        content_type: &str,
        body: Vec<u8>,
    ) -> Result<Value, ChatError> {
        let request = asked(
            Method::POST,
            &format!("{}/{method}", self.api),
            Some(&self.bearer()),
            content_type,
            body,
        )?;
        let (status, answer) = exchange(&self.http, request, LARGEST_ANSWER, ASK).await?;
        taken(status, &answer)
    }

    async fn call(&self, method: &str, body: &Value) -> Result<Value, ChatError> {
        let body = body.to_string().into_bytes();
        waiting(|| self.once(method, "application/json; charset=utf-8", body.clone())).await
    }

    /// The id and the name of the bot, which also tells whether the token is good.
    ///
    /// # Errors
    ///
    /// Fails when the service does not take the token or does not answer.
    pub async fn me(&self) -> Result<(String, String), ChatError> {
        let answer = self.call("auth.test", &json!({})).await?;
        let text = |name: &str| answer[name].as_str().map(str::to_owned);
        text("user_id").zip(text("user")).ok_or(ChatError::Failed)
    }

    /// Where the line of this app is opened, asked with the token of the app.
    ///
    /// # Errors
    ///
    /// Fails when the service does not take the token or does not answer.
    pub async fn socket(&self) -> Result<String, ChatError> {
        let answer = self.call("apps.connections.open", &json!({})).await?;
        let url = answer["url"].as_str();
        url.map(str::to_owned).ok_or(ChatError::Failed)
    }

    /// Opens the line for the bot whose id is `me`, asked with the token of the app.
    ///
    /// # Errors
    ///
    /// Fails when the line cannot be opened.
    pub async fn line(&self, me: &str, public_only: bool) -> Result<SlackLine, ChatError> {
        let url = self.socket().await?;
        Ok(SlackLine {
            socket: Socket::open(&url, public_only).await?,
            me: me.to_owned(),
        })
    }

    fn message(&self, chat: &str, text: &str, buttons: &[Button]) -> Value {
        let (channel, thread) = split(chat);
        let mut body = json!({
            "channel": channel,
            "text": escaped(text),
            "mrkdwn": false,
            "unfurl_links": false,
            "unfurl_media": false,
        });
        if let Some(thread) = thread {
            body["thread_ts"] = thread.into();
        }
        if !buttons.is_empty() {
            body["blocks"] = blocks(text, buttons);
        }
        body
    }
}

/// A channel, and the thread of it a chat is, when it is one.
fn split(chat: &str) -> (&str, Option<&str>) {
    match chat.split_once(':') {
        Some((channel, thread)) => (channel, Some(thread)),
        None => (chat, None),
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn blocks(text: &str, buttons: &[Button]) -> Value {
    let plain = |text: &str| json!({"type": "plain_text", "text": text});
    let mut start = text;
    let mut blocks = Vec::new();
    while !start.is_empty() {
        let mut end = start.len().min(SECTION);
        while !start.is_char_boundary(end) {
            end -= 1;
        }
        blocks.push(json!({"type": "section", "text": plain(&start[..end])}));
        start = &start[end..];
    }
    let keys: Vec<_> = buttons
        .iter()
        .enumerate()
        .map(|(at, button)| {
            json!({
                "type": "button",
                "action_id": format!("choice{at}"),
                "text": plain(&button.label),
                "value": button.data,
            })
        })
        .collect();
    blocks.push(json!({"type": "actions", "elements": keys}));
    Value::Array(blocks)
}

/// What the service did, or why not.
fn taken(status: StatusCode, answer: &[u8]) -> Result<Value, ChatError> {
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(ChatError::Limited(WAIT));
    }
    let answer: Value = serde_json::from_slice(answer).map_err(|_| ChatError::Failed)?;
    if answer["ok"] == true {
        return Ok(answer);
    }
    Err(match answer["error"].as_str().unwrap_or_default() {
        "invalid_auth"
        | "not_authed"
        | "account_inactive"
        | "token_revoked"
        | "token_expired"
        | "not_allowed_token_type" => ChatError::Refused,
        "ratelimited" => ChatError::Limited(WAIT),
        "cannot_dm_bot" | "user_disabled" => ChatError::Blocked,
        _ => ChatError::Failed,
    })
}

impl Messenger for Slack {
    async fn send(&self, chat: &str, text: &str, buttons: &[Button]) -> Result<String, ChatError> {
        let answer = self
            .call("chat.postMessage", &self.message(chat, text, buttons))
            .await?;
        let ts = answer["ts"].as_str();
        ts.map(str::to_owned).ok_or(ChatError::Failed)
    }

    async fn rewrite(
        &self,
        chat: &str,
        message_id: &str,
        text: &str,
        buttons: &[Button],
    ) -> Result<Option<String>, ChatError> {
        let mut body = self.message(chat, text, buttons);
        body["ts"] = message_id.into();
        if buttons.is_empty() {
            body["blocks"] = json!([]);
        }
        self.call("chat.update", &body).await?;
        Ok(None)
    }

    async fn retract(&self, chat: &str, message_id: &str) -> Result<(), ChatError> {
        let body = json!({"channel": split(chat).0, "ts": message_id});
        self.call("chat.delete", &body).await.map(|_| ())
    }

    async fn unbutton(&self, chat: &str, message_id: &str) -> Result<(), ChatError> {
        let body = json!({"channel": split(chat).0, "ts": message_id, "blocks": []});
        self.call("chat.update", &body).await.map(|_| ())
    }

    /// The press was taken as it arrived; here only what there is to say, seen by who pressed.
    async fn acknowledge(
        &self,
        chat: &str,
        press_id: &str,
        said: Option<&str>,
    ) -> Result<(), ChatError> {
        let Some(said) = said else {
            return Ok(());
        };
        let mut body = self.message(chat, said, &[]);
        body["user"] = press_id.into();
        self.call("chat.postEphemeral", &body).await.map(|_| ())
    }

    /// Slack has no sign of typing for a bot.
    async fn typing(&self, _chat: &str, _message_id: Option<&str>) -> Result<(), ChatError> {
        Ok(())
    }

    fn typing_lasts(&self) -> Duration {
        Duration::from_secs(10 * 60)
    }

    fn limit(&self) -> usize {
        SECTION
    }

    async fn send_file(&self, chat: &str, file: OutFile<'_>) -> Result<String, ChatError> {
        let form = format!("filename={}&length={}", encode(file.name), file.bytes.len());
        let form = form.into_bytes();
        let form_type = "application/x-www-form-urlencoded";
        let asked_for =
            waiting(|| self.once("files.getUploadURLExternal", form_type, form.clone())).await?;
        let (Some(url), Some(id)) = (
            asked_for["upload_url"].as_str(),
            asked_for["file_id"].as_str(),
        ) else {
            return Err(ChatError::Failed);
        };
        if !of_the_service(url, &self.api, &[".slack.com"]) {
            return Err(ChatError::Failed);
        }
        let upload = asked(Method::POST, url, None, file.mime, file.bytes.to_vec())?;
        let (status, _) = exchange(&self.http, upload, LARGEST_ANSWER, MOVE).await?;
        if !status.is_success() {
            return Err(ChatError::Failed);
        }
        let (channel, thread) = split(chat);
        let mut body = json!({
            "files": [{"id": id, "title": file.name}],
            "channel_id": channel,
        });
        if let Some(thread) = thread {
            body["thread_ts"] = thread.into();
        }
        self.call("files.completeUploadExternal", &body).await?;
        Ok(id.to_owned())
    }

    async fn fetch(&self, id: &str, limit: usize) -> Result<Vec<u8>, ChatError> {
        if !of_the_service(id, &self.api, &[".slack.com"]) {
            return Err(ChatError::Failed);
        }
        let request = asked(
            Method::GET,
            id,
            Some(&self.bearer()),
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

/// The open line of Socket Mode.
pub struct SlackLine {
    socket: Socket,
    /// The id of the bot, to tell its mentions and its own messages.
    me: String,
}

impl SlackLine {
    /// The next thing a person wrote or pressed, taking everything said as it arrives. Fails when
    /// the line is over, to be opened again.
    ///
    /// # Errors
    ///
    /// Fails when the line breaks, stays quiet for too long or the service asks to open another.
    pub async fn next(&mut self) -> Result<Inbound, ChatError> {
        loop {
            let said = tokio::time::timeout(QUIET, self.socket.next())
                .await
                .map_err(|_| ChatError::Unreachable)??;
            let envelope: Value = serde_json::from_str(&said).map_err(|_| ChatError::Failed)?;
            if envelope["type"] == "disconnect" {
                return Err(ChatError::Unreachable);
            }
            let Some(id) = envelope["envelope_id"].as_str() else {
                continue;
            };
            self.socket
                .say(json!({"envelope_id": id}).to_string())
                .await?;
            let payload = &envelope["payload"];
            let heard = match envelope["type"].as_str() {
                Some("events_api") => written(payload, &self.me),
                Some("interactive") => pressed(payload),
                _ => None,
            };
            if let Some(heard) = heard {
                return Ok(heard);
            }
        }
    }
}

/// The place a message was written in: the person's own chat, or the thread it began or is in.
fn place(channel: &str, ts: &str, thread: Option<&str>) -> (String, bool) {
    match channel.starts_with('D') {
        true => (channel.to_owned(), false),
        false => (format!("{channel}:{}", thread.unwrap_or(ts)), true),
    }
}

/// The text without the mention of the bot, and as typed.
fn typed(text: &str, me: &str) -> String {
    let text = text.replace(&format!("<@{me}>"), " ");
    let mut plain = String::with_capacity(text.len());
    let mut rest = text.as_str();
    // Links arrive as `<address|label>`.
    while let Some(start) = rest.find('<') {
        let Some(end) = rest[start..].find('>') else {
            break;
        };
        plain.push_str(&rest[..start]);
        let inside = &rest[start + 1..start + end];
        plain.push_str(inside.split('|').next().unwrap_or_default());
        rest = &rest[start + end + 1..];
    }
    plain.push_str(rest);
    plain
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}

/// A message to the bot: in its own chat, or one that mentions it.
fn written(payload: &Value, me: &str) -> Option<Inbound> {
    let event = &payload["event"];
    let kind = event["type"].as_str()?;
    let direct = kind == "message" && event["channel_type"] == "im";
    let asked_of_it = direct || kind == "app_mention";
    let plain = matches!(
        event["subtype"].as_str(),
        None | Some("file_share" | "thread_broadcast")
    );
    let user = event["user"].as_str()?;
    if !asked_of_it || !plain || !event["bot_id"].is_null() || user == me {
        return None;
    }
    let channel = event["channel"].as_str()?;
    let ts = event["ts"].as_str()?;
    let thread = event["thread_ts"].as_str();
    let (chat, shared) = place(channel, ts, thread);
    let text = typed(event["text"].as_str().unwrap_or_default(), me);
    let said = match event["files"].as_array().and_then(|files| files.first()) {
        Some(file) => Said::File(SentFile {
            id: file["url_private_download"].as_str()?.to_owned(),
            name: file["name"].as_str().map(str::to_owned),
            bytes: file["size"].as_u64(),
            voice: false,
            caption: text,
        }),
        None => Said::Text(text),
    };
    let shares = event["attachments"].as_array();
    let forwarded = shares.is_some_and(|all| all.iter().any(|one| one["is_share"] == true));
    Some(Inbound {
        key: payload["event_id"].as_str()?.to_owned(),
        chat,
        user: user.to_owned(),
        message_id: Some(ts.to_owned()),
        replied: thread.filter(|thread| *thread != ts).map(str::to_owned),
        at: ts
            .split('.')
            .next()?
            .parse::<i64>()
            .ok()
            .map(|at| at * 1000),
        forwarded,
        shared,
        said,
    })
}

fn pressed(payload: &Value) -> Option<Inbound> {
    if payload["type"] != "block_actions" {
        return None;
    }
    let user = payload["user"]["id"].as_str()?;
    let message = &payload["message"];
    let ts = message["ts"].as_str()?;
    let channel = payload["channel"]["id"].as_str()?;
    let (chat, shared) = place(channel, ts, message["thread_ts"].as_str());
    Some(Inbound {
        key: payload["trigger_id"].as_str()?.to_owned(),
        chat,
        user: user.to_owned(),
        message_id: Some(ts.to_owned()),
        replied: None,
        at: None,
        forwarded: false,
        shared,
        said: Said::Press {
            id: user.to_owned(),
            data: payload["actions"][0]["value"].as_str()?.to_owned(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mention(channel: &str, text: &str, extra: &Value) -> Value {
        let mut event = json!({
            "type": "app_mention",
            "user": "U1",
            "channel": channel,
            "ts": "1700000000.000100",
            "text": text,
        });
        for (name, value) in extra.as_object().into_iter().flatten() {
            event[name.as_str()] = value.clone();
        }
        json!({"event_id": "Ev1", "event": event})
    }

    #[test]
    fn a_mention_is_heard_in_its_thread_without_the_name_of_the_bot() {
        let payload = mention(
            "C1",
            "<@U0> veja <http://example.com|isto> &amp; diga",
            &json!({}),
        );

        let heard = written(&payload, "U0");

        let expected = Said::Text("veja http://example.com & diga".to_owned());
        let place = |one: &Inbound| (one.chat.clone(), one.shared);
        assert_eq!(heard.as_ref().map(|one| one.said.clone()), Some(expected));
        assert_eq!(
            heard.as_ref().map(place),
            Some(("C1:1700000000.000100".to_owned(), true))
        );
    }

    #[test]
    fn a_bot_its_own_words_and_edits_are_not_heard() {
        for extra in [
            json!({"bot_id": "B1"}),
            json!({"user": "U0"}),
            json!({"subtype": "message_changed"}),
            json!({"type": "message", "channel_type": "channel"}),
        ] {
            assert_eq!(written(&mention("C1", "oi", &extra), "U0"), None, "{extra}");
        }
    }
}
