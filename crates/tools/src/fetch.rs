//! Fetches from addresses a person typed: held to the wall of `wall.rs`, bounded in size and
//! time, following few redirects and never taking a password anywhere else.

use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use http_body_util::Full;
use hyper::{Method, Request, StatusCode, body::Bytes, header};
use tokio::time::timeout;

use crate::{Address, Http, http::read_body, wall::may_fetch};

/// For the whole of one exchange, redirects apart.
const PATIENCE: Duration = Duration::from_secs(20);
/// The most an answer may weigh.
const LARGEST: usize = 8 * 1024 * 1024;
const REDIRECTS: usize = 4;

/// Why nothing usable came. No part of the address is in it, which may carry a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    #[error("the address may not be reached")]
    Forbidden,
    #[error("the address did not answer")]
    Unreachable,
    #[error("the server did not accept the sign-in")]
    Refused,
    #[error("it was changed on the server meanwhile")]
    Changed,
    #[error("the server answered something that cannot be used")]
    Unreadable,
}

/// A name and a password, and the address they are of.
#[derive(Debug, Clone, Copy)]
pub struct Login<'a> {
    pub user: &'a str,
    pub password: &'a str,
    pub home: &'a Address,
    /// The password is a token of the service, sent as one, and the name is left out.
    pub bearer: bool,
}

impl Login<'_> {
    /// Whether the password may go to `to`: where it was given for, or another host of the one
    /// service known to move its accounts about.
    fn goes_to(&self, to: &Address) -> bool {
        let same = to.host().eq_ignore_ascii_case(self.home.host());
        let moved = [self.home, to]
            .iter()
            .all(|one| one.host().to_ascii_lowercase().ends_with(".icloud.com"));
        (same || moved) && to.may_carry_a_key()
    }
}

/// What came back.
#[derive(Debug)]
pub struct Fetched {
    pub status: u16,
    pub etag: Option<String>,
    pub body: String,
    /// Where it came from, after any redirect.
    pub address: Address,
}

/// Cheap to clone: the clones share the connections.
#[derive(Debug, Clone)]
pub struct Fetcher {
    http: Http,
    public_only: bool,
    redirects: usize,
    patience: Duration,
    largest: usize,
    /// What is past `largest` is left out instead of refusing the whole.
    keeps_start: bool,
}

impl Fetcher {
    /// With `public_only`, for a server reached from the web, nothing but the web is fetched.
    ///
    /// # Errors
    ///
    /// Fails when the system has no way to encrypt.
    pub fn new(public_only: bool) -> Result<Self, rustls::Error> {
        let http = if public_only {
            Http::public()?
        } else {
            Http::guarded()?
        };
        Ok(Self {
            http,
            public_only,
            redirects: REDIRECTS,
            patience: PATIENCE,
            largest: LARGEST,
            keeps_start: false,
        })
    }

    /// The same, that asks only the address given: for a request that must not be made twice.
    #[must_use]
    pub fn without_redirects(&self) -> Self {
        Self {
            redirects: 0,
            ..self.clone()
        }
    }

    /// The same, for a look at how something begins: little time, and only the start of it.
    #[must_use]
    pub fn glancing(&self, patience: Duration, largest: usize) -> Self {
        Self {
            patience,
            largest,
            keeps_start: true,
            ..self.clone()
        }
    }

    /// The same, that refuses anything past `largest`.
    #[must_use]
    pub fn at_most(&self, largest: usize) -> Self {
        Self {
            largest,
            ..self.clone()
        }
    }

    /// Whether the address may be fetched at all, as far as it can be told without asking.
    #[must_use]
    pub fn allows(&self, address: &Address) -> bool {
        !address.is_metadata() && may_fetch(address.host(), self.public_only)
    }

    /// Asks an address. Only success, "not modified" and "not found" are answers.
    ///
    /// # Errors
    ///
    /// Fails when the address may not be reached, does not answer or answers with anything else.
    pub async fn send(
        &self,
        method: &str,
        address: &Address,
        headers: &[(&str, &str)],
        body: &str,
        login: Option<Login<'_>>,
    ) -> Result<Fetched, FetchError> {
        let answered = self.exchange(method, address, headers, body, login).await?;
        Ok(Fetched {
            status: answered.status.as_u16(),
            etag: answered.etag,
            body: String::from_utf8_lossy(&answered.body).into_owned(),
            address: answered.address,
        })
    }

    /// The bytes of a file at an address, which only a plain success gives.
    ///
    /// # Errors
    ///
    /// Fails as [`Fetcher::send`] does, and for anything but the file itself.
    pub async fn bytes(&self, address: &Address) -> Result<Vec<u8>, FetchError> {
        let answered = self.exchange("GET", address, &[], "", None).await?;
        match answered.status {
            StatusCode::OK => Ok(answered.body),
            _ => Err(FetchError::Unreadable),
        }
    }

