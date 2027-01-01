//! What is asked of the WhatsApp Cloud API of Meta, and what Meta asks of the address it was
//! given. Written from its public documentation. No error carries a key, a number nor anything
//! the other side said.

mod setup;

use std::{fmt, str, time::Duration};

use http_body_util::Full;
use hyper::{Request, StatusCode, body::Bytes, header};
use ring::hmac;
use serde::Deserialize;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::{
    Address, Http,
    chat::{
        Button, ChatError, Inbound, Messenger, OutFile, Said, SentFile, exchange, form, posted, uri,
    },
};

pub use setup::{NumberAccount, Review, SetupError};

pub const WHATSAPP_API: &str = "https://graph.facebook.com";
/// Where Meta keeps what people send, besides the API itself.
const MEDIA_HOST: &str = "lookaside.fbsbx.com";
const VERSION: &str = "v23.0";
const ASK: Duration = Duration::from_secs(10);
const MOVE: Duration = Duration::from_secs(120);
const LARGEST_ANSWER: usize = 64 * 1024;
/// How long one "typing" is shown.
const TYPING: Duration = Duration::from_secs(20);
/// What the service takes of buttons: beyond these, they go in a list.
const BUTTONS: usize = 3;
const BUTTON_TITLE: usize = 20;
const ROWS: usize = 10;
const ROW_TITLE: usize = 24;
/// The longest text above buttons, in characters.
const BUTTONS_BODY: usize = 1024;

/// What the number of a business is asked with.
#[derive(Clone)]
pub struct Cloud {
    http: Http,
    api: String,
    token: Zeroizing<String>,
    phone_id: String,
    /// What opens a list of choices, in the language of who reads it.
    pick: &'static str,
}

impl fmt::Debug for Cloud {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Cloud(..)")
    }
}

/// Whether a text is how the service names a number.
#[must_use]
pub fn is_phone_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= 32 && text.bytes().all(|byte| byte.is_ascii_digit())
}

impl Cloud {
    /// # Errors
    ///
    /// Fails when the key or the id of the number are not shaped like them, which also keeps them
    /// from changing an address or a header.
    pub fn new(
        http: Http,
        api: &str,
        token: &str,
        phone_id: &str,
        pick: &'static str,
    ) -> Result<Self, ChatError> {
        let shaped = !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_graphic());
        if !shaped || !is_phone_id(phone_id) {
            return Err(ChatError::BadToken);
        }
        Ok(Self {
            http,
            api: api.trim_end_matches('/').to_owned(),
            token: Zeroizing::new(token.to_owned()),
            phone_id: phone_id.to_owned(),
            pick,
        })
    }

    fn address(&self, path: &str) -> String {
        format!("{}/{VERSION}/{path}", self.api)
    }

    fn authorization(&self) -> Zeroizing<String> {
        Zeroizing::new(format!("Bearer {}", *self.token))
    }

    async fn post(
        &self,
        path: &str,
        content_type: &str,
        body: Vec<u8>,
        wait: Duration,
    ) -> Result<Value, ChatError> {
        let authorization = self.authorization();
        let request = posted(
            &self.address(path),
            Some(&authorization),
            content_type,
            body,
        )?;
        let (status, answer) = exchange(&self.http, request, LARGEST_ANSWER, wait).await?;
        taken(status, &answer)
    }

    async fn get(&self, address: &str, largest: usize) -> Result<(StatusCode, Vec<u8>), ChatError> {
        let request = Request::get(uri(address)?)
            .header(header::AUTHORIZATION, self.authorization().as_str())
            .body(Full::new(Bytes::new()))
            .map_err(|_| ChatError::Failed)?;
        exchange(&self.http, request, largest, MOVE).await
    }

    /// Asks whether the number and the key are good, and returns the number people write to.
    ///
    /// # Errors
    ///
    /// Fails when the service does not answer or does not take the key.
    pub async fn number(&self) -> Result<String, ChatError> {
        #[derive(Deserialize)]
        struct Number {
            display_phone_number: String,
        }
        let address = self.address(&self.phone_id);
        let (status, answer) = self.get(&address, LARGEST_ANSWER).await?;
        let number: Number =
            serde_json::from_value(taken(status, &answer)?).map_err(|_| ChatError::Failed)?;
        Ok(number.display_phone_number)
    }

    /// Sends one message of any kind, and returns its id.
    async fn message(&self, to: &str, kind: &str, content: Value) -> Result<String, ChatError> {
        #[derive(Deserialize)]
        struct Id {
            id: String,
        }
        #[derive(Deserialize)]
        struct Sent {
            messages: Vec<Id>,
        }
        let mut body = json!({"messaging_product": "whatsapp", "to": to, "type": kind});
        body[kind] = content;
        let path = format!("{}/messages", self.phone_id);
        let answer = self
            .post(
                &path,
                "application/json",
                body.to_string().into_bytes(),
                ASK,
            )
            .await?;
        let sent: Sent = serde_json::from_value(answer).map_err(|_| ChatError::Failed)?;
        let first = sent.messages.into_iter().next();
        Ok(first.ok_or(ChatError::Failed)?.id)
    }

    /// Sends a message approved beforehand, which is all that is taken long after the person last
    /// wrote. `words` fill its blanks.
    ///
    /// # Errors
    ///
    /// Fails when the service does not take it.
    pub async fn template(
        &self,
        to: &str,
        name: &str,
        language: &str,
        words: &[&str],
    ) -> Result<String, ChatError> {
        let filled: Vec<_> = words
            .iter()
            .map(|word| json!({"type": "text", "text": word}))
            .collect();
        let content = json!({
            "name": name,
            "language": {"code": language},
            "components": [{"type": "body", "parameters": filled}],
        });
        self.message(to, "template", content).await
    }
}

