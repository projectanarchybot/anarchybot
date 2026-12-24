//! Our own tool: a web request in which the model writes placeholders where the values of the
//! person's secrets go. The values are put in here, after the person allowed it, and taken out of
//! whatever comes back before the model reads it.

use std::{fmt::Write as _, time::Duration};

use http_body_util::Full;
use hyper::{
    Method, Request,
    body::Bytes,
    header::{CONTENT_ENCODING, HeaderName, HeaderValue},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::timeout;
use zeroize::Zeroizing;

use crate::{
    Address, Http, OfferedTool, Scrubber, ToolReply,
    http::read_body,
    mcp::MODEL_READS,
    text::{clean, cut, is_hidden},
    unseen::in_page,
};

/// The name the tool is offered by.
pub const REQUEST_TOOL: &str = "web_request_with_secret";

const OPENING: &str = "{{secret:";
const CLOSING: &str = "}}";
const METHODS: [Method; 6] = [
    Method::GET,
    Method::HEAD,
    Method::POST,
    Method::PUT,
    Method::PATCH,
    Method::DELETE,
];
/// These say where the request goes and how long it is, which are not for the model to say.
pub(crate) const OWN_HEADERS: [&str; 4] =
    ["host", "content-length", "transfer-encoding", "connection"];
const MOST_HEADERS: usize = 32;
const LARGEST_BODY: usize = 64 * 1024;
const LARGEST_ANSWER: usize = 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(60);

/// The tool, for an agent that may use the secrets of these names.
#[must_use]
pub fn request_tool(names: &[&str]) -> OfferedTool {
    let names: Vec<_> = names.iter().map(|name| clean(name)).collect();
    OfferedTool {
        name: REQUEST_TOOL.to_owned(),
        description: format!(
            "Makes a web request with a secret of the person, without you seeing its value. Write \
             {OPENING}NAME{CLOSING} in a header or in the body where the value goes, never in the \
             address. The person is asked before each request. Only https, or http to this same \
             machine; redirects are not followed. Secrets you may use: {}.",
            names.join(", ")
        ),
        input_schema: json!({
            "type": "object",
            "properties": {
                "method": {"type": "string", "enum": METHODS.map(|method| method.to_string())},
                "url": {"type": "string"},
                "headers": {"type": "object", "additionalProperties": {"type": "string"}},
                "body": {"type": "string"},
            },
            "required": ["method", "url"],
        }),
        rare: false,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arguments {
    method: String,
    url: String,
    #[serde(default)]
    headers: serde_json::Map<String, Value>,
    #[serde(default)]
    body: Option<String>,
}

/// A request as the model wrote it, checked, with no value in it.
#[derive(Debug)]
pub struct SecretRequest {
    method: Method,
    url: String,
    address: Address,
    headers: Vec<(HeaderName, String)>,
    body: Option<String>,
    names: Vec<String>,
}

impl SecretRequest {
    /// # Errors
    ///
    /// Fails, saying why to the model, when it cannot be made safely.
    pub fn parse(arguments: &Value) -> Result<Self, &'static str> {
        let Arguments {
            method,
            url,
            headers,
            body,
        } = Deserialize::deserialize(arguments)
            .map_err(|_| "this takes method, url, headers (an object of texts) and body")?;
        let method = METHODS
            .into_iter()
            .find(|known| known.as_str().eq_ignore_ascii_case(&method))
            .ok_or("this method cannot be used")?;
        if url.contains(OPENING) {
            return Err("a secret cannot go in the address");
        }
        let address = Address::parse(&url).map_err(|_| "this address cannot be used")?;
        if !address.is_private() {
            return Err("a secret is only sent over https, or over http to this same machine");
        }
        if headers.len() > MOST_HEADERS {
            return Err("too many headers");
        }
        let headers = headers
            .into_iter()
            .map(|(name, value)| {
                let name = HeaderName::from_bytes(name.as_bytes()).ok()?;
                let value = value.as_str()?;
                let allowed = !OWN_HEADERS.contains(&name.as_str())
                    && !value.contains(|c| is_hidden(c) || c == '\n');
                allowed.then(|| (name, value.to_owned()))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or("one of the headers cannot be used")?;
        if let Some(body) = &body
            && (body.len() > LARGEST_BODY || body.contains(|c| is_hidden(c) && c != '\r'))
        {
            return Err("the body is too long or has characters that do not show");
        }
        let mut names = Vec::new();
        let written = headers.iter().map(|(_, value)| value).chain(&body);
        for text in written {
            for name in placeholders(text) {
                if !names.iter().any(|known| known == name) {
                    names.push(name.to_owned());
                }
            }
        }
        if names.is_empty() {
            return Err("write {{secret:NAME}} where a secret goes, in a header or in the body");
        }
        Ok(Self {
            method,
            url,
            address,
            headers,
            body,
            names,
        })
    }

    /// The secrets it asks for.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The method and the address.
    #[must_use]
    pub fn line(&self) -> String {
        format!("{} {}", self.method, self.url)
    }

    /// The whole request as written, which is what the person allows.
    #[must_use]
    pub fn written(&self) -> String {
        let mut written = self.line();
        for (name, value) in &self.headers {
            // Writing to a string does not fail.
            let _ = write!(written, "\n{name}: {value}");
        }
        if let Some(body) = &self.body {
            written.push_str("\n\n");
            written.push_str(body);
        }
        written
    }

    /// Sends it with the values put in. `secrets` are all the agent may use, by name: every one is
    /// taken out of the answer, which may echo what another request sent.
    pub async fn send(&self, http: &Http, secrets: &[(&str, &str)]) -> ToolReply {
        let missing = self
            .names
            .iter()
            .find(|name| secrets.iter().all(|(known, _)| known != name));
        if let Some(missing) = missing {
            let known: Vec<_> = secrets.iter().map(|(name, _)| *name).collect();
            return ToolReply::failed(format!(
                "There is no secret named {missing}. There are: {}.",
                known.join(", ")
            ));
        }
        let scrubber = Scrubber::new(secrets.iter().map(|(_, value)| *value));
        match timeout(PATIENCE, self.exchange(http, secrets, &scrubber)).await {
            Ok(Ok(reply)) => reply,
            // Nothing of what was sent is in these words.
            Ok(Err(why)) => ToolReply::failed(why),
            Err(_) => ToolReply::failed("The address took too long to answer."),
        }
    }

    async fn exchange(
        &self,
        http: &Http,
        secrets: &[(&str, &str)],
        scrubber: &Scrubber,
    ) -> Result<ToolReply, &'static str> {
        let mut request = Request::builder()
            .method(self.method.clone())
            .uri(self.address.uri());
        for (name, value) in &self.headers {
            let filled = fill(value, secrets);
            let mut value = HeaderValue::from_str(&filled)
                .map_err(|_| "a secret with line breaks cannot go in a header")?;
            value.set_sensitive(true);
            request = request.header(name, value);
        }
        let body = self.body.as_deref().map(|body| fill(body, secrets));
        let body = body.map_or_else(Bytes::new, |body| Bytes::copy_from_slice(body.as_bytes()));
        let request = request
            .body(Full::new(body))
            .map_err(|_| "this request cannot be made")?;
        let response = http
            .send(request)
            .await
            .map_err(|_| "The address did not answer.")?;

        let status = response.status();
        let mut answer = format!("HTTP {}", status.as_u16());
        for (name, value) in response.headers() {
            let value = String::from_utf8_lossy(value.as_bytes());
            // Writing to a string does not fail.
            let _ = write!(answer, "\n{name}: {value}");
        }
        // What is packed cannot be searched.
        let is_packed = response
            .headers()
            .get(CONTENT_ENCODING)
            .is_some_and(|encoding| encoding != "identity");
        if !is_packed {
            let (mut read, more) = read_body(response.into_body(), LARGEST_ANSWER)
                .await
                .map_err(|_| "The answer broke off.")?;
            if more {
                // So that a value cut in half at the end is not left unrecognized.
                let longest = secrets.iter().map(|(_, value)| value.len() * 6).max();
                read.truncate(read.len().saturating_sub(longest.unwrap_or_default()));
            }
            answer.push_str("\n\n");
            answer.push_str(&String::from_utf8_lossy(&read));
        }
        let mut looked = in_page(&answer);
        looked.text = cut(scrubber.scrub(&looked.text), MODEL_READS).into();
        Ok(ToolReply {
            ok: status.is_success(),
            ..ToolReply::done(looked.noted())
        })
    }
}

/// The names written between the marks.
fn placeholders(text: &str) -> impl Iterator<Item = &str> {
    text.split(OPENING)
        .skip(1)
        .filter_map(|after| after.split_once(CLOSING))
        .map(|(name, _)| name)
}

/// The text with each placeholder of a known name replaced by its value.
fn fill(text: &str, secrets: &[(&str, &str)]) -> Zeroizing<String> {
    let mut pieces = text.split(OPENING);
    let mut filled = Zeroizing::new(pieces.next().unwrap_or_default().to_owned());
    for piece in pieces {
        let known = piece.split_once(CLOSING).and_then(|(name, rest)| {
            let (_, value) = secrets.iter().find(|(known, _)| *known == name)?;
            Some((value, rest))
        });
        if let Some((value, rest)) = known {
            filled.push_str(value);
            filled.push_str(rest);
        } else {
            filled.push_str(OPENING);
            filled.push_str(piece);
        }
    }
    filled
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, anyhow};

    use super::*;

    const SECRETS: [(&str, &str); 1] = [("Meu token", "v4lue")];

    fn parse(arguments: Value) -> Result<SecretRequest> {
        SecretRequest::parse(&arguments).map_err(|why| anyhow!(why))
    }

    #[test]
    fn puts_values_only_where_the_marks_are() {
        for (written, filled) in [
            ("Bearer {{secret:Meu token}}", "Bearer v4lue"),
            ("{{secret:Meu token}}{{secret:Meu token}}.", "v4luev4lue."),
            (
                "{{secret:Outro}} {{secret:Meu token",
                "{{secret:Outro}} {{secret:Meu token",
            ),
            ("}} {{ nada }}", "}} {{ nada }}"),
        ] {
            assert_eq!(fill(written, &SECRETS).as_str(), filled, "{written}");
        }
    }

    #[test]
    fn the_person_sees_the_request_and_never_a_value() -> Result<()> {
        let request = parse(json!({
            "method": "post",
            "url": "https://api.example.com/v1",
            "headers": {"authorization": "Bearer {{secret:Meu token}}"},
            "body": "{\"a\":1}",
        }))?;

        assert_eq!(request.names(), ["Meu token"]);
        assert_eq!(
            request.written(),
            "POST https://api.example.com/v1\n\
             authorization: Bearer {{secret:Meu token}}\n\n{\"a\":1}"
        );
        Ok(())
    }

    #[test]
    fn refuses_what_could_send_a_value_somewhere_else_or_in_the_open() {
        let with =
            |url: &str, headers: Value| json!({"method": "GET", "url": url, "headers": headers});
        let mark = "{{secret:Meu token}}";
        for arguments in [
            with("http://example.com", json!({"a": mark})),
            with("https://x.com/{{secret:Meu token}}", json!({"a": mark})),
            with("https://u:p@x.com", json!({"a": mark})),
            with("https://x.com", json!({"host": "y.com", "a": mark})),
            with("https://x.com", json!({"a": format!("{mark}\r\nb: c")})),
            with("https://x.com", json!({"a": 1})),
            with("https://x.com", json!({})),
            json!({"method": "CONNECT", "url": "https://x.com", "body": mark}),
            json!({"method": "GET", "url": "https://x.com", "body": mark, "follow": true}),
        ] {
            assert!(SecretRequest::parse(&arguments).is_err(), "{arguments}");
        }
    }

    #[test]
    fn the_tool_names_the_secrets_and_nothing_else_of_them() {
        let tool = request_tool(&["Meu token", "B\u{202E}"]);

        assert!(tool.description.ends_with("may use: Meu token, B."));
    }
}
