//! The servers of e-mail: IMAP to read and file, SMTP to send. Only over TLS, or STARTTLS that
//! is never given up, except to this machine; and to addresses the wall of `wall.rs` allows.
//!
//! The clients are our own: they use a handful of commands, and every line and piece of what a
//! server says is bounded, which keeps a hostile one from filling the memory.

mod discover;
mod imap;
mod line;
mod providers;
mod smtp;
mod structure;

pub use discover::{calendar_addresses, found_servers};
pub use imap::{Counted, Criterion, Folder, Imap, Message, Selected};
pub use providers::{keeps_sent, known_servers};
pub use smtp::{Envelope, submit};
pub use structure::Part;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use zeroize::Zeroizing;

/// Where a server is, and how it is encrypted: from the first byte on these ports, and by
/// STARTTLS on any other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
}

impl Endpoint {
    fn is_encrypted_from_the_start(&self) -> bool {
        matches!(self.port, 465 | 993)
    }
}

/// Why nothing usable came. Nothing of what was sent or of the address is in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MailError {
    #[error("the address may not be reached")]
    Forbidden,
    #[error("the server did not answer")]
    Unreachable,
    #[error("the server did not accept it")]
    Refused,
    #[error("the server offers no encryption")]
    Insecure,
    #[error("the server answered something that cannot be used")]
    Unreadable,
    #[error("the server cannot do that")]
    Unsupported,
    #[error("the server had the message and did not say whether it took it")]
    Unsure,
}

/// How an account proves who it is: a password of an app, or a token of OAuth.
pub trait SignIn: Send + Sync {
    /// The mechanism to use among those the server `offers`, in upper case, and what is answered
    /// to each thing it asks, encoded.
    fn answers(&self, offers: &str) -> (&'static str, Vec<Zeroizing<String>>);
}

/// A name and the password of an app.
#[derive(Debug, Clone, Copy)]
pub struct Password<'a> {
    pub user: &'a str,
    pub password: &'a str,
}

impl SignIn for Password<'_> {
    fn answers(&self, offers: &str) -> (&'static str, Vec<Zeroizing<String>>) {
        let encoded = |text: &str| Zeroizing::new(STANDARD.encode(text));
        // Some only offer the older one.
        if offers.contains("LOGIN") && !offers.contains("PLAIN") {
            return ("LOGIN", vec![encoded(self.user), encoded(self.password)]);
        }
        let both = Zeroizing::new(format!("\0{}\0{}", self.user, self.password));
        ("PLAIN", vec![encoded(&both)])
    }
}

/// A name and a token of OAuth its service gave for it.
#[derive(Debug, Clone, Copy)]
pub struct Token<'a> {
    pub user: &'a str,
    pub token: &'a str,
}

impl SignIn for Token<'_> {
    fn answers(&self, _offers: &str) -> (&'static str, Vec<Zeroizing<String>>) {
        let both = Zeroizing::new(format!(
            "user={}\x01auth=Bearer {}\x01\x01",
            self.user, self.token
        ));
        let encoded = Zeroizing::new(STANDARD.encode(both.as_bytes()));
        ("XOAUTH2", vec![encoded])
    }
}