    async fn exchange(
        &self,
        method: &str,
        address: &Address,
        headers: &[(&str, &str)],
        body: &str,
        login: Option<Login<'_>>,
    ) -> Result<Answered, FetchError> {
        let method = Method::from_bytes(method.as_bytes()).map_err(|_| FetchError::Forbidden)?;
        let mut address = address.clone();
        for _ in 0..=self.redirects {
            if !self.allows(&address) {
                return Err(FetchError::Forbidden);
            }
            let mut request = Request::new(Full::new(Bytes::from(body.to_owned())));
            *request.method_mut() = method.clone();
            *request.uri_mut() = address.uri();
            let mut put = |name: header::HeaderName, value: &str| {
                let value = header::HeaderValue::from_str(value);
                value.map(|value| request.headers_mut().insert(name, value))
            };
            put(header::USER_AGENT, "anarchy").map_err(|_| FetchError::Forbidden)?;
            for (name, value) in headers {
                let name = header::HeaderName::from_bytes(name.as_bytes());
                let name = name.map_err(|_| FetchError::Forbidden)?;
                put(name, value).map_err(|_| FetchError::Forbidden)?;
            }
            if let Some(login) = login {
                if !login.goes_to(&address) {
                    return Err(FetchError::Forbidden);
                }
                let proof = match login.bearer {
                    true => format!("Bearer {}", login.password),
                    false => {
                        let pair = format!("{}:{}", login.user, login.password);
                        format!("Basic {}", STANDARD.encode(pair))
                    }
                };
                put(header::AUTHORIZATION, &proof).map_err(|_| FetchError::Forbidden)?;
            }
            let exchange = async {
                let answer = self.http.send(request).await;
                let (parts, body) = answer.map_err(|_| FetchError::Unreachable)?.into_parts();
                let read = read_body(body, self.largest).await;
                let (body, cut) = read.map_err(|_| FetchError::Unreachable)?;
                if cut && !self.keeps_start {
                    return Err(FetchError::Unreadable);
                }
                Ok((parts, body))
            };
            let (parts, body) = timeout(self.patience, exchange)
                .await
                .map_err(|_| FetchError::Unreachable)??;
            let text = |name| {
                let value = parts.headers.get(name)?.to_str().ok()?;
                Some(value.to_owned())
            };
            let status = parts.status;
            if status.is_redirection() && status != StatusCode::NOT_MODIFIED {
                let to = text(header::LOCATION).and_then(|to| address.resolve(&to));
                address = to.ok_or(FetchError::Unreadable)?;
                continue;
            }
            return match status {
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(FetchError::Refused),
                StatusCode::PRECONDITION_FAILED => Err(FetchError::Changed),
                status
                    if status.is_success()
                        || status == StatusCode::NOT_MODIFIED
                        || status == StatusCode::NOT_FOUND =>
                {
                    Ok(Answered {
                        status,
                        etag: text(header::ETAG),
                        body,
                        address,
                    })
                }
                _ => Err(FetchError::Unreachable),
            };
        }
        Err(FetchError::Unreadable)
    }
}

/// What an exchange brought, before the body is taken for words.
struct Answered {
    status: StatusCode,
    etag: Option<String>,
    body: Vec<u8>,
    address: Address,
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn what_a_person_typed_never_reaches_inside_from_the_web() -> Result<()> {
        let (web, home) = (Fetcher::new(true)?, Fetcher::new(false)?);
        for (address, from_the_web, from_home) in [
            ("https://calendar.example.com/a.ics", true, true),
            ("http://127.0.0.1:9/a.ics", false, true),
            ("http://[::1]/", false, true),
            ("http://192.168.1.5/", false, true),
            ("http://nas.local/", false, true),
            ("http://169.254.169.254/latest", false, false),
            ("http://metadata.google.internal/", false, false),
            ("http://2130706433/", false, false),
        ] {
            let parsed = Address::parse(address)?;
            assert_eq!(web.allows(&parsed), from_the_web, "{address}");
            assert_eq!(home.allows(&parsed), from_home, "{address}");
        }
        Ok(())
    }

    #[test]
    fn a_password_goes_only_where_it_was_given_for() -> Result<()> {
        for (home, to, goes) in [
            (
                "https://dav.example.com/",
                "https://dav.example.com/x",
                true,
            ),
            (
                "https://dav.example.com/",
                "http://dav.example.com/x",
                false,
            ),
            (
                "https://dav.example.com/",
                "https://evil.example.com/x",
                false,
            ),
            (
                "https://caldav.icloud.com/",
                "https://p01-caldav.icloud.com/x",
                true,
            ),
            (
                "https://caldav.icloud.com/",
                "https://icloud.com.evil.net/x",
                false,
            ),
            ("http://127.0.0.1:1/", "http://127.0.0.1:2/x", true),
        ] {
            let home = Address::parse(home)?;
            let login = Login {
                user: "ana",
                password: "x",
                home: &home,
                bearer: false,
            };
            assert_eq!(login.goes_to(&Address::parse(to)?), goes, "{to}");
        }
        Ok(())
    }
}
