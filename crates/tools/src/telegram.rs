//! What is asked of the Telegram bot API. The token is part of every address it is asked at, so
//! no error carries an address, nor anything the other side said.

use std::{borrow::Cow, fmt, time::Duration};

use http_body_util::Full;
use hyper::{Method, Request, StatusCode, body::Bytes, header};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::time::timeout;
use zeroize::Zeroizing;

use crate::{Address, Http, http::read_body};

pub const TELEGRAM_API: &str = "https://api.telegram.org";
/// What one message may have, counted as Telegram counts: in UTF-16 units.
pub const MESSAGE_LIMIT: usize = 4096;

/// The longest label, in bytes, that sits beside others.
const ROOM_IN_ROW: usize = 12;
const ASK: Duration = Duration::from_secs(10);
/// How long Telegram holds a request for updates open when there is none.
const HOLD_SECONDS: u64 = 30;
const HOLD: Duration = Duration::from_secs(HOLD_SECONDS + 10);
const MOST_UPDATES: u32 = 20;
/// Twenty updates with the longest messages fit.
const LARGEST_ANSWER: usize = 1024 * 1024;
const LONGEST_TOKEN: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TelegramError {
    #[error("this is not the token of a bot")]
    BadToken,
    #[error("Telegram did not answer")]
    Unreachable,
    /// The token is not, or no longer, of a bot.
    #[error("Telegram did not take the token")]
    Refused,
    #[error("Telegram did not do it")]
    Failed,
}

#[derive(Debug, Deserialize)]
pub struct Update {
    pub update_id: i64,
    pub message: Option<Incoming>,
    pub callback_query: Option<Press>,
}

#[derive(Debug, Deserialize)]
struct Chat {
    id: i64,
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct Person {
    id: i64,
}

#[derive(Debug, Deserialize)]
struct Referred {
    message_id: i64,
}

/// Something written to the bot.
#[derive(Debug, Deserialize)]
pub struct Incoming {
    chat: Chat,
    from: Option<Person>,
    pub text: Option<String>,
    reply_to_message: Option<Referred>,
}

impl Incoming {
    /// The chat and who wrote, when it came from a chat with one person.
    #[must_use]
    pub fn private(&self) -> Option<(i64, i64)> {
        let from = self.from.as_ref().filter(|_| self.chat.kind == "private")?;
        Some((self.chat.id, from.id))
    }

    /// The message this one replies to.
    #[must_use]
    pub fn replied(&self) -> Option<i64> {
        self.reply_to_message.as_ref().map(|one| one.message_id)
    }
}

#[derive(Debug, Deserialize)]
struct Under {
    message_id: i64,
    chat: Chat,
}

/// A button that was pressed.
#[derive(Debug, Deserialize)]
pub struct Press {
    pub id: String,
    from: Person,
    message: Option<Under>,
    pub data: Option<String>,
}

impl Press {
    /// The chat and who pressed.
    #[must_use]
    pub fn by(&self) -> Option<(i64, i64)> {
        Some((self.message.as_ref()?.chat.id, self.from.id))
    }

    #[must_use]
    pub fn message_id(&self) -> Option<i64> {
        self.message.as_ref().map(|message| message.message_id)
    }
}

/// A button under a message: what it says, and what comes back when pressed, up to 64 bytes.
#[derive(Debug)]
pub struct Button {
    pub label: Cow<'static, str>,
    pub data: String,
}

/// Whether a text goes whole in one message.
#[must_use]
pub fn fits(text: &str) -> bool {
    text.encode_utf16().count() <= MESSAGE_LIMIT
}

/// A text that goes in one message, ending in an ellipsis when something was left out.
#[must_use]
pub fn within_limit(mut text: String) -> String {
    if fits(&text) {
        return text;
    }
    let mut units = 0;
    let end = text.char_indices().find_map(|(at, c)| {
        units += c.len_utf16();
        (units >= MESSAGE_LIMIT).then_some(at)
    });
    text.truncate(end.unwrap_or_default());
    text.push('…');
    text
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
    pub fn new(http: Http, api: &str, token: &str) -> Result<Self, TelegramError> {
        let shaped = token.len() <= LONGEST_TOKEN
            && token.split_once(':').is_some_and(|(number, secret)| {
                !number.is_empty()
                    && !secret.is_empty()
                    && number.bytes().all(|byte| byte.is_ascii_digit())
                    && secret
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            });
        if !shaped {
            return Err(TelegramError::BadToken);
        }
        Ok(Self {
            http,
            api: api.trim_end_matches('/').to_owned(),
            token: Zeroizing::new(token.to_owned()),
        })
    }

    async fn ask<T: DeserializeOwned>(
        &self,
        method: &str,
        body: Value,
        wait: Duration,
    ) -> Result<T, TelegramError> {
        #[derive(Deserialize)]
        struct Answer<T> {
            ok: bool,
            result: Option<T>,
        }
        let address = Zeroizing::new(format!("{}/bot{}/{method}", self.api, *self.token));
        let address = Address::parse(&address).map_err(|_| TelegramError::Unreachable)?;
        let request = Request::builder()
            .method(Method::POST)
            .uri(address.uri())
            .header(header::CONTENT_TYPE, "application/json")
            .body(Full::new(Bytes::from(body.to_string())))
            .map_err(|_| TelegramError::Failed)?;
        let asked = async {
            let response = self
                .http
                .send(request)
                .await
                .map_err(|_| TelegramError::Unreachable)?;
            let status = response.status();
            if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND) {
                return Err(TelegramError::Refused);
            }
            let (body, cut) = read_body(response.into_body(), LARGEST_ANSWER)
                .await
                .map_err(|_| TelegramError::Unreachable)?;
            if cut || !status.is_success() {
                return Err(TelegramError::Failed);
            }
            let answer: Answer<T> =
                serde_json::from_slice(&body).map_err(|_| TelegramError::Failed)?;
            answer
                .result
                .filter(|_| answer.ok)
                .ok_or(TelegramError::Failed)
        };
        timeout(wait, asked)
            .await
            .map_err(|_| TelegramError::Unreachable)?
    }

