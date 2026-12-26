//! What is asked of the Telegram bot API. The token is part of every address it is asked at, so
//! no error carries an address, nor anything the other side said.

use std::{fmt, time::Duration};

use http_body_util::Full;
use hyper::{Request, StatusCode, body::Bytes};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::{
    Http,
    chat::{
        Button, ChatError, Inbound, LONGEST_WAIT, Messenger, OutFile, Said, SentFile, exchange,
        form, keyed, posted, rows_by_request, uri, waiting,
    },
};

pub const TELEGRAM_API: &str = "https://api.telegram.org";

/// The longest label, in bytes, that sits beside others.
const ROOM_IN_ROW: usize = 12;
const ASK: Duration = Duration::from_secs(10);
/// A file takes longer to send or to fetch.
const MOVE: Duration = Duration::from_secs(120);
/// How long Telegram holds a request for updates open when there is none.
const HOLD_SECONDS: u64 = 30;
const HOLD: Duration = Duration::from_secs(HOLD_SECONDS + 10);
const MOST_UPDATES: u32 = 20;
/// Twenty updates with the longest messages fit.
const LARGEST_ANSWER: usize = 1024 * 1024;
const LONGEST_TOKEN: usize = 100;
const TYPING: Duration = Duration::from_secs(4);

#[derive(Debug, Deserialize)]
struct Update {
    update_id: i64,
    message: Option<Value>,
    callback_query: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct Chat {
    id: i64,
    #[serde(rename = "type", default)]
    kind: String,
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Person {
    id: i64,
    first_name: Option<String>,
    username: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Referred {
    message_id: i64,
    from: Option<Person>,
}

#[derive(Debug, Deserialize)]
struct File {
    file_id: String,
    file_name: Option<String>,
    file_size: Option<u64>,
}

/// Something written in a group the bot is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSaid {
    /// What tells it from any other that arrives, for never doing it twice.
    pub key: String,
    pub chat: String,
    pub title: String,
    /// Who wrote, and what they are called there.
    pub user: String,
    pub name: String,
    /// When it was written, in milliseconds, when the service says.
    pub at: Option<i64>,
    pub text: String,
    /// The user name of the bot whose message it replies to.
    pub replies_to: Option<String>,
}

/// What arrived, from a chat with one person or from a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    Own(Box<Inbound>),
    Group(Box<GroupSaid>),
}

/// Something written to the bot.
#[derive(Debug, Deserialize)]
struct Incoming {
    message_id: Option<i64>,
    chat: Chat,
    from: Option<Person>,
    date: Option<i64>,
    text: Option<String>,
    caption: Option<String>,
    reply_to_message: Option<Referred>,
    forward_origin: Option<Value>,
    forward_date: Option<i64>,
    /// The same picture in several sizes, the smallest first.
    #[serde(default)]
    photo: Vec<File>,
    voice: Option<File>,
    audio: Option<File>,
    video: Option<File>,
    video_note: Option<File>,
    document: Option<File>,
}

impl Incoming {
    /// What it says, from a chat with one person or from a group.
    fn heard(self, key: String) -> Option<Heard> {
        match self.chat.kind.as_str() {
            "group" | "supergroup" => self.in_group(key).map(Box::new).map(Heard::Group),
            _ => self.inbound(key).map(Box::new).map(Heard::Own),
        }
    }

    /// Only words are heard in a group: nothing sent there is fetched.
    fn in_group(self, key: String) -> Option<GroupSaid> {
        let from = self.from?;
        let replied = self.reply_to_message.and_then(|one| one.from);
        Some(GroupSaid {
            key,
            chat: self.chat.id.to_string(),
            title: self.chat.title.unwrap_or_default(),
            user: from.id.to_string(),
            name: from.first_name.unwrap_or_default(),
            at: self.date.map(|seconds| seconds.saturating_mul(1000)),
            text: self.text.or(self.caption)?,
            replies_to: replied.and_then(|person| person.username),
        })
    }

