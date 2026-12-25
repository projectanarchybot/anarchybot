//! What brings a visitor to the door of one home: signed by the service of the accounts, good once
//! and for a short while. It lets nobody in by itself.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};

use crate::{Identity, Purpose, verify};

/// The longest a ticket may still have to live when it arrives, in seconds.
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
}

impl Ticket {
    /// As it goes in an address.
    #[must_use]
    pub fn sign(&self, key: &Identity) -> String {
        let written = serde_json::to_vec(self).unwrap_or_default();
        let signature = key.sign(Purpose::Ticket, &written);
        format!("{}.{signature}", URL_SAFE_NO_PAD.encode(written))
    }

    /// The ticket of `home` signed by the holder of `key`, still good at `now`.
    #[must_use]
    pub fn read(written: &str, key: &str, home: &str, now: i64) -> Option<Self> {
        if written.len() > LARGEST {
            return None;
        }
        let (body, signature) = written.split_once('.')?;
        let body = URL_SAFE_NO_PAD.decode(body).ok()?;
        if !verify(key, Purpose::Ticket, &body, signature) {
            return None;
        }
        let ticket: Self = serde_json::from_slice(&body).ok()?;
        let in_time = now <= ticket.until && ticket.until - now <= LONGEST;
        (in_time && ticket.home == home).then_some(ticket)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn a_ticket_opens_the_door_of_its_home_only_while_it_lasts() -> Result<()> {
        let (service, _) = Identity::make()?;
        let ticket = Ticket {
            home: "home".to_owned(),
            id: "1".to_owned(),
            until: 1000,
            near: Some("Fortaleza".to_owned()),
        };
        let written = ticket.sign(&service);
        let key = service.public();
        let read = |home: &str, now| Ticket::read(&written, &key, home, now);

        assert_eq!(read("home", 990), Some(ticket.clone()));
        assert_eq!(read("home", 1000), Some(ticket.clone()));
        assert_eq!(read("home", 1001), None, "late");
        assert_eq!(read("home", 1000 - LONGEST - 1), None, "lives too long");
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
}
