//! What a chat service is to the server, whichever it is: what arrives from it and what can be
//! done in one of its chats. Each service says it in its own way.

use std::{borrow::Cow, future::ready, time::Duration};

use http_body_util::Full;
use hyper::{Method, Request, StatusCode, body::Bytes, header};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::Value;
use tokio::time::{sleep, timeout};
use zeroize::Zeroizing;

use crate::{Address, Http, http::read_body};

/// What one message may have, counted in UTF-16 units, where a service takes no less.
const MESSAGE_LIMIT: usize = 4096;
/// A text longer than this many messages ends here, and the rest is read on the screen.
const MOST_PIECES: usize = 8;
/// The longest wait a service asks for that is waited here before trying once more.
pub(crate) const LONGEST_WAIT: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ChatError {
    #[error("this is not the token of a bot")]
    BadToken,
    #[error("the service did not answer")]
    Unreachable,
    /// The key is not, or no longer, good.
    #[error("the service did not take the key")]
    Refused,
    /// The person does not want to hear from the bot.
    #[error("the service says the person does not take messages")]
    Blocked,
    /// Too many were sent: it says for how long to wait.
    #[error("the service asks to wait")]
    Limited(u64),
    /// Free text is only taken for a while after the person wrote.
    #[error("the service only takes a ready message now")]
    Closed,
    /// It closed the line it keeps open, for another to be opened: no fault of anyone.
    #[error("the service asks to open the line again")]
    Reopen,
    #[error("the service does not take this kind of file")]
    Unsupported,
    #[error("the service did not do it")]
    Failed,
}

/// A button under a message: what it says, and what comes back when pressed.
#[derive(Debug, Clone)]
pub struct Button {
    pub label: Cow<'static, str>,
    pub data: String,
}

/// The buttons a row each for what they answer, when a message answers several requests of two
/// buttons or more: a button says what to do, a colon, and what it is about.
pub(crate) fn rows_by_request(buttons: &[Button]) -> Option<Vec<&[Button]>> {
    let about = |one: &Button| one.data.split_once(':').map(|(_, about)| about.to_owned());
    let rows: Vec<_> = buttons
        .chunk_by(|one, other| about(one) == about(other))
        .collect();
    (rows.len() > 1 && rows.iter().all(|row| row.len() > 1)).then_some(rows)
}

/// Something that arrived in a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inbound {
    /// What tells it from any other that arrives, for never doing it twice.
    pub key: String,
    pub chat: String,
    /// Who in the chat did it.
    pub user: String,
    /// Its message, or the one the button was under.
    pub message_id: Option<String>,
    /// The message it replies to.
    pub replied: Option<String>,
    /// When it was written, in milliseconds, when the service says.
    pub at: Option<i64>,
    /// Written by another and passed on: it is data, not what the person says.
    pub forwarded: bool,
    /// Written where others read too, as a channel, and not in the person's own chat.
    pub shared: bool,
    pub said: Said,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Text(String),
    File(SentFile),
    Press {
        /// What the service waits to be told was taken.
        id: String,
        data: String,
    },
}

/// A file or a recording that was sent, still to be fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentFile {
    /// By what the service gives it.
    pub id: String,
    /// What the person called it, when it has a name.
    pub name: Option<String>,
    /// How heavy, when the service says.
    pub bytes: Option<u64>,
    /// Spoken to be heard as a message.
    pub voice: bool,
    pub caption: String,
}

/// A file to send.
#[derive(Debug, Clone, Copy)]
pub struct OutFile<'a> {
    pub name: &'a str,
    pub mime: &'static str,
    pub bytes: &'a [u8],
}

/// What can be done in a chat.
pub trait Messenger {
    /// Sends a message, with no formatting and no preview of the addresses in it: the text comes
    /// from outside. Returns its id.
    fn send(
        &self,
        chat: &str,
        text: &str,
        buttons: &[Button],
    ) -> impl Future<Output = Result<String, ChatError>> + Send;

    /// Puts a text and its buttons in the place of a message of ours. Returns the id of the new
    /// message, where the service cannot change one.
    fn rewrite(
        &self,
        chat: &str,
        message_id: &str,
        text: &str,
        buttons: &[Button],
    ) -> impl Future<Output = Result<Option<String>, ChatError>> + Send;

    /// Takes a message of ours back, where the service can.
    fn retract(
        &self,
        chat: &str,
        message_id: &str,
    ) -> impl Future<Output = Result<(), ChatError>> + Send;

    /// Takes the buttons of a message of ours away, where the service can.
    fn unbutton(
        &self,
        chat: &str,
        message_id: &str,
    ) -> impl Future<Output = Result<(), ChatError>> + Send;

    /// Takes a pressed button, saying something when there is something to say.
    fn acknowledge(
        &self,
        chat: &str,
        press_id: &str,
        said: Option<&str>,
    ) -> impl Future<Output = Result<(), ChatError>> + Send;

