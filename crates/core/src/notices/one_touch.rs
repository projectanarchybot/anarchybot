//! The bot of Telegram by one touch: the service of accounts gives a link, the person makes their
//! bot in Telegram, and this server fetches its key and ties the chat of the owner to who made it.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_line::telegram::{LINK_SECONDS, Made};
use anarchy_store::{Chat, Language, NoticeWay, PersonId};
use anarchy_tools::OauthError;
use serde::Serialize;
use tokio::time::sleep;

use crate::{Core, CoreError, Inner, log, now, vault::Secret};

/// Between two looks for the bot, while a link holds.
const LOOK: Duration = Duration::from_secs(3);
/// What the bot is called when the server has no name of its own.
const UNNAMED: &str = "anarchy-bot";

/// The link a person was given, while its bot is awaited.
#[derive(Debug)]
pub(super) struct Linking {
    code: String,
    open: String,
    until: Instant,
    /// The service did not answer the last time it was asked.
    away: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkFailure {
    /// The link ended with no bot made.
    Expired,
    /// The service of accounts does not answer. The link goes on being looked at.
    Away,
}

/// How linking by one touch stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkStatus {
    /// The link to open, while it holds.
    pub open: Option<String>,
    pub failed: Option<LinkFailure>,
}

impl Linking {
    fn holds(&self) -> bool {
        self.until > Instant::now()
    }

    pub(super) fn status(linking: Option<&Self>) -> LinkStatus {
        match linking {
            None => LinkStatus::default(),
            Some(linking) if !linking.holds() => LinkStatus {
                open: None,
                failed: Some(LinkFailure::Expired),
            },
            Some(linking) => LinkStatus {
                open: Some(linking.open.clone()),
                failed: linking.away.then_some(LinkFailure::Away),
            },
        }
    }
}

impl Inner {
    /// Whether the bot of `code` is still awaited.
    fn awaits(&self, code: &str) -> bool {
        let state = self.chats();
        let linking = state.linking.as_ref();
        linking.is_some_and(|one| one.code == code && one.holds())
    }

    /// Notes something of the link of `code`, if it is still the one awaited.
    fn note_link(&self, code: &str, change: impl FnOnce(&mut Linking)) {
        let mut state = self.chats();
        if let Some(linking) = state.linking.as_mut().filter(|one| one.code == code) {
            change(linking);
        }
    }

    /// Keeps the bot that was made, and ties the chat of the owner to who made it: nobody else is
    /// answered, and their first "start" there finds the server ready.
    async fn adopt(&self, made: Made, language: Language) -> Result<(), CoreError> {
        self.connect_bot(Secret::new(made.token), language).await?;
        let user = made.user.to_string();
        let chat = Chat {
            way: NoticeWay::Telegram,
            person: PersonId::owner(),
            // In Telegram the chat of one person has the number of that person.
            chat: user.clone(),
            user,
            language,
            fresh: false,
            heard_at: now(),
        };
        self.store.tie_chat(chat).await?;
        Ok(())
    }
}

/// Looks for the bot until it is made, the link ends or another takes its place.
async fn watch(inner: Arc<Inner>, code: String, language: Language) {
    let Some(central) = inner.central.clone() else {
        return;
    };
    loop {
        sleep(LOOK).await;
        if !inner.awaits(&code) {
            return;
        }
        let away = match central.bot_collect(code.clone()).await {
            Ok(None) => false,
            Ok(Some(made)) => {
                if !inner.awaits(&code) {
                    return;
                }
                match inner.adopt(made, language).await {
                    Ok(()) => return,
                    Err(error) => {
                        log("could not use the bot that was made", &error);
                        true
                    }
                }
            }
            Err(OauthError::Refused) => {
                inner.note_link(&code, |linking| linking.until = Instant::now());
                return;
            }
            Err(_) => true,
        };
        inner.note_link(&code, |linking| linking.away = away);
    }
}

impl Core {
    /// Gets a link that takes the owner to make their bot of Telegram. While one holds, it stays.
    ///
    /// # Errors
    ///
    /// Fails when our bot is not offered or the service of accounts does not answer.
    pub async fn link_telegram(&self, language: Language) -> Result<(), CoreError> {
        let inner = &self.inner;
        let linked = inner.store.telegram().await?.is_some();
        let waiting = inner.chats().linking.as_ref().is_some_and(Linking::holds);
        if linked || waiting {
            return Ok(());
        }
        let central = inner.central.clone().ok_or(CoreError::Offline)?;
        if !central.offers().is_some_and(|offers| offers.telegram) {
            return Err(CoreError::Invalid(
                "Telegram cannot be connected this way yet",
            ));
        }
        let name = inner.store.server_name().await?;
        let name = name.unwrap_or_else(|| UNNAMED.to_owned());
        let begun = central
            .bot_begin(name, language.as_str().to_owned())
            .await
            .map_err(|_| CoreError::Offline)?;
        inner.chats().linking = Some(Linking {
            code: begun.code.clone(),
            open: begun.open,
            until: Instant::now() + Duration::from_secs(LINK_SECONDS.unsigned_abs()),
            away: false,
        });
        inner.spawn(watch(Arc::clone(inner), begun.code, language));
        Ok(())
    }
}
