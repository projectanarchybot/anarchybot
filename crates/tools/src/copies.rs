//! A place where copies of the backup are kept: another server of the person, or a bucket of a
//! service that speaks S3. Both keep objects under names of ours, and nothing else is asked of
//! either: put, get, list and delete.

use std::{future::Future, pin::Pin, time::Duration};

use http_body_util::Full;
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{self, HeaderValue},
};
use jiff::Timestamp;
use ring::hmac;
use sha2::{Digest, Sha256};
use tokio::time::timeout;
use zeroize::Zeroizing;

use crate::{Address, Http, caldav, http::read_body, oauth::encode};

mod storage;

pub use storage::{StorageService, find_bucket};

/// Under this, in a bucket, everything of ours is.
const FOLDER: &str = "anarchy-bot/";
/// Where another server takes copies.
const COPIES_PATH: &str = "copies";
/// How long one object may take, at the speed copies are sent.
const PATIENCE: Duration = Duration::from_secs(120);
/// How much of a refusal or of a list is read.
const LONGEST_ANSWER: usize = 4 * 1024 * 1024;

/// Why a place did not do what was asked. No part of a key is in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlaceError {
    #[error("the place did not answer")]
    Unreachable,
    #[error("the place refused the key")]
    Refused,
    #[error("the place has no such thing")]
    Missing,
    #[error("the place has no room left")]
    Full,
    #[error("the place answered something else")]
    Unreadable,
}

/// One object kept there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    pub bytes: u64,
}

/// What takes a request to a place: the web, or a connection already open to it.
pub trait Carrier: Send + Sync {
    /// `None` when nothing came back.
    fn carry(&self, request: Request<Full<Bytes>>) -> Carried<'_>;
}

/// What a [`Carrier`] is on its way to give back.
pub type Carried<'a> = Pin<Box<dyn Future<Output = Option<Response<Incoming>>> + Send + 'a>>;

impl Carrier for Http {
    fn carry(&self, request: Request<Full<Bytes>>) -> Carried<'_> {
        Box::pin(async move { self.send(request).await.ok() })
    }
}

pub struct Place {
    way: Box<dyn Carrier>,
    address: Address,
    who: Who,
}

enum Who {
    Server {
        key: Zeroizing<String>,
    },
    Bucket {
        region: String,
        access_key: String,
        secret: Zeroizing<String>,
    },
}

impl std::fmt::Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Place(..)")
    }
}

impl Place {
    /// Another server of the person, which takes copies with a key of its own.
    #[must_use]
    pub fn server(way: impl Carrier + 'static, address: Address, key: Zeroizing<String>) -> Self {
        Self {
            way: Box::new(way),
            address,
            who: Who::Server { key },
        }
    }

    /// A bucket: `address` is the endpoint with the bucket after it.
    #[must_use]
    pub fn bucket(
        http: Http,
        address: Address,
        region: String,
        access_key: String,
        secret: Zeroizing<String>,
    ) -> Self {
        Self {
            way: Box::new(http),
            address,
            who: Who::Bucket {
                region,
                access_key,
                secret,
            },
        }
    }

    /// # Errors
    ///
    /// Fails when the place does not take it.
    pub async fn put(&self, name: &str, bytes: Bytes) -> Result<(), PlaceError> {
        self.ask(Method::PUT, &self.object(name), "", bytes, 0)
            .await
            .map(drop)
    }

    /// At most `limit` bytes of an object.
    ///
    /// # Errors
    ///
    /// Fails when the place does not give it, or it is longer.
    pub async fn get(&self, name: &str, limit: usize) -> Result<Vec<u8>, PlaceError> {
        self.ask(Method::GET, &self.object(name), "", Bytes::new(), limit)
            .await
    }