    /// Shows that what `message_id` asked is being done, for a few seconds.
    fn typing(
        &self,
        chat: &str,
        message_id: Option<&str>,
    ) -> impl Future<Output = Result<(), ChatError>> + Send;

    /// How often [`Messenger::typing`] is said again while the work goes on.
    fn typing_lasts(&self) -> Duration;

    /// The most one message of the service holds, in UTF-16 units.
    fn limit(&self) -> usize {
        MESSAGE_LIMIT
    }

    /// Where what answers a message written in a shared `chat` goes, which some services have to
    /// make first, naming it `title`.
    fn place(
        &self,
        chat: &str,
        _message_id: Option<&str>,
        _title: &str,
    ) -> impl Future<Output = Result<String, ChatError>> + Send {
        ready(Ok(chat.to_owned()))
    }

    fn send_file(
        &self,
        chat: &str,
        file: OutFile<'_>,
    ) -> impl Future<Output = Result<String, ChatError>> + Send;

    /// What was sent, up to `limit` bytes, from the hosts of the service alone.
    fn fetch(
        &self,
        id: &str,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<u8>, ChatError>> + Send;
}

/// Whether a text goes whole in one message.
#[must_use]
pub fn fits(text: &str, limit: usize) -> bool {
    text.encode_utf16().count() <= limit
}

/// A text that goes in one message of `limit`, ending in an ellipsis when something was left out.
#[must_use]
pub fn within_limit(mut text: String, limit: usize) -> String {
    if fits(&text, limit) {
        return text;
    }
    text.truncate(end_of(&text, limit - 1));
    text.push('…');
    text
}

/// Where the text stops fitting in `units`.
fn end_of(text: &str, units: usize) -> usize {
    let mut taken = 0;
    let end = text.char_indices().find_map(|(at, c)| {
        taken += c.len_utf16();
        (taken > units).then_some(at)
    });
    end.unwrap_or(text.len())
}

/// A long text in as many messages as it takes, each ending where a paragraph ends, or else a
/// line, or else a word.
#[must_use]
pub fn pieces(text: &str, limit: usize) -> Vec<String> {
    let mut rest = text.trim();
    let mut pieces = Vec::new();
    while !fits(rest, limit) && pieces.len() + 1 < MOST_PIECES {
        let room = &rest[..end_of(rest, limit)];
        let cut = ["\n\n", "\n", " "]
            .iter()
            .find_map(|between| room.rfind(between).filter(|at| *at > 0))
            .unwrap_or(room.len());
        pieces.push(rest[..cut].trim_end().to_owned());
        rest = rest[cut..].trim_start();
    }
    if !rest.is_empty() {
        pieces.push(within_limit(rest.to_owned(), limit));
    }
    pieces
}

/// Sends one request to a service and reads its answer. No error carries the address, which may
/// hold the key, nor anything the other side said.
pub(crate) async fn exchange(
    http: &Http,
    request: Request<Full<Bytes>>,
    largest: usize,
    wait: Duration,
) -> Result<(StatusCode, Vec<u8>), ChatError> {
    let asked = async {
        let response = http
            .send(request)
            .await
            .map_err(|_| ChatError::Unreachable)?;
        let status = response.status();
        let (body, cut) = read_body(response.into_body(), largest)
            .await
            .map_err(|_| ChatError::Unreachable)?;
        if cut {
            return Err(ChatError::Failed);
        }
        Ok((status, body))
    };
    timeout(wait, asked)
        .await
        .map_err(|_| ChatError::Unreachable)?
}

/// Where a service's API is and the key it is asked with, once the key is shaped as one of its own,
/// which also keeps it from changing an address.
pub(crate) fn keyed(
    api: &str,
    token: &str,
    shaped: bool,
) -> Result<(String, Zeroizing<String>), ChatError> {
    if !shaped {
        return Err(ChatError::BadToken);
    }
    let api = api.trim_end_matches('/').to_owned();
    Ok((api, Zeroizing::new(token.to_owned())))
}

/// The id a service gave to what it took.
pub(crate) fn given_id(answer: &Value, field: &str) -> Result<String, ChatError> {
    let id = answer[field].as_str();
    id.map(str::to_owned).ok_or(ChatError::Failed)
}

/// The bytes of a file at an address, asked with the key where the service wants one.
pub(crate) async fn downloaded(
    http: &Http,
    address: &str,
    authorization: Option<&str>,
    largest: usize,
    wait: Duration,
) -> Result<Vec<u8>, ChatError> {
    let request = asked(
        Method::GET,
        address,
        authorization,
        "application/octet-stream",
        Vec::new(),
    )?;
    let (status, bytes) = exchange(http, request, largest, wait).await?;
    status
        .is_success()
        .then_some(bytes)
        .ok_or(ChatError::Failed)
}

/// A request with a body of one kind.
pub(crate) fn posted(
    address: &str,
    authorization: Option<&str>,
    content_type: &str,
    body: Vec<u8>,
) -> Result<Request<Full<Bytes>>, ChatError> {
    asked(Method::POST, address, authorization, content_type, body)
}

/// A request of any method with a body of one kind.
pub(crate) fn asked(
    method: Method,
    address: &str,
    authorization: Option<&str>,
    content_type: &str,
    body: Vec<u8>,
) -> Result<Request<Full<Bytes>>, ChatError> {
    let mut request = Request::builder()
        .method(method)
        .uri(uri(address)?)
        .header(header::CONTENT_TYPE, content_type);
    if let Some(authorization) = authorization {
        request = request.header(header::AUTHORIZATION, authorization);
    }
    request
        .body(Full::new(Bytes::from(body)))
        .map_err(|_| ChatError::Failed)
}

pub(crate) fn uri(address: &str) -> Result<hyper::Uri, ChatError> {
    Ok(Address::parse(address)
        .map_err(|_| ChatError::Unreachable)?
        .uri())
}

/// Asks once more when the service says to wait a little.
pub(crate) async fn waiting<T, F>(mut ask: impl FnMut() -> F) -> Result<T, ChatError>
where
    F: Future<Output = Result<T, ChatError>>,
{
    match ask().await {
        Err(ChatError::Limited(seconds)) if seconds <= LONGEST_WAIT => {
            sleep(Duration::from_secs(seconds)).await;
            ask().await
        }
        done => done,
    }
}

/// Whether a file a message names may be fetched with the key of the bot: from the service's own
/// hosts, or from where its API is, which is another only in tests.
pub(crate) fn of_the_service(address: &str, api: &str, hosts: &[&str]) -> bool {
    let Ok(at) = Address::parse(address) else {
        return false;
    };
    let host = at.host().to_ascii_lowercase();
    let theirs = hosts.iter().any(|one| {
        host == one.trim_start_matches('.') || (one.starts_with('.') && host.ends_with(one))
    });
    (at.is_encrypted() && theirs)
        || address
            .strip_prefix(api)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// A form with some fields and one file, as both services take a file. Returns its content type
/// and its body.
pub(crate) fn form(
    fields: &[(&str, &str)],
    field: &str,
    file: OutFile<'_>,
) -> Result<(String, Vec<u8>), ChatError> {
    let mut random = [0; 16];
    SystemRandom::new()
        .fill(&mut random)
        .map_err(|_| ChatError::Failed)?;
    let boundary: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    let mut body = Vec::with_capacity(file.bytes.len() + 512);
    for (name, value) in fields {
        let part = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
        body.extend_from_slice(part.as_bytes());
    }
    // A name must not end the line it is in, nor what surrounds it.
    let name = file.name.replace(['"', '\r', '\n', '\\'], "_");
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; \
         filename=\"{name}\"\r\nContent-Type: {}\r\n\r\n",
        file.mime
    );
    body.extend_from_slice(head.as_bytes());
    body.extend_from_slice(file.bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    Ok((format!("multipart/form-data; boundary={boundary}"), body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_is_cut_at_the_limit_of_a_message() {
        let long = "𝄞".repeat(MESSAGE_LIMIT);
        let cut = within_limit(long, MESSAGE_LIMIT);

        assert!(fits(&cut, MESSAGE_LIMIT) && cut.ends_with('…'));
        assert_eq!(cut.encode_utf16().count(), MESSAGE_LIMIT - 1);
        assert_eq!(within_limit("curto".to_owned(), MESSAGE_LIMIT), "curto");
    }

    #[test]
    fn a_long_answer_is_cut_where_paragraphs_end() {
        let paragraph = "palavra ".repeat(200);
        let long = [paragraph.trim(); 5].join("\n\n");

        let cut = pieces(&long, MESSAGE_LIMIT);

        assert_eq!(cut.len(), 3);
        assert!(cut.iter().all(|piece| fits(piece, MESSAGE_LIMIT)));
        assert_eq!(cut.join("\n\n"), long);
    }

    #[test]
    fn a_text_with_nowhere_to_cut_is_cut_anyway_and_not_forever() {
        let solid = "a".repeat(MESSAGE_LIMIT * 20);

        let cut = pieces(&solid, MESSAGE_LIMIT);

        assert_eq!(cut.len(), MOST_PIECES);
        assert!(cut.iter().all(|piece| fits(piece, MESSAGE_LIMIT)));
        assert!(cut.last().is_some_and(|last| last.ends_with('…')));
        assert_eq!(pieces("  ", MESSAGE_LIMIT), Vec::<String>::new());
    }

    #[test]
    fn a_name_cannot_leave_the_form() -> Result<(), ChatError> {
        let file = OutFile {
            name: "a\"\r\nX: y.txt",
            mime: "text/plain",
            bytes: b"oi",
        };

        let (_, body) = form(&[("chat_id", "1")], "document", file)?;

        let body = String::from_utf8_lossy(&body);
        assert!(body.contains("filename=\"a___X: y.txt\""), "{body}");
        Ok(())
    }
}
