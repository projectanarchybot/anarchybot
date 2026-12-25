//! A service that is only looked at, by its key: what may be read of it is a list the person
//! keeps, and nothing else can be asked. Only `GET`, only those paths, only that host, over a
//! redirect that is never followed, and the key is taken out of whatever comes back.

use std::time::Duration;

use http_body_util::Full;
use hyper::{
    Request, StatusCode, Uri,
    header::{ACCEPT, AUTHORIZATION, HeaderName, HeaderValue, USER_AGENT},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::time::timeout;
use zeroize::Zeroizing;

use crate::{
    Address, Http, McpTool, Scrubber, ToolReply, http::read_body, secret_request::OWN_HEADERS,
    text::is_hidden,
};

const MOST_READS: usize = 20;
const LONGEST_NAME: usize = 40;
const LONGEST_PATH: usize = 300;
const LONGEST_BRINGS: usize = 200;
const LONGEST_GAP: usize = 100;
/// A larger answer is not read at all: half of one says the wrong thing.
const LARGEST_ANSWER: usize = 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(15);
/// Some services turn away who does not say what it is.
const CLIENT: &str = "personal-assistant";

/// One thing that may be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyedRead {
    /// A short name, which is the name of its tool.
    pub name: String,
    /// Under the address of the service. `{gap}` is filled by whoever reads.
    pub path: String,
    /// What it brings, in few words.
    pub brings: String,
}

/// How a service is read by its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByKey {
    /// The header the key goes in as it is. Without one, `Authorization: Bearer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub reads: Vec<KeyedRead>,
}

/// Why a read brought nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyedProblem {
    Offline,
    Slow,
    /// It does not take the key.
    Refused,
    /// It takes the key, which may not see this.
    Forbidden,
    /// Too many requests were made.
    Busy,
    /// It sends somewhere else.
    Moved,
    Missing,
    Failing,
    /// The answer is not in the form that was expected.
    Shape,
}

impl KeyedProblem {
    /// What a bot is told.
    fn said(self) -> &'static str {
        match self {
            Self::Offline => "the address did not answer",
            Self::Slow => "it took too long to answer",
            Self::Refused => "it refused the key, which only the person can change in the settings",
            Self::Forbidden => {
                "this key may not see this, which only the person can change in the settings"
            }
            Self::Busy => "it says too many requests were made: try later",
            Self::Moved => "it sends to another place, which is not followed",
            Self::Missing => "it has nothing at this path",
            Self::Failing => "it answered with an error of its own",
            Self::Shape => "it answered in another form than the one expected",
        }
    }

    /// Whether only another key would do.
    #[must_use]
    pub fn is_of_the_key(self) -> bool {
        matches!(self, Self::Refused | Self::Forbidden)
    }

    /// Whether every other read would be told the same.
    fn is_of_the_service(self) -> bool {
        matches!(
            self,
            Self::Offline | Self::Slow | Self::Refused | Self::Busy
        )
    }
}

impl ByKey {
    /// # Errors
    ///
    /// Fails, saying why, when something in it cannot be used.
    pub fn check(&self) -> Result<(), &'static str> {
        if let Some(header) = &self.header {
            let name = HeaderName::from_bytes(header.as_bytes());
            if !name.is_ok_and(|name| !OWN_HEADERS.contains(&name.as_str())) {
                return Err("this header cannot carry a key");
            }
        }
        if !(1..=MOST_READS).contains(&self.reads.len()) {
            return Err("say from 1 to 20 things that may be read");
        }
        for (at, read) in self.reads.iter().enumerate() {
            if !is_word(&read.name) {
                return Err("a name of what is read has small letters, digits and _ only");
            }
            if self.reads[..at].iter().any(|one| one.name == read.name) {
                return Err("two things to read have the same name");
            }
            let brings = read.brings.trim();
            if brings.is_empty()
                || brings.chars().count() > LONGEST_BRINGS
                || brings.contains(is_hidden)
            {
                return Err("say in few words what each one brings");
            }
            if !is_path(&read.path) {
                return Err("a path begins with / and stays under the address");
            }
        }
        Ok(())
    }
}