impl Messenger for Cloud {
    async fn send(&self, chat: &str, text: &str, buttons: &[Button]) -> Result<String, ChatError> {
        if buttons.is_empty() {
            let content = json!({"body": text, "preview_url": false});
            return self.message(chat, "text", content).await;
        }
        // What does not fit above buttons goes before them, whole.
        let above = if text.chars().count() > BUTTONS_BODY {
            let content = json!({"body": text, "preview_url": false});
            self.message(chat, "text", content).await?;
            cut(text.lines().next().unwrap_or_default(), BUTTONS_BODY)
        } else {
            text.to_owned()
        };
        let content = interactive(&above, buttons, self.pick);
        self.message(chat, "interactive", content).await
    }

    /// A message sent cannot be changed: a new one says how it stands.
    async fn rewrite(
        &self,
        chat: &str,
        _: &str,
        text: &str,
        buttons: &[Button],
    ) -> Result<Option<String>, ChatError> {
        self.send(chat, text, buttons).await.map(Some)
    }

    async fn retract(&self, _: &str, _: &str) -> Result<(), ChatError> {
        Ok(())
    }

    async fn unbutton(&self, _: &str, _: &str) -> Result<(), ChatError> {
        Ok(())
    }

    /// There is nothing to end: what there is to say is a message.
    async fn acknowledge(&self, chat: &str, _: &str, said: Option<&str>) -> Result<(), ChatError> {
        match said {
            Some(said) => self.send(chat, said, &[]).await.map(drop),
            None => Ok(()),
        }
    }

    /// Marks the message as read, which is what the service shows "typing" with.
    async fn typing(&self, _: &str, message_id: Option<&str>) -> Result<(), ChatError> {
        let Some(message_id) = message_id else {
            return Ok(());
        };
        let body = json!({
            "messaging_product": "whatsapp",
            "status": "read",
            "message_id": message_id,
            "typing_indicator": {"type": "text"},
        });
        let path = format!("{}/messages", self.phone_id);
        self.post(
            &path,
            "application/json",
            body.to_string().into_bytes(),
            ASK,
        )
        .await?;
        Ok(())
    }

    fn typing_lasts(&self) -> Duration {
        TYPING
    }