    /// The user name of the bot, which also tells whether the token is good.
    ///
    /// # Errors
    ///
    /// Fails when Telegram does not answer or does not take the token.
    pub async fn name(&self) -> Result<String, TelegramError> {
        #[derive(Deserialize)]
        struct Me {
            username: String,
        }
        let me: Me = self.ask("getMe", json!({}), ASK).await?;
        Ok(me.username)
    }

    /// What arrived from `offset` on, waiting for something when there is nothing. Asking past an
    /// update confirms it.
    ///
    /// # Errors
    ///
    /// Fails when Telegram does not answer or does not take the token.
    pub async fn updates(&self, offset: i64) -> Result<Vec<Update>, TelegramError> {
        let body = json!({
            "offset": offset,
            "timeout": HOLD_SECONDS,
            "limit": MOST_UPDATES,
            "allowed_updates": ["message", "callback_query"],
        });
        self.ask("getUpdates", body, HOLD).await
    }

    /// Sends a message, with no formatting and no preview of the addresses in it: the text comes
    /// from outside. Returns its number.
    ///
    /// # Errors
    ///
    /// Fails when Telegram does not answer or refuses it.
    pub async fn send(
        &self,
        chat: i64,
        text: &str,
        buttons: &[Button],
    ) -> Result<i64, TelegramError> {
        #[derive(Deserialize)]
        struct Sent {
            message_id: i64,
        }
        let mut body = plain(chat, text);
        if !buttons.is_empty() {
            let written =
                |button: &Button| json!({"text": button.label, "callback_data": button.data});
            let row: Vec<_> = buttons.iter().map(written).collect();
            // Three or more, when long, would be cut side by side: each gets a row of its own.
            let long = buttons
                .iter()
                .any(|button| button.label.len() > ROOM_IN_ROW);
            let rows: Vec<_> = match buttons.len() > 2 && long {
                true => row.into_iter().map(|button| vec![button]).collect(),
                false => vec![row],
            };
            body["reply_markup"] = json!({"inline_keyboard": rows});
        }
        let sent: Sent = self.ask("sendMessage", body, ASK).await?;
        Ok(sent.message_id)
    }

    /// Changes a message, which also takes its buttons away.
    ///
    /// # Errors
    ///
    /// Fails when Telegram does not answer or refuses it.
    pub async fn edit(&self, chat: i64, message_id: i64, text: &str) -> Result<(), TelegramError> {
        let mut body = plain(chat, text);
        body["message_id"] = message_id.into();
        self.ask::<Value>("editMessageText", body, ASK).await?;
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when Telegram does not answer or refuses it.
    pub async fn remove_buttons(&self, chat: i64, message_id: i64) -> Result<(), TelegramError> {
        let body = json!({"chat_id": chat, "message_id": message_id});
        self.ask::<Value>("editMessageReplyMarkup", body, ASK)
            .await?;
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when Telegram does not answer or refuses it.
    pub async fn delete(&self, chat: i64, message_id: i64) -> Result<(), TelegramError> {
        let body = json!({"chat_id": chat, "message_id": message_id});
        self.ask::<Value>("deleteMessage", body, ASK).await?;
        Ok(())
    }

    /// Ends the waiting of a pressed button, saying something when there is something to say.
    ///
    /// # Errors
    ///
    /// Fails when Telegram does not answer or refuses it.
    pub async fn acknowledge(
        &self,
        press_id: &str,
        said: Option<&str>,
    ) -> Result<(), TelegramError> {
        let body = json!({"callback_query_id": press_id, "text": said});
        self.ask::<Value>("answerCallbackQuery", body, ASK).await?;
        Ok(())
    }
}

/// A message as it is, with nothing in it taken as formatting or looked up.
fn plain(chat: i64, text: &str) -> Value {
    json!({"chat_id": chat, "text": text, "link_preview_options": {"is_disabled": true}})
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

        assert_eq!(error, Some(TelegramError::Unreachable));
        let said = format!("{error:?} {bot:?}");
        assert!(!said.contains("TOPSECRET"), "{said}");
        Ok(())
    }

    #[test]
    fn a_long_text_is_cut_at_the_limit_of_a_message() {
        let long = "𝄞".repeat(MESSAGE_LIMIT);
        let cut = within_limit(long);

        assert!(fits(&cut) && cut.ends_with('…'));
        assert_eq!(cut.encode_utf16().count(), MESSAGE_LIMIT - 1);
        assert_eq!(within_limit("curto".to_owned()), "curto");
    }
}