/// A name of a read or of a gap.
fn is_word(word: &str) -> bool {
    (1..=LONGEST_NAME).contains(&word.len())
        && word
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// Whether a path, its gaps still open, can lead nowhere but under the address.
fn is_path(path: &str) -> bool {
    let mut outside = String::new();
    let mut rest = path;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((gap, after)) = after.split_once('}') else {
            return false;
        };
        if !is_word(gap) {
            return false;
        }
        outside.push_str(before);
        outside.push('x');
        rest = after;
    }
    outside.push_str(rest);
    path.len() <= LONGEST_PATH && !outside.contains('}') && stays_under(&outside)
}

/// Nothing encoded, no other host and no step up: what is left can only be read as written.
fn stays_under(path: &str) -> bool {
    let before_query = path.split('?').next().unwrap_or_default();
    path.starts_with('/')
        && path
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'\\' | b'#' | b'@' | b'%'))
        && before_query
            .split('/')
            .skip(1)
            .all(|part| !matches!(part, "." | ".."))
        && !before_query.contains("//")
}

/// The names between braces.
fn gaps(path: &str) -> impl Iterator<Item = &str> {
    path.split('{')
        .skip(1)
        .filter_map(|after| after.split_once('}'))
        .map(|(gap, _)| gap)
}

/// The path with its gaps filled by checked values: letters, digits and `. _ ~ -` alone.
fn filled(path: &str, values: &Value) -> Result<String, &'static str> {
    let mut filled = String::new();
    let mut rest = path;
    while let Some((before, after)) = rest.split_once('{') {
        let (gap, after) = after.split_once('}').ok_or("this path cannot be read")?;
        let value = values
            .get(gap)
            .and_then(Value::as_str)
            .ok_or("a value of the path is missing")?;
        let plain = (1..=LONGEST_GAP).contains(&value.len())
            // A step, refused wherever the gap is.
            && !matches!(value, "." | "..")
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._~-".contains(&byte));
        if !plain {
            return Err("a value of the path has only letters, digits and . _ ~ -");
        }
        filled.push_str(before);
        filled.push_str(value);
        rest = after;
    }
    filled.push_str(rest);
    if stays_under(&filled) {
        Ok(filled)
    } else {
        Err("these values would leave the path")
    }
}

/// A service read by its key.
pub struct KeyedServer {
    http: Http,
    address: Address,
    by_key: ByKey,
    key: Zeroizing<String>,
}

impl std::fmt::Debug for KeyedServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyedServer(..)")
    }
}

impl KeyedServer {
    #[must_use]
    pub fn new(http: Http, address: Address, by_key: ByKey, key: Zeroizing<String>) -> Self {
        Self {
            http,
            address,
            by_key,
            key,
        }
    }

    /// One tool for each thing that may be read. Nothing is asked to know them.
    #[must_use]
    pub fn tools(&self) -> Vec<McpTool> {
        let tool = |read: &KeyedRead| {
            let names: Vec<_> = gaps(&read.path).collect();
            let properties: Map<String, Value> = names
                .iter()
                .map(|gap| ((*gap).to_owned(), json!({"type": "string"})))
                .collect();
            McpTool {
                name: read.name.clone(),
                description: format!("{} Only reads.", read.brings.trim()),
                charges: None,
                input_schema: json!({
                    "type": "object", "properties": properties, "required": names
                }),
                reads: true,
            }
        };
        self.by_key.reads.iter().map(tool).collect()
    }

    /// What a use of one of its tools answers, and why it brought nothing, if it did not.
    pub async fn call(&self, name: &str, values: &Value) -> (ToolReply, Option<KeyedProblem>) {
        let Some(read) = self.by_key.reads.iter().find(|read| read.name == name) else {
            return (ToolReply::failed("There is no such thing to read."), None);
        };
        let path = match filled(&read.path, values) {
            Ok(path) => path,
            Err(why) => return (ToolReply::failed(format!("Nothing was read: {why}.")), None),
        };
        match self.read(&path).await {
            Ok(text) => (ToolReply::done(text), None),
            Err(problem) => (
                ToolReply::failed(format!("Nothing was read: {}.", problem.said())),
                Some(problem),
            ),
        }
    }