    /// What it says, when it came from a chat with one person and says something.
    fn inbound(mut self, key: String) -> Option<Inbound> {
        let from = self.from.as_ref().filter(|_| self.chat.kind == "private")?;
        let user = from.id.to_string();
        let voice = self.voice.is_some();
        let photo = self.photo.pop().map(|file| File {
            file_name: Some("photo.jpg".to_owned()),
            ..file
        });
        let file = [
            self.voice.take(),
            photo,
            self.document.take(),
            self.audio.take(),
            self.video.take(),
            self.video_note.take(),
        ]
        .into_iter()
        .flatten()
        .next();
        let said = match (file, self.text.take()) {
            (Some(file), _) => Said::File(SentFile {
                id: file.file_id,
                name: file.file_name,
                bytes: file.file_size,
                voice,
                caption: self.caption.take().unwrap_or_default(),
            }),
            (None, Some(text)) => Said::Text(text),
            (None, None) => return None,
        };
        Some(Inbound {
            key,
            chat: self.chat.id.to_string(),
            user,
            message_id: self.message_id.map(|id| id.to_string()),
            replied: self.reply_to_message.map(|one| one.message_id.to_string()),
            at: self.date.map(|seconds| seconds.saturating_mul(1000)),
            forwarded: self.forward_origin.is_some() || self.forward_date.is_some(),
            shared: false,
            said,
        })
    }
}

#[derive(Debug, Deserialize)]
struct Under {
    message_id: i64,
    chat: Chat,
}

/// A button that was pressed.
#[derive(Debug, Deserialize)]
struct Press {
    id: String,
    from: Person,
    message: Option<Under>,
    data: Option<String>,
}

impl Press {
    fn inbound(self, key: String) -> Option<Inbound> {
        let message = self.message?;
        Some(Inbound {
            key,
            chat: message.chat.id.to_string(),
            user: self.from.id.to_string(),
            message_id: Some(message.message_id.to_string()),
            replied: None,
            at: None,
            forwarded: false,
            shared: false,
            said: Said::Press {
                id: self.id,
                data: self.data?,
            },
        })
    }
}

/// One bot, at the address of the API.
#[derive(Clone)]
pub struct Bot {
    http: Http,
    api: String,
    token: Zeroizing<String>,
}

impl fmt::Debug for Bot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Bot(..)")
    }
}

impl Bot {
    /// # Errors
    ///
    /// Fails when the token is not shaped like one, which also keeps it from changing the address.
    pub fn new(http: Http, api: &str, token: &str) -> Result<Self, ChatError> {
        let shaped = token.len() <= LONGEST_TOKEN
            && token.split_once(':').is_some_and(|(number, secret)| {
                !number.is_empty()
                    && !secret.is_empty()
                    && number.bytes().all(|byte| byte.is_ascii_digit())
                    && secret
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            });
        let (api, token) = keyed(api, token, shaped)?;
        Ok(Self { http, api, token })
    }

    fn address(&self, method: &str) -> Zeroizing<String> {
        Zeroizing::new(format!("{}/bot{}/{method}", self.api, *self.token))
    }

    async fn once(
        &self,
        method: &str,
        content_type: &str,
        body: Vec<u8>,
        wait: Duration,
    ) -> Result<Value, ChatError> {
        let request = posted(&self.address(method), None, content_type, body)?;
        let (status, answer) = exchange(&self.http, request, LARGEST_ANSWER, wait).await?;
        taken(status, &answer)
    }

    /// Asks once more when Telegram says to wait a little.
    async fn send_to(
        &self,
        method: &str,
        content_type: &str,
        body: Vec<u8>,
        wait: Duration,
    ) -> Result<Value, ChatError> {
        waiting(|| self.once(method, content_type, body.clone(), wait)).await
    }

    async fn ask<T: DeserializeOwned>(
        &self,
        method: &str,
        body: Value,
        wait: Duration,
    ) -> Result<T, ChatError> {
        let body = body.to_string().into_bytes();
        let result = self.send_to(method, "application/json", body, wait).await?;
        serde_json::from_value(result).map_err(|_| ChatError::Failed)
    }

    /// The user name of the bot, which also tells whether the token is good.
    ///
    /// # Errors
    ///
    /// Fails when Telegram does not answer or does not take the token.
    pub async fn name(&self) -> Result<String, ChatError> {
        #[derive(Deserialize)]
        struct Me {
            username: String,
        }
        let me: Me = self.ask("getMe", json!({}), ASK).await?;
        Ok(me.username)
    }

    /// What arrived from `offset` on, waiting for something when there is nothing, each with its
    /// number. Asking past an update confirms it. One that says nothing of use has no content.
    ///
    /// # Errors
    ///
    /// Fails when Telegram does not answer or does not take the token.
    pub async fn updates(&self, offset: i64) -> Result<Vec<(i64, Option<Heard>)>, ChatError> {
        let body = json!({
            "offset": offset,
            "timeout": HOLD_SECONDS,
            "limit": MOST_UPDATES,
            "allowed_updates": ["message", "callback_query"],
        });
        let updates: Vec<Update> = self.ask("getUpdates", body, HOLD).await?;
        let read = |update: Update| {
            let key = update.update_id.to_string();
            let pressed = update
                .callback_query
                .and_then(|press| serde_json::from_value::<Press>(press).ok())
                .and_then(|press| press.inbound(key.clone()))
                .map(|press| Heard::Own(Box::new(press)));
            let written = update
                .message
                .and_then(|message| serde_json::from_value::<Incoming>(message).ok())
                .and_then(|message| message.heard(key));
            (update.update_id, pressed.or(written))
        };
        Ok(updates.into_iter().map(read).collect())
    }
}

