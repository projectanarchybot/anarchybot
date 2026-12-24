//! A shop of ours that asks for a password and then, as told, for a code. It listens behind a
//! process of the project, which is how a browser of a bot may reach it.

use std::{
    path::Path,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use axum::{Router, extract::State, response::Html, routing::get};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use tokio::process::Child;

use crate::{FakeMail, Serving, forward_from};

/// The bytes [`FakeShop::KEY`] writes in base 32.
const KEY_BYTES: &[u8] = b"12345678901234567890123456789012";

const SIGN_IN: &str = r#"<title>Sign in</title><form method="post" action="/login">
<input name="user" autocomplete="username" aria-label="User">
<input type="password" name="pass" aria-label="Password">
<button>Enter</button></form>"#;
const ASKS_CODE: &str = r#"<title>Code</title><form method="post" action="/code">
<input name="code" autocomplete="one-time-code" aria-label="Verification code">
<button>Confirm</button></form>"#;
const NO_FIELD: &str = "<title>Code</title><p>Type the code we sent you.</p>";
const INSIDE: &str = "<title>Inside</title><h1>Welcome, inside</h1>";

/// What the shop asks after the password.
#[derive(Debug)]
pub enum Then {
    Nothing,
    /// The code of an authenticator app of [`FakeShop::KEY`], each for `period` seconds, by a
    /// clock that many seconds ahead.
    App {
        period: u64,
        ahead: u64,
    },
    /// The code `code`, which `messages` bring to `mail` once the password is taken.
    Mail {
        mail: Arc<FakeMail>,
        messages: Vec<String>,
        code: String,
    },
    /// It says it sent a code, and has nowhere to type it.
    NoField {
        mail: Arc<FakeMail>,
        messages: Vec<String>,
    },
}

#[derive(Debug)]
struct Kept {
    then: Then,
    passwords: AtomicUsize,
    refusing: AtomicUsize,
    codes: Mutex<Vec<String>>,
}

#[derive(Debug)]
pub struct FakeShop {
    kept: Arc<Kept>,
    address: String,
    _serving: Serving,
    _front: Child,
}

/// The value of a field of a form as it was sent; none of what is typed here is escaped.
fn field<'a>(body: &'a str, name: &str) -> &'a str {
    body.split('&')
        .filter_map(|one| one.split_once('='))
        .find(|(key, _)| *key == name)
        .map_or("", |(_, value)| value)
}

fn refused(page: &str, why: &str) -> Html<String> {
    Html(format!("{page}<p>{why}</p>"))
}

async fn sign_in(State(kept): State<Arc<Kept>>, body: String) -> Html<String> {
    kept.passwords.fetch_add(1, Ordering::Relaxed);
    if field(&body, "pass") != FakeShop::PASSWORD {
        return refused(SIGN_IN, "Senha incorreta.");
    }
    let page = match &kept.then {
        Then::Nothing => INSIDE,
        Then::App { .. } => ASKS_CODE,
        Then::Mail { mail, messages, .. } => {
            messages.iter().for_each(|one| mail.arrives(one));
            ASKS_CODE
        }
        Then::NoField { mail, messages } => {
            messages.iter().for_each(|one| mail.arrives(one));
            NO_FIELD
        }
    };
    Html(page.to_owned())
}

/// The code of an authenticator app for one step of the clock.
fn code_at(step: u64) -> Option<String> {
    let mac = Hmac::<Sha256>::new_from_slice(KEY_BYTES).ok()?;
    let signed = mac.chain_update(step.to_be_bytes()).finalize().into_bytes();
    let from = usize::from(signed.last()? & 0x0f);
    let four = signed.get(from..from + 4)?.try_into().ok()?;
    let number = u32::from_be_bytes(four) & 0x7fff_ffff;
    Some(format!("{:06}", number % 1_000_000))
}

async fn confirm(State(kept): State<Arc<Kept>>, body: String) -> Html<String> {
    let code = field(&body, "code").to_owned();
    let mut codes = kept.codes.lock().unwrap_or_else(PoisonError::into_inner);
    codes.push(code.clone());
    let refuses = kept
        .refusing
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
            left.checked_sub(1)
        });
    let right = match &kept.then {
        Then::App { period, ahead } => {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let step = (now.unwrap_or_default().as_secs() + ahead) / period;
            // As sites do, the one before is taken too.
            [step - 1, step]
                .into_iter()
                .any(|step| code_at(step).as_ref() == Some(&code))
        }
        Then::Mail { code: sent, .. } => *sent == code,
        Then::Nothing | Then::NoField { .. } => false,
    };
    if right && refuses.is_err() {
        Html(INSIDE.to_owned())
    } else {
        refused(ASKS_CODE, "That code is not right.")
    }
}

impl FakeShop {
    pub const USER: &str = "ana";
    pub const PASSWORD: &str = "senha-da-loja";
    /// As a site shows it beside the square code.
    pub const KEY: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZA";

    /// Reached through a process working in `project`.
    ///
    /// # Errors
    ///
    /// Fails when nothing can listen on this machine, or Python does not start.
    pub async fn start(project: &Path, then: Then) -> Result<Self> {
        let kept = Arc::new(Kept {
            then,
            passwords: AtomicUsize::new(0),
            refusing: AtomicUsize::new(0),
            codes: Mutex::default(),
        });
        let router = Router::new()
            .route("/login", get(|| async { Html(SIGN_IN) }).post(sign_in))
            .route("/code", get(|| async { Html(ASKS_CODE) }).post(confirm))
            .with_state(Arc::clone(&kept));
        let serving = Serving::start(router).await?;
        let port = serving.origin.rsplit_once(':').context("no port")?.1;
        let (front, url) = forward_from(project, port).await?;
        // By name, which is what the addresses of its e-mails are under.
        let address = url.trim_end_matches('/').replace("127.0.0.1", "localhost");
        Ok(Self {
            kept,
            address,
            _serving: serving,
            _front: front,
        })
    }

    /// The scheme, host and port passwords are kept for.
    #[must_use]
    pub fn site(&self) -> &str {
        &self.address
    }

    /// The page of its sign-in.
    #[must_use]
    pub fn sign_in_page(&self) -> String {
        format!("{}/login", self.address)
    }

    /// How many times a password was sent to it.
    #[must_use]
    pub fn passwords(&self) -> usize {
        self.kept.passwords.load(Ordering::Relaxed)
    }

    /// Every code sent to it.
    #[must_use]
    pub fn codes(&self) -> Vec<String> {
        let codes = self.kept.codes.lock();
        codes.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Refuses this many of the next codes, whatever they are.
    pub fn refuse_codes(&self, times: usize) {
        self.kept.refusing.store(times, Ordering::Relaxed);
    }
}
