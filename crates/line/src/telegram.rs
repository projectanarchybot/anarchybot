//! Making a bot of Telegram by one touch. The service of accounts holds a bot that may make bots
//! for people; a home asks it for a link of one use, and later for the key of the bot the person
//! made, which comes back sealed to a key the home made for that one answer.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    Identity, Purpose,
    entry::{ASK_SECONDS, claimed_key},
    ticket::{opened, signed},
};

/// Where a home asks about its bot.
pub const ASK: &str = "/api/telegram/ask";
/// How long a person has from the button to the bot, in seconds.
pub const LINK_SECONDS: i64 = 10 * 60;
/// A name, a code or a key: nothing in what is asked is long.
const LARGEST_ASK: usize = 4 * 1024;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Want {
    /// A link that takes a person to make their bot.
    Begin { name: String, language: String },
    /// The bot made by the link of `code`, its key sealed to `seal`.
    Collect { code: String, seal: String },
}

/// A code is never written to a log.
impl fmt::Debug for Want {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Begin { .. } => "Begin",
            Self::Collect { .. } => "Collect",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub key: String,
    pub want: Want,
    pub until: i64,
}

impl Ask {
    #[must_use]
    pub fn sign(&self, identity: &Identity) -> String {
        signed(self, Purpose::Bot, identity)
    }

    /// What was asked, signed by the key it names and still good at `now`.
    #[must_use]
    pub fn read(written: &str, now: i64) -> Option<Self> {
        let key = claimed_key(written, LARGEST_ASK)?;
        let ask: Self = opened(written, Purpose::Bot, &key, LARGEST_ASK)?;
        let lasts = ask.until.saturating_sub(now);
        (ask.key == key && (0..=ASK_SECONDS * 2).contains(&lasts)).then_some(ask)
    }
}

/// The answer to [`Want::Begin`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Begun {
    pub code: String,
    /// The link that opens the bot of the service with the code in it.
    pub open: String,
}

impl fmt::Debug for Begun {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Begun(..)")
    }
}

/// The bot a person made, as it is sealed to the home.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    pub token: String,
    /// Who made it, as Telegram names them: the only one it is tied to.
    pub user: i64,
}

impl fmt::Debug for Made {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Made(..)")
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    const NOW: i64 = 1_800_000_000;

    /// Catches an ask that another key or a late arrival gets through, and one that passes for
    /// what is asked of a provider, or shows its code or a key in a log.
    #[test]
    fn what_is_asked_holds_only_as_its_home_signed_it() -> Result<()> {
        let (home, _) = Identity::make()?;
        let ask = Ask {
            key: home.public(),
            want: Want::Collect {
                code: "very-secret".to_owned(),
                seal: "k".to_owned(),
            },
            until: NOW + ASK_SECONDS,
        };
        let written = ask.sign(&home);

        assert_eq!(Ask::read(&written, NOW), Some(ask.clone()));
        assert_eq!(Ask::read(&written, NOW + ASK_SECONDS + 1), None);
        let (another, _) = Identity::make()?;
        assert_eq!(Ask::read(&ask.sign(&another), NOW), None);
        assert_eq!(crate::entry::Ask::read(&written, NOW), None);
        let made = Made {
            token: "very-secret".to_owned(),
            user: 1,
        };
        let shown = format!("{ask:?} {made:?}");
        assert!(!shown.contains("very-secret"), "{shown}");
        Ok(())
    }
}