    /// Reads, once, each thing that needs no value. Stops at what every other would be told too.
    pub async fn check(&self) -> Vec<(String, Option<KeyedProblem>)> {
        let mut tried = Vec::new();
        for read in &self.by_key.reads {
            if gaps(&read.path).next().is_some() {
                continue;
            }
            let (_, problem) = self.call(&read.name, &Value::Null).await;
            tried.push((read.name.clone(), problem));
            if problem.is_some_and(KeyedProblem::is_of_the_service) {
                break;
            }
        }
        tried
    }

    /// Where a filled path is asked, never another host.
    fn target(&self, path: &str) -> Option<Uri> {
        let uri = self.address.join(path.strip_prefix('/')?)?;
        (uri.authority() == self.address.uri().authority()).then_some(uri)
    }

    /// The only request there is: a `GET`, whose answer is JSON with the key taken out of it.
    async fn read(&self, path: &str) -> Result<String, KeyedProblem> {
        let uri = self.target(path).ok_or(KeyedProblem::Missing)?;
        let (name, value) = match &self.by_key.header {
            Some(header) => (
                HeaderName::from_bytes(header.as_bytes()).map_err(|_| KeyedProblem::Refused)?,
                Zeroizing::new(self.key.to_string()),
            ),
            None => (
                AUTHORIZATION,
                Zeroizing::new(format!("Bearer {}", *self.key)),
            ),
        };
        let mut value = HeaderValue::from_str(&value).map_err(|_| KeyedProblem::Refused)?;
        value.set_sensitive(true);
        let request = Request::get(uri)
            .header(name, value)
            .header(ACCEPT, "application/json")
            .header(USER_AGENT, CLIENT)
            .body(Full::default())
            .map_err(|_| KeyedProblem::Missing)?;
        let asked = async {
            let response = self
                .http
                .send(request)
                .await
                .map_err(|_| KeyedProblem::Offline)?;
            if let Some(problem) = problem_of(response.status()) {
                return Err(problem);
            }
            let (body, more) = read_body(response.into_body(), LARGEST_ANSWER)
                .await
                .map_err(|_| KeyedProblem::Offline)?;
            if more {
                return Err(KeyedProblem::Shape);
            }
            let answer: Value = serde_json::from_slice(&body).map_err(|_| KeyedProblem::Shape)?;
            Ok(Scrubber::new([self.key.as_str()]).scrub(&answer.to_string()))
        };
        timeout(PATIENCE, asked)
            .await
            .map_err(|_| KeyedProblem::Slow)?
    }
}

fn problem_of(status: StatusCode) -> Option<KeyedProblem> {
    match status {
        status if status.is_success() => None,
        StatusCode::UNAUTHORIZED => Some(KeyedProblem::Refused),
        StatusCode::FORBIDDEN => Some(KeyedProblem::Forbidden),
        StatusCode::TOO_MANY_REQUESTS => Some(KeyedProblem::Busy),
        StatusCode::NOT_FOUND => Some(KeyedProblem::Missing),
        status if status.is_redirection() => Some(KeyedProblem::Moved),
        _ => Some(KeyedProblem::Failing),
    }
}

#[cfg(test)]
mod tests {
    use std::{io::ErrorKind, net::TcpListener};

    use anyhow::{Context, Result};

    use super::*;

    fn read(name: &str, path: &str) -> KeyedRead {
        KeyedRead {
            name: name.to_owned(),
            path: path.to_owned(),
            brings: "Things.".to_owned(),
        }
    }

    fn by_key(header: Option<&str>, reads: Vec<KeyedRead>) -> ByKey {
        ByKey {
            header: header.map(str::to_owned),
            reads,
        }
    }