impl Messenger for Bot {
    async fn send(&self, chat: &str, text: &str, buttons: &[Button]) -> Result<String, ChatError> {
        let mut body = plain(chat, text);
        if let Some(keyboard) = keyboard(buttons) {
            body["reply_markup"] = keyboard;
        }
        let sent: Referred = self.ask("sendMessage", body, ASK).await?;
        Ok(sent.message_id.to_string())
    }

    async fn rewrite(
        &self,
        chat: &str,
        message_id: &str,
        text: &str,
        buttons: &[Button],
    ) -> Result<Option<String>, ChatError> {
        let mut body = plain(chat, text);
        body["message_id"] = number(message_id)?;
        if let Some(keyboard) = keyboard(buttons) {
            body["reply_markup"] = keyboard;
        }
        self.ask::<Value>("editMessageText", body, ASK).await?;
        Ok(None)
    }

    async fn retract(&self, chat: &str, message_id: &str) -> Result<(), ChatError> {
        let body = json!({"chat_id": number(chat)?, "message_id": number(message_id)?});
        self.ask::<Value>("deleteMessage", body, ASK).await?;
        Ok(())
    }

    async fn unbutton(&self, chat: &str, message_id: &str) -> Result<(), ChatError> {
        let body = json!({"chat_id": number(chat)?, "message_id": number(message_id)?});
        self.ask::<Value>("editMessageReplyMarkup", body, ASK)
            .await?;
        Ok(())
    }

    /// Ends the waiting of the pressed button.
    async fn acknowledge(
        &self,
        _: &str,
        press_id: &str,
        said: Option<&str>,
    ) -> Result<(), ChatError> {
        let body = json!({"callback_query_id": press_id, "text": said});
        self.ask::<Value>("answerCallbackQuery", body, ASK).await?;
        Ok(())
    }

    async fn typing(&self, chat: &str, _: Option<&str>) -> Result<(), ChatError> {
        let body = json!({"chat_id": number(chat)?, "action": "typing"});
        self.ask::<Value>("sendChatAction", body, ASK).await?;
        Ok(())
    }

    fn typing_lasts(&self) -> Duration {
        TYPING
    }

    async fn send_file(&self, chat: &str, file: OutFile<'_>) -> Result<String, ChatError> {
        let (content_type, body) = form(&[("chat_id", chat)], "document", file)?;
        let sent = self
            .send_to("sendDocument", &content_type, body, MOVE)
            .await?;
        let sent: Referred = serde_json::from_value(sent).map_err(|_| ChatError::Failed)?;
        Ok(sent.message_id.to_string())
    }

    async fn fetch(&self, id: &str, limit: usize) -> Result<Vec<u8>, ChatError> {
        #[derive(Deserialize)]
        struct Kept {
            file_path: String,
        }
        let kept: Kept = self.ask("getFile", json!({"file_id": id}), ASK).await?;
        // It goes into an address with the token: nothing in it may lead elsewhere.
        let path = &kept.file_path;
        let plain_path = path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-./".contains(&byte));
        if !plain_path || path.contains("..") || path.starts_with('/') {
            return Err(ChatError::Failed);
        }
        let address = Zeroizing::new(format!("{}/file/bot{}/{path}", self.api, *self.token));
        let request = Request::get(uri(&address)?)
            .body(Full::new(Bytes::new()))
            .map_err(|_| ChatError::Failed)?;
        let (status, body) = exchange(&self.http, request, limit, MOVE).await?;
        match status {
            StatusCode::OK => Ok(body),
            _ => Err(ChatError::Failed),
        }
    }
}

/// What Telegram answered, when it did what was asked.
fn taken(status: StatusCode, answer: &[u8]) -> Result<Value, ChatError> {
    #[derive(Default, Deserialize)]
    struct Parameters {
        retry_after: Option<u64>,
    }
    #[derive(Deserialize)]
    struct Answer {
        ok: bool,
        result: Option<Value>,
        #[serde(default)]
        parameters: Parameters,
    }
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND) {
        return Err(ChatError::Refused);
    }
    if status == StatusCode::FORBIDDEN {
        return Err(ChatError::Blocked);
    }
    let answer: Option<Answer> = serde_json::from_slice(answer).ok();
    if status == StatusCode::TOO_MANY_REQUESTS {
        let wait = answer.and_then(|answer| answer.parameters.retry_after);
        return Err(ChatError::Limited(wait.unwrap_or(LONGEST_WAIT)));
    }
    answer
        .filter(|answer| answer.ok && status.is_success())
        .and_then(|answer| answer.result)
        .ok_or(ChatError::Failed)
}