    async fn send_file(&self, chat: &str, file: OutFile<'_>) -> Result<String, ChatError> {
        #[derive(Deserialize)]
        struct Uploaded {
            id: String,
        }
        let kind = match file.mime {
            "image/jpeg" | "image/png" => "image",
            "application/pdf" | "text/plain" => "document",
            _ => return Err(ChatError::Unsupported),
        };
        let fields = [("messaging_product", "whatsapp"), ("type", file.mime)];
        let (content_type, body) = form(&fields, "file", file)?;
        let path = format!("{}/media", self.phone_id);
        let answer = self.post(&path, &content_type, body, MOVE).await?;
        let uploaded: Uploaded = serde_json::from_value(answer).map_err(|_| ChatError::Failed)?;
        let mut content = json!({"id": uploaded.id});
        if kind == "document" {
            content["filename"] = file.name.into();
        }
        self.message(chat, kind, content).await
    }

    async fn fetch(&self, id: &str, limit: usize) -> Result<Vec<u8>, ChatError> {
        #[derive(Deserialize)]
        struct Media {
            url: String,
        }
        if !id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Err(ChatError::Failed);
        }
        let address = self.address(id);
        let (status, answer) = self.get(&address, LARGEST_ANSWER).await?;
        let media: Media =
            serde_json::from_value(taken(status, &answer)?).map_err(|_| ChatError::Failed)?;
        // The key goes with the request: only to where Meta keeps what is sent.
        if !from_the_service(&media.url, &self.api) {
            return Err(ChatError::Refused);
        }
        let (status, body) = self.get(&media.url, limit).await?;
        match status {
            StatusCode::OK => Ok(body),
            _ => Err(ChatError::Failed),
        }
    }
}

fn from_the_service(address: &str, api: &str) -> bool {
    let Ok(address) = Address::parse(address) else {
        return false;
    };
    let media = address.host() == MEDIA_HOST && address.text().starts_with("https://");
    let of_the_api = Address::parse(api).is_ok_and(|api| {
        let origin = |one: &Address| {
            let text = one.text();
            let (scheme, rest) = text.split_once("://")?;
            let host = rest.split('/').next()?;
            Some(format!("{scheme}://{host}"))
        };
        origin(&api) == origin(&address)
    });
    media || of_the_api
}

fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some(_) => {
            let kept: String = text.chars().take(most - 1).collect();
            format!("{kept}…")
        }
        None => text.to_owned(),
    }
}

/// Up to three short choices are buttons; more, or longer, are a list.
fn interactive(body: &str, buttons: &[Button], pick: &str) -> Value {
    let short = buttons.len() <= BUTTONS
        && buttons
            .iter()
            .all(|button| button.label.chars().count() <= BUTTON_TITLE);
    if short {
        let written = |button: &Button| json!({"type": "reply", "reply": {"id": button.data, "title": button.label}});
        let buttons: Vec<_> = buttons.iter().map(written).collect();
        return json!({"type": "button", "body": {"text": body}, "action": {"buttons": buttons}});
    }
    let row = |button: &Button| json!({"id": button.data, "title": cut(&button.label, ROW_TITLE)});
    let rows: Vec<_> = buttons.iter().take(ROWS).map(row).collect();
    json!({
        "type": "list",
        "body": {"text": body},
        "action": {"button": pick, "sections": [{"rows": rows}]},
    })
}

/// What the service answered, when it did what was asked.
fn taken(status: StatusCode, answer: &[u8]) -> Result<Value, ChatError> {
    #[derive(Deserialize)]
    struct Problem {
        code: i64,
    }
    let answer: Value = serde_json::from_slice(answer).map_err(|_| ChatError::Failed)?;
    let problem = answer
        .get("error")
        .and_then(|error| Problem::deserialize(error).ok());
    match problem.map(|problem| problem.code) {
        Some(131_047) => Err(ChatError::Closed),
        Some(131_026) => Err(ChatError::Blocked),
        Some(4 | 80_007 | 130_429 | 131_056) => Err(ChatError::Limited(0)),
        Some(190) => Err(ChatError::Refused),
        Some(_) => Err(ChatError::Failed),
        None if status == StatusCode::UNAUTHORIZED => Err(ChatError::Refused),
        None if status == StatusCode::TOO_MANY_REQUESTS => Err(ChatError::Limited(0)),
        None if status.is_success() => Ok(answer),
        None => Err(ChatError::Failed),
    }
}