    #[test]
    fn only_what_stays_under_the_address_is_kept() {
        let good = by_key(
            Some("access_token"),
            vec![
                read("balance", "/v3/finance/balance"),
                read("due", "/v3/payments?status=PENDING&dueDate[le]={until}"),
                read("domains", "/accounts/{account_id}/registrations"),
            ],
        );
        assert_eq!(good.check(), Ok(()));
        for path in [
            "",
            "v3/x",
            "//other.example/x",
            "/a//b",
            "/../x",
            "/a/..",
            "/a/./b",
            "/a@other.example",
            "/a%2e%2e/b",
            "/a\\b",
            "/a#b",
            "/a b",
            "/a\r\n",
            "/{",
            "/{A}",
            "/a}",
        ] {
            let kept = by_key(None, vec![read("x", path)]);
            assert!(kept.check().is_err(), "{path}");
        }
        let one = || vec![read("x", "/x")];
        assert!(by_key(Some("Host"), one()).check().is_err());
        assert!(by_key(Some("a b"), one()).check().is_err());
        assert!(by_key(None, Vec::new()).check().is_err());
        assert!(
            by_key(None, vec![read("x", "/x"), read("x", "/y")])
                .check()
                .is_err()
        );
        assert!(
            by_key(None, vec![read("Not a name", "/x")])
                .check()
                .is_err()
        );
    }

    #[test]
    fn a_value_never_changes_where_it_leads() {
        for value in [
            "..",
            ".",
            "",
            "a/b",
            "//other.example",
            "a@other.example",
            "%2e%2e",
            "a%2Fb",
            "a?b=c",
            "a&b",
            "a#b",
            "a b",
            "a\\b",
            "é",
        ] {
            for path in ["/a/{id}/b", "/a?q={id}"] {
                assert!(filled(path, &json!({"id": value})).is_err(), "{value}");
            }
        }
        // Two values that only together make a step up.
        assert!(filled("/a/{one}{two}", &json!({"one": ".", "two": "."})).is_err());
        assert!(filled("/a/{id}", &json!({})).is_err());
        assert!(filled("/a/{id}", &json!({"id": 4})).is_err());
        assert_eq!(
            filled(
                "/a/{id}/b?d={day}",
                &json!({"id": "x-1", "day": "2026-12-24"})
            ),
            Ok("/a/x-1/b?d=2026-12-24".to_owned())
        );
    }

    /// Every run of up to four pieces that addresses are attacked with, as a whole path and as the
    /// value of a gap: what is taken stays on the host and under the path of the address.
    #[test]
    fn whatever_is_taken_stays_under_the_address() -> Result<()> {
        const PIECES: [&str; 12] = [
            "a",
            ".",
            "/",
            "@",
            ":",
            "%2e",
            "%2f",
            "?",
            "#",
            "\\",
            "{g}",
            "h.example",
        ];
        let server = KeyedServer::new(
            Http::new()?,
            Address::parse("https://api.example/base")?,
            by_key(None, vec![read("x", "/x")]),
            Zeroizing::new("chave".to_owned()),
        );
        let stays = |path: &str| -> Result<()> {
            let uri = server.target(path).context(path.to_owned())?;
            assert_eq!(uri.host(), Some("api.example"), "{path}");
            let under = uri.path();
            assert!(under.starts_with("/base/"), "{path} -> {under}");
            assert!(under.split('/').all(|part| part != ".."), "{path}");
            Ok(())
        };
        let mut runs = vec![String::new()];
        for _ in 0..4 {
            runs = runs
                .iter()
                .flat_map(|run| PIECES.map(|piece| format!("{run}{piece}")))
                .collect();
            for run in &runs {
                let path = format!("/{run}");
                if is_path(&path)
                    && let Ok(path) = filled(&path, &json!({"g": ".."}))
                {
                    stays(&path)?;
                }
                if let Ok(path) = filled("/a/{g}/b?q={g}", &json!({"g": run})) {
                    stays(&path)?;
                }
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_name_that_points_inside_is_not_reached() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        // With the dot it is written as a name of the web, and stands for this machine.
        let address = Address::parse(&format!("https://localhost.:{port}"))?;
        let server = KeyedServer::new(
            Http::public()?,
            address,
            by_key(None, vec![read("x", "/x")]),
            Zeroizing::new("chave".to_owned()),
        );

        let (_, problem) = server.call("x", &Value::Null).await;

        assert_eq!(problem, Some(KeyedProblem::Offline));
        let reached = listener.accept().err().context("it was reached")?;
        assert_eq!(reached.kind(), ErrorKind::WouldBlock);
        Ok(())
    }
}
