//! What has Meta call this server and approve the ready messages, so that nobody does it in the
//! panel of Meta. Written from its public documentation of the Graph API: `debug_token`, the
//! subscriptions of an app, and the `subscribed_apps` and `message_templates` of an account.

use http_body_util::Full;
use hyper::{Request, StatusCode, body::Bytes, header};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::{ASK, Cloud, LARGEST_ANSWER, is_phone_id};
use crate::chat::{ChatError, exchange, posted, uri};

/// What the key has to allow to set the account up, and to send.
const MANAGE: &str = "whatsapp_business_management";
const SEND: &str = "whatsapp_business_messaging";
/// Whom the ready messages are tried with in the review.
const EXAMPLE: &str = "Ana";

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SetupError {
    #[error("the service did not answer")]
    Unreachable,
    /// The key, or the secret of its app, is not good.
    #[error("the service did not take the key")]
    Key,
    #[error("the key does not allow {0}")]
    Permission(&'static str),
    #[error("the account of the number cannot be told from the key")]
    Account,
    #[error("the service did not do it")]
    Failed,
}

/// The app the key is of and the account of WhatsApp the number is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberAccount {
    app_id: String,
    id: String,
}

/// How the review of the ready messages stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Review {
    Pending,
    Approved,
    Rejected,
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Deserialize)]
struct Inspected {
    app_id: String,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(default)]
    granular_scopes: Vec<Granted>,
}

#[derive(Deserialize)]
struct Granted {
    scope: String,
    #[serde(default)]
    target_ids: Vec<Value>,
}

#[derive(Deserialize)]
struct Subscribed {
    object: String,
    #[serde(default)]
    fields: Vec<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Numbered {
    id: String,
}

#[derive(Deserialize)]
struct Template {
    name: String,
    language: String,
    status: String,
}

#[derive(Deserialize)]
struct Made {
    status: String,
}

impl Cloud {
    /// Finds, by the key alone, its app and the account the number is in.
    ///
    /// # Errors
    ///
    /// Fails when the key is not good, may not do what is needed, or names no such account.
    pub async fn account(&self) -> Result<NumberAccount, SetupError> {
        // Written into an address: a key of any other shape is none of the service.
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
        if !self.token.bytes().all(plain) {
            return Err(SetupError::Key);
        }
        let path = format!("debug_token?input_token={}", *self.token);
        let inspected: Data<Inspected> = self.graph(&path, &self.token, None).await?;
        let inspected = inspected.data;
        for needed in [MANAGE, SEND] {
            if !inspected.scopes.iter().any(|scope| scope == needed) {
                return Err(SetupError::Permission(needed));
            }
        }
        let accounts = inspected
            .granular_scopes
            .iter()
            .filter(|granted| granted.scope == MANAGE)
            .flat_map(|granted| &granted.target_ids)
            .filter_map(|id| match id {
                Value::String(id) => Some(id.clone()),
                Value::Number(id) => Some(id.to_string()),
                _ => None,
            })
            .filter(|id| is_phone_id(id))
            .collect::<Vec<_>>();
        for id in accounts {
            let path = format!("{id}/phone_numbers?fields=id");
            let numbers: Data<Vec<Numbered>> = self.graph(&path, &self.token, None).await?;
            if numbers.data.iter().any(|one| one.id == self.phone_id) {
                return Ok(NumberAccount {
                    app_id: inspected.app_id,
                    id,
                });
            }
        }
        Err(SetupError::Account)
    }

