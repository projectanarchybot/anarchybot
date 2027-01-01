//! What the service of the accounts signs for one home: a ticket, which brings a visitor to its
//! door and lets nobody in by itself unless it says the person is sure; and a confirmation, that
//! the password of the account was typed again. Each is good once and for a short while.

use std::ops::Not;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{Identity, Purpose, verify};

/// The longest one may still have to live when it arrives, in seconds. The service gives a minute;
/// the rest is for the clock of a home, which runs behind that of the service by what the word of
/// the bridge took to arrive.
const LONGEST: i64 = 2 * 60;
/// The longest one read, so that nothing large is decoded.
const LARGEST: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    /// The public key of the home it is for.
    pub home: String,
    /// Another for every ticket.
    pub id: String,
    /// The last second it is good, since 1970.
    pub until: i64,
    /// Where the visitor seems to be, to be shown to the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub near: Option<String>,
    /// The person said in the e-mail of the account that the visitor is them.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub sure: bool,
}

/// That the password of the account was typed again, for what a page of the home asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confirmation {
    pub home: String,
    pub id: String,
    pub until: i64,
    /// The challenge of what was asked.
    pub of: String,
}

/// As it goes in an address: the JSON, and the signature of it.
pub(crate) fn signed(value: &impl Serialize, purpose: Purpose, key: &Identity) -> String {
    let written = serde_json::to_vec(value).unwrap_or_default();
    let signature = key.sign(purpose, &written);
    format!("{}.{signature}", URL_SAFE_NO_PAD.encode(written))
}

/// What the holder of `key` signed for `purpose`, when it is not larger than `largest`.
pub(crate) fn opened<T: DeserializeOwned>(
    written: &str,
    purpose: Purpose,
    key: &str,
    largest: usize,
) -> Option<T> {
    if written.len() > largest {
        return None;
    }
    let (body, signature) = written.split_once('.')?;
    let body = URL_SAFE_NO_PAD.decode(body).ok()?;
    if !verify(key, purpose, &body, signature) {
        return None;
    }
    serde_json::from_slice(&body).ok()
}

fn in_time(until: i64, now: i64) -> bool {
    now <= until && until.saturating_sub(now) <= LONGEST
}

impl Ticket {
    #[must_use]
    pub fn sign(&self, key: &Identity) -> String {
        signed(self, Purpose::Ticket, key)
    }

    /// The ticket of `home` signed by the holder of `key`, still good at `now`.
    #[must_use]
    pub fn read(written: &str, key: &str, home: &str, now: i64) -> Option<Self> {
        let ticket: Self = opened(written, Purpose::Ticket, key, LARGEST)?;
        (in_time(ticket.until, now) && ticket.home == home).then_some(ticket)
    }
}

impl Confirmation {
    #[must_use]
    pub fn sign(&self, key: &Identity) -> String {
        signed(self, Purpose::Confirm, key)
    }

    /// The confirmation of `home` signed by the holder of `key`, still good at `now`. What it is
    /// of is for the home to compare with what it asked.
    #[must_use]
    pub fn read(written: &str, key: &str, home: &str, now: i64) -> Option<Self> {
        let confirmation: Self = opened(written, Purpose::Confirm, key, LARGEST)?;
        let good = in_time(confirmation.until, now);
        (good && confirmation.home == home).then_some(confirmation)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    fn ticket() -> Ticket {
        Ticket {
            home: "home".to_owned(),
            id: "1".to_owned(),
            until: 1000,
            near: Some("Fortaleza".to_owned()),
            sure: false,
        }
    }

    #[test]
    fn a_ticket_opens_the_door_of_its_home_only_while_it_lasts() -> Result<()> {
        let (service, _) = Identity::make()?;
        let written = ticket().sign(&service);
        let key = service.public();
        let read = |home: &str, now| Ticket::read(&written, &key, home, now);

        assert_eq!(read("home", 990), Some(ticket()));
        assert_eq!(read("home", 1000), Some(ticket()));
        assert_eq!(read("home", 1001), None, "late");
        assert_eq!(read("home", 1000 - LONGEST - 1), None, "lives too long");
        assert_eq!(read("home", i64::MIN), None);
        assert_eq!(read("another", 990), None);
        let another = Identity::make()?.0.public();
        assert_eq!(Ticket::read(&written, &another, "home", 990), None);
        let forged = written.replacen('.', "A.", 1);
        assert_eq!(Ticket::read(&forged, &key, "home", 990), None);
        for nothing in ["", ".", "a.b"] {
            assert_eq!(Ticket::read(nothing, &key, "home", 990), None);
        }
        Ok(())
    }

    #[test]
    fn a_sure_ticket_says_so_and_no_other_does() -> Result<()> {
        let (service, _) = Identity::make()?;
        let sure = Ticket {
            sure: true,
            ..ticket()
        };
        let body = |ticket: &Ticket| -> Result<String> {
            let written = ticket.sign(&service);
            let body = written.split_once('.').map_or("", |(body, _)| body);
            Ok(String::from_utf8(URL_SAFE_NO_PAD.decode(body)?)?)
        };

        assert!(body(&sure)?.ends_with(r#","sure":true}"#));
        assert!(!body(&ticket())?.contains("sure"));
        let read = Ticket::read(&sure.sign(&service), &service.public(), "home", 990);
        assert_eq!(read, Some(sure));
        Ok(())
    }

    #[test]
    fn a_confirmation_and_a_ticket_never_pass_for_one_another() -> Result<()> {
        let (service, _) = Identity::make()?;
        let key = service.public();
        let confirmation = Confirmation {
            home: "home".to_owned(),
            id: "2".to_owned(),
            until: 1000,
            of: "challenge".to_owned(),
        };
        let written = confirmation.sign(&service);
        let read = |now| Confirmation::read(&written, &key, "home", now);

        assert_eq!(read(1000), Some(confirmation.clone()));
        assert_eq!(read(1001), None, "late");
        // One of a whole minute, at a home whose clock is behind.
        assert_eq!(read(1000 - 60 - 5), Some(confirmation));
        assert_eq!(read(1000 - LONGEST - 1), None, "lives too long");
        assert_eq!(Confirmation::read(&written, &key, "another", 990), None);
        // Of the same home and signed by the same key, and still not one.
        assert_eq!(Ticket::read(&written, &key, "home", 990), None);
        let brought = ticket().sign(&service);
        assert_eq!(Confirmation::read(&brought, &key, "home", 990), None);
        Ok(())
    }
}