fn number(id: &str) -> Result<Value, ChatError> {
    let number: i64 = id.parse().map_err(|_| ChatError::Failed)?;
    Ok(number.into())
}

/// A message as it is, with nothing in it taken as formatting or looked up.
fn plain(chat: &str, text: &str) -> Value {
    let chat: Value = chat
        .parse::<i64>()
        .map_or_else(|_| chat.into(), Value::from);
    json!({"chat_id": chat, "text": text, "link_preview_options": {"is_disabled": true}})
}

/// The buttons under a message, when it has some.
fn keyboard(buttons: &[Button]) -> Option<Value> {
    if buttons.is_empty() {
        return None;
    }
    let written = |button: &Button| json!({"text": button.label, "callback_data": button.data});
    if let Some(rows) = rows_by_request(buttons) {
        let rows: Vec<Vec<_>> = rows
            .into_iter()
            .map(|row| row.iter().map(written).collect())
            .collect();
        return Some(json!({"inline_keyboard": rows}));
    }
    let row: Vec<_> = buttons.iter().map(written).collect();
    // Three or more, when long, would be cut side by side: each gets a row of its own.
    let long = buttons
        .iter()
        .any(|button| button.label.len() > ROOM_IN_ROW);
    let rows: Vec<_> = match buttons.len() > 2 && long {
        true => row.into_iter().map(|button| vec![button]).collect(),
        false => vec![row],
    };
    Some(json!({"inline_keyboard": rows}))
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn a_token_cannot_change_the_address_it_is_in() -> Result<()> {
        assert!(Bot::new(Http::new()?, TELEGRAM_API, "123:abc_-D9").is_ok());
        for token in [
            "", "abc", "1:", ":a", "1:a/../b", "1:a?x=1", "1:a b", "a:b", "1:á",
        ] {
            assert!(
                Bot::new(Http::new()?, TELEGRAM_API, token).is_err(),
                "{token}"
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn no_error_carries_the_token() -> Result<()> {
        // Nobody listens there.
        let bot = Bot::new(Http::new()?, "http://127.0.0.1:1", "77:TOPSECRET")?;

        let error = bot.name().await.err();

        assert_eq!(error, Some(ChatError::Unreachable));
        let said = format!("{error:?} {bot:?}");
        assert!(!said.contains("TOPSECRET"), "{said}");
        Ok(())
    }

    #[test]
    fn a_refusal_says_why() {
        let answer = |status, body: &str| taken(status, body.as_bytes()).err();
        assert_eq!(
            answer(StatusCode::FORBIDDEN, "{}"),
            Some(ChatError::Blocked)
        );
        assert_eq!(
            answer(
                StatusCode::TOO_MANY_REQUESTS,
                r#"{"ok":false,"parameters":{"retry_after":7}}"#
            ),
            Some(ChatError::Limited(7))
        );
        assert_eq!(
            answer(StatusCode::OK, r#"{"ok":false}"#),
            Some(ChatError::Failed)
        );
    }

    #[test]
    fn what_arrives_is_read_whatever_its_kind() -> Result<()> {
        let read = |message: Value| -> Result<Option<Inbound>> {
            let message: Incoming = serde_json::from_value(message)?;
            Ok(message.inbound("7".to_owned()))
        };
        let from = json!({"id": 5});
        let chat = json!({"id": 5, "type": "private"});
        let photo = json!({
            "from": from, "chat": chat, "caption": "olha",
            "photo": [{"file_id": "small"}, {"file_id": "big", "file_size": 9}],
        });
        let said = read(photo)?.map(|one| one.said);
        assert!(
            matches!(&said, Some(Said::File(file)) if file.id == "big" && file.caption == "olha"),
            "{said:?}"
        );
        let forwarded = json!({"from": from, "chat": chat, "text": "x", "forward_date": 1});
        assert!(read(forwarded)?.is_some_and(|one| one.forwarded));
        let group = json!({"from": from, "chat": {"id": -1, "type": "group"}, "text": "x"});
        assert_eq!(read(group)?, None);
        assert_eq!(read(json!({"from": from, "chat": chat}))?, None);
        Ok(())
    }
}