    /// Has the service send to `address` what arrives at the number. `check` is what it gives back
    /// to prove it calls whoever asked. An app that is already called for messages keeps its own
    /// address, and only this account is sent here.
    ///
    /// # Errors
    ///
    /// Fails when the service does not take it.
    pub async fn call_at(
        &self,
        account: &NumberAccount,
        app_secret: &str,
        address: &str,
        check: &str,
    ) -> Result<(), SetupError> {
        let app = &account.app_id;
        if !is_phone_id(app) {
            return Err(SetupError::Failed);
        }
        let app_key = Zeroizing::new(format!("{app}|{app_secret}"));
        let path = format!("{app}/subscriptions");
        let called: Data<Vec<Subscribed>> = self.graph(&path, &app_key, None).await?;
        let hears = called.data.iter().any(|one| {
            one.object == "whatsapp_business_account"
                && one.fields.iter().any(|field| field.name == "messages")
        });
        if !hears {
            let body = json!({
                "object": "whatsapp_business_account",
                "callback_url": address,
                "verify_token": check,
                "fields": "messages",
            });
            let _: Value = self.graph(&path, &app_key, Some(body.to_string())).await?;
        }
        let path = format!("{}/subscribed_apps", account.id);
        // The app is subscribed to the account, and then told where to be called for it.
        let _: Value = self.graph(&path, &self.token, Some(String::new())).await?;
        let body = json!({"override_callback_uri": address, "verify_token": check});
        let _: Value = self
            .graph(&path, &self.token, Some(body.to_string()))
            .await?;
        Ok(())
    }

    /// Has the account keep the ready messages, each by its name and text, making only those it
    /// does not have, and says how their review stands.
    ///
    /// # Errors
    ///
    /// Fails when the service does not answer or does not take one.
    pub async fn ready_messages(
        &self,
        account: &NumberAccount,
        language: &str,
        wanted: &[(&str, &str)],
    ) -> Result<Review, SetupError> {
        let path = format!("{}/message_templates", account.id);
        let listing = format!("{path}?fields=name,language,status&limit=200");
        let kept: Data<Vec<Template>> = self.graph(&listing, &self.token, None).await?;
        let mut review = Review::Approved;
        for (name, text) in wanted {
            let found = kept
                .data
                .iter()
                .find(|one| one.name == *name && one.language == language);
            let status = match found {
                Some(one) => one.status.clone(),
                None => {
                    let body = json!({
                        "name": name,
                        "language": language,
                        "category": "UTILITY",
                        "components": [{
                            "type": "BODY",
                            "text": text,
                            "example": {"body_text": [[EXAMPLE]]},
                        }],
                    });
                    let made: Made = self
                        .graph(&path, &self.token, Some(body.to_string()))
                        .await?;
                    made.status
                }
            };
            match status.as_str() {
                "APPROVED" => {}
                "REJECTED" | "DISABLED" | "PAUSED" => return Ok(Review::Rejected),
                _ => review = Review::Pending,
            }
        }
        Ok(review)
    }

    /// Asks `path` with `key`, posting `body` when there is one, even an empty one.
    async fn graph<T: DeserializeOwned>(
        &self,
        path: &str,
        key: &str,
        body: Option<String>,
    ) -> Result<T, SetupError> {
        let address = self.address(path);
        let authorization = Zeroizing::new(format!("Bearer {key}"));
        let request = match body {
            Some(body) => posted(
                &address,
                Some(&authorization),
                "application/json",
                body.into_bytes(),
            ),
            None => uri(&address).and_then(|address| {
                Request::get(address)
                    .header(header::AUTHORIZATION, authorization.as_str())
                    .body(Full::new(Bytes::new()))
                    .map_err(|_| ChatError::Failed)
            }),
        }
        .map_err(|_| SetupError::Failed)?;
        let (status, answer) = exchange(&self.http, request, LARGEST_ANSWER, ASK)
            .await
            .map_err(|_| SetupError::Unreachable)?;
        answered(status, &answer)
    }
}

fn answered<T: DeserializeOwned>(status: StatusCode, answer: &[u8]) -> Result<T, SetupError> {
    #[derive(Deserialize)]
    struct Problem {
        code: i64,
    }
    let answer: Value = serde_json::from_slice(answer).map_err(|_| SetupError::Failed)?;
    let problem = answer
        .get("error")
        .and_then(|error| Problem::deserialize(error).ok());
    match problem.map(|problem| problem.code) {
        Some(190) => Err(SetupError::Key),
        Some(3 | 10 | 200..=299) => Err(SetupError::Permission(MANAGE)),
        Some(_) => Err(SetupError::Failed),
        None if status == StatusCode::UNAUTHORIZED => Err(SetupError::Key),
        None if status.is_success() => T::deserialize(answer).map_err(|_| SetupError::Failed),
        None => Err(SetupError::Failed),
    }
}