/// Whether a body came from whoever holds the secret of the app: `header` is what Meta signs it
/// with, over its bytes as they arrived.
#[must_use]
pub fn signed_by(app_secret: &str, header: &str, body: &[u8]) -> bool {
    let Some(hexadecimal) = header.strip_prefix("sha256=") else {
        return false;
    };
    let (pairs, odd) = hexadecimal.as_bytes().as_chunks::<2>();
    let signature: Option<Vec<u8>> = pairs
        .iter()
        .map(|pair| u8::from_str_radix(str::from_utf8(pair).ok()?, 16).ok())
        .collect();
    let key = hmac::Key::new(hmac::HMAC_SHA256, app_secret.as_bytes());
    odd.is_empty()
        && signature.is_some_and(|signature| hmac::verify(&key, body, &signature).is_ok())
}

#[derive(Deserialize)]
struct Notification {
    #[serde(default)]
    entry: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    changes: Vec<Change>,
}

#[derive(Deserialize)]
struct Change {
    value: Changed,
}

#[derive(Deserialize)]
struct Changed {
    metadata: Option<Metadata>,
    #[serde(default)]
    messages: Vec<Value>,
}

#[derive(Deserialize)]
struct Metadata {
    phone_number_id: String,
}

#[derive(Deserialize)]
struct Written {
    from: String,
    id: String,
    timestamp: Option<String>,
    text: Option<Text>,
    image: Option<Media>,
    document: Option<Media>,
    audio: Option<Media>,
    video: Option<Media>,
    interactive: Option<Interactive>,
    context: Option<Context>,
}

#[derive(Deserialize)]
struct Text {
    body: String,
}

#[derive(Deserialize)]
struct Media {
    id: String,
    filename: Option<String>,
    #[serde(default)]
    caption: String,
    #[serde(default)]
    voice: bool,
}

#[derive(Deserialize)]
struct Interactive {
    button_reply: Option<Reply>,
    list_reply: Option<Reply>,
}

#[derive(Deserialize)]
struct Reply {
    id: String,
}

#[derive(Default, Deserialize)]
struct Context {
    /// The message of ours it replies to or whose button was pressed.
    id: Option<String>,
    #[serde(default)]
    forwarded: bool,
    #[serde(default)]
    frequently_forwarded: bool,
}

impl Written {
    fn inbound(self) -> Option<Inbound> {
        let context = self.context.unwrap_or_default();
        let press = self
            .interactive
            .and_then(|one| one.button_reply.or(one.list_reply));
        let photo = self.image.map(|image| Media {
            filename: Some("photo.jpg".to_owned()),
            ..image
        });
        let file = [self.audio, photo, self.document, self.video]
            .into_iter()
            .flatten()
            .next();
        let (said, message_id) = match (press, file, self.text) {
            (Some(press), _, _) => {
                let said = Said::Press {
                    id: self.id.clone(),
                    data: press.id,
                };
                (said, context.id.clone())
            }
            (None, Some(file), _) => {
                let said = Said::File(SentFile {
                    id: file.id,
                    name: file.filename,
                    bytes: None,
                    voice: file.voice,
                    caption: file.caption,
                });
                (said, Some(self.id.clone()))
            }
            (None, None, Some(text)) => (Said::Text(text.body), Some(self.id.clone())),
            (None, None, None) => return None,
        };
        let replied = match said {
            Said::Press { .. } => None,
            _ => context.id,
        };
        Some(Inbound {
            key: self.id,
            chat: self.from.clone(),
            user: self.from,
            message_id,
            replied,
            at: self
                .timestamp
                .and_then(|seconds| seconds.parse::<i64>().ok())
                .map(|seconds| seconds.saturating_mul(1000)),
            forwarded: context.forwarded || context.frequently_forwarded,
            shared: false,
            said,
        })
    }
}