    /// # Errors
    ///
    /// Fails when the place does not take it away.
    pub async fn delete(&self, name: &str) -> Result<(), PlaceError> {
        let object = self.object(name);
        let done = self.ask(Method::DELETE, &object, "", Bytes::new(), 0);
        match done.await {
            Err(PlaceError::Missing) | Ok(_) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Everything of ours kept there.
    ///
    /// # Errors
    ///
    /// Fails when the place does not tell.
    pub async fn list(&self) -> Result<Vec<Kept>, PlaceError> {
        let mut kept = Vec::new();
        let mut after = None;
        loop {
            let (path, query) = match &self.who {
                Who::Server { .. } => (self.path(COPIES_PATH), String::new()),
                Who::Bucket { .. } => {
                    let token = after.take().map_or_else(String::new, |token: String| {
                        format!("continuation-token={}&", encode(&token))
                    });
                    let query = format!("{token}list-type=2&prefix={}", encode(FOLDER));
                    (self.path(""), query)
                }
            };
            let answer = self.ask(Method::GET, &path, &query, Bytes::new(), LONGEST_ANSWER);
            let text = String::from_utf8(answer.await?).map_err(|_| PlaceError::Unreadable)?;
            if matches!(self.who, Who::Server { .. }) {
                // One a line: the bytes and the name.
                for line in text.lines() {
                    let (bytes, name) = line.split_once(' ').ok_or(PlaceError::Unreadable)?;
                    kept.push(Kept {
                        name: name.to_owned(),
                        bytes: bytes.parse().map_err(|_| PlaceError::Unreadable)?,
                    });
                }
                return Ok(kept);
            }
            let root = caldav::parse(&text).ok_or(PlaceError::Unreadable)?;
            let listed = root
                .find("ListBucketResult")
                .ok_or(PlaceError::Unreadable)?;
            for one in listed.all("Contents") {
                let name = one.text_of("Key").and_then(|key| key.strip_prefix(FOLDER));
                if let Some(name) = name {
                    let bytes = one.text_of("Size").and_then(|size| size.parse().ok());
                    kept.push(Kept {
                        name: name.to_owned(),
                        bytes: bytes.unwrap_or_default(),
                    });
                }
            }
            if listed.text_of("IsTruncated") != Some("true") {
                return Ok(kept);
            }
            let next = listed.text_of("NextContinuationToken");
            after = Some(next.ok_or(PlaceError::Unreadable)?.to_owned());
        }
    }

    /// The path of something under the address.
    fn path(&self, below: &str) -> String {
        let base = self.address.path().split('?').next().unwrap_or_default();
        let base = base.trim_end_matches('/');
        if below.is_empty() {
            base.to_owned()
        } else {
            format!("{base}/{below}")
        }
    }

    fn object(&self, name: &str) -> String {
        match self.who {
            Who::Server { .. } => self.path(&format!("{COPIES_PATH}/{name}")),
            Who::Bucket { .. } => self.path(&format!("{FOLDER}{name}")),
        }
    }

    async fn ask(
        &self,
        method: Method,
        path: &str,
        query: &str,
        body: Bytes,
        limit: usize,
    ) -> Result<Vec<u8>, PlaceError> {
        let scheme = if self.address.is_encrypted() {
            "https"
        } else {
            "http"
        };
        let uri = self.address.uri();
        let authority = uri.authority().ok_or(PlaceError::Unreadable)?.as_str();
        let mut url = format!("{scheme}://{authority}{path}");
        if !query.is_empty() {
            url = format!("{url}?{query}");
        }
        let mut request = Request::builder().method(method.clone()).uri(url);
        for (name, value) in self.proof(&method, authority, path, query, &body)? {
            let mut value = HeaderValue::from_str(&value).map_err(|_| PlaceError::Refused)?;
            value.set_sensitive(name == header::AUTHORIZATION);
            request = request.header(name, value);
        }
        let request = request
            .body(Full::new(body))
            .map_err(|_| PlaceError::Unreadable)?;
        let asked = async {
            let response = self.way.carry(request).await;
            let response = response.ok_or(PlaceError::Unreachable)?;
            let status = response.status();
            match status {
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(PlaceError::Refused),
                StatusCode::NOT_FOUND => Err(PlaceError::Missing),
                StatusCode::INSUFFICIENT_STORAGE => Err(PlaceError::Full),
                _ if !status.is_success() => Err(PlaceError::Unreadable),
                _ => {
                    let read = read_body(response.into_body(), limit.max(LONGEST_ANSWER)).await;
                    let (read, more) = read.map_err(|_| PlaceError::Unreachable)?;
                    if more {
                        return Err(PlaceError::Unreadable);
                    }
                    Ok(read)
                }
            }
        };
        timeout(PATIENCE, asked)
            .await
            .unwrap_or(Err(PlaceError::Unreachable))
    }

    /// The headers that say who asks: a key as it is to our own server, a signature to a bucket.
    fn proof(
        &self,
        method: &Method,
        authority: &str,
        path: &str,
        query: &str,
        body: &[u8],
    ) -> Result<Vec<(header::HeaderName, String)>, PlaceError> {
        match &self.who {
            Who::Server { key } => Ok(vec![(
                header::AUTHORIZATION,
                format!("Bearer {}", key.as_str()),
            )]),
            Who::Bucket {
                region,
                access_key,
                secret,
            } => {
                let now = Timestamp::now();
                let signed = Signed {
                    method: method.as_str(),
                    authority,
                    path,
                    query,
                    body_hash: hex(&Sha256::digest(body)),
                    date: now.strftime("%Y%m%dT%H%M%SZ").to_string(),
                    region,
                };
                Ok(vec![
                    (header::HOST, authority.to_owned()),
                    (
                        header::HeaderName::from_static("x-amz-content-sha256"),
                        signed.body_hash.clone(),
                    ),
                    (
                        header::HeaderName::from_static("x-amz-date"),
                        signed.date.clone(),
                    ),
                    (
                        header::AUTHORIZATION,
                        signed.authorization(access_key, secret),
                    ),
                ])
            }
        }
    }
}

/// What a signature of version 4 is made of.
struct Signed<'a> {
    method: &'a str,
    authority: &'a str,
    path: &'a str,
    /// Encoded, with its pairs in order.
    query: &'a str,
    body_hash: String,
    date: String,
    region: &'a str,
}

impl Signed<'_> {
    fn authorization(&self, access_key: &str, secret: &str) -> String {
        const SIGNED: &str = "host;x-amz-content-sha256;x-amz-date";
        let day = &self.date[..8.min(self.date.len())];
        let scope = format!("{day}/{}/s3/aws4_request", self.region);
        let canonical = format!(
            "{}\n{}\n{}\nhost:{}\nx-amz-content-sha256:{}\nx-amz-date:{}\n\n{SIGNED}\n{}",
            self.method,
            self.path,
            self.query,
            self.authority,
            self.body_hash,
            self.date,
            self.body_hash,
        );
        let to_sign = format!(
            "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
            self.date,
            hex(&Sha256::digest(canonical.as_bytes()))
        );
        let start = Zeroizing::new(format!("AWS4{secret}"));
        let mut key = mac(start.as_bytes(), day);
        for part in [self.region, "s3", "aws4_request"] {
            key = mac(&key, part);
        }
        format!(
            "AWS4-HMAC-SHA256 Credential={access_key}/{scope}, SignedHeaders={SIGNED}, \
             Signature={}",
            hex(&mac(&key, &to_sign))
        )
    }
}

fn mac(key: &[u8], text: &str) -> Vec<u8> {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    hmac::sign(&key, text.as_bytes()).as_ref().to_vec()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example of the published description of the signature.
    #[test]
    fn signs_as_the_description_of_the_signature_does() {
        let signed = Signed {
            method: "GET",
            authority: "examplebucket.s3.amazonaws.com",
            path: "/",
            query: "max-keys=2&prefix=J",
            body_hash: hex(&Sha256::digest(b"")),
            date: "20130524T000000Z".to_owned(),
            region: "us-east-1",
        };

        let authorization = signed.authorization(
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        );

        assert!(authorization.ends_with(
            "Signature=34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"
        ));
    }
}