/// What a notification brought to the number. Anything else it carries, such as what became of
/// what was sent, says nothing here.
#[must_use]
pub fn read_notification(body: &[u8], phone_id: &str) -> Vec<Inbound> {
    let Ok(notification) = serde_json::from_slice::<Notification>(body) else {
        return Vec::new();
    };
    notification
        .entry
        .into_iter()
        .flat_map(|entry| entry.changes)
        .map(|change| change.value)
        .filter(|value| {
            value
                .metadata
                .as_ref()
                .is_some_and(|one| one.phone_number_id == phone_id)
        })
        .flat_map(|value| value.messages)
        .filter_map(|message| serde_json::from_value::<Written>(message).ok())
        .filter_map(Written::inbound)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_is_of_these_bytes_and_of_this_secret() {
        // RFC 4231, the second case.
        let header = "sha256=5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843";
        let body = b"what do ya want for nothing?";

        assert!(signed_by("Jefe", header, body));
        assert!(!signed_by("jefe", header, body));
        assert!(!signed_by("Jefe", header, b"what do ya want for nothing!"));
        for wrong in ["", "sha256=", "sha256=zz", "sha1=5bdc", &header[..20]] {
            assert!(!signed_by("Jefe", wrong, body), "{wrong}");
        }
    }

    #[test]
    fn a_key_goes_only_to_where_the_service_keeps_files() {
        let from = |address| from_the_service(address, WHATSAPP_API);
        assert!(from(
            "https://lookaside.fbsbx.com/whatsapp_business/attachments/?mid=1"
        ));
        assert!(from("https://graph.facebook.com/v23.0/x"));
        assert!(!from("http://lookaside.fbsbx.com/x"));
        assert!(!from("https://lookaside.fbsbx.com.example.com/x"));
        assert!(!from("https://example.com/https://lookaside.fbsbx.com/x"));
        assert!(!from("https://user@lookaside.fbsbx.com/x"));
        assert!(!from("not an address"));
    }

    #[test]
    fn only_messages_to_the_number_are_read() {
        let notification = |phone_id: &str| {
            json!({"entry": [{"changes": [{"value": {
                "metadata": {"phone_number_id": phone_id},
                "statuses": [{"status": "read"}],
                "messages": [
                    {"from": "55", "id": "a", "timestamp": "2", "type": "text",
                        "text": {"body": "oi"}},
                    {"from": "55", "id": "b", "type": "interactive",
                        "context": {"id": "ours"},
                        "interactive": {"button_reply": {"id": "a:1", "title": "Sim"}}},
                    {"from": "55", "id": "c", "type": "sticker", "sticker": {"id": "s"}},
                ],
            }}]}]})
            .to_string()
        };

        let read = read_notification(notification("1").as_bytes(), "1");

        assert_eq!(read.len(), 2);
        assert_eq!(read[0].said, Said::Text("oi".to_owned()));
        assert_eq!(read[0].at, Some(2000));
        assert_eq!(read[1].message_id.as_deref(), Some("ours"));
        assert!(read_notification(notification("2").as_bytes(), "1").is_empty());
        assert!(read_notification(b"not json", "1").is_empty());
    }

    #[test]
    fn many_choices_are_a_list_and_long_names_are_cut() {
        let button = |label: &str| Button {
            label: label.to_owned().into(),
            data: "x".to_owned(),
        };
        let two = interactive("?", &[button("Sim"), button("Não")], "Ver");
        assert_eq!(two["type"], "button");
        let many: Vec<_> = (0..12).map(|_| button(&"a".repeat(40))).collect();
        let list = interactive("?", &many, "Ver");
        assert_eq!(list["type"], "list");
        let rows = list["action"]["sections"][0]["rows"].as_array();
        assert_eq!(rows.map(Vec::len), Some(ROWS));
        let title = list["action"]["sections"][0]["rows"][0]["title"].as_str();
        assert_eq!(title.map(|title| title.chars().count()), Some(ROW_TITLE));
    }
}
