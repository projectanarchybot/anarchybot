//! A notice the person asks for, to see where it arrives and, where it does not, why.

use anarchy_store::{BrowserId, Language, NoticeWay, PersonId};
use anarchy_tools::{ChatError, Delivery, Messenger, text::clean};
use serde::Serialize;

use super::{
    Happened, Kind, Notice, PROGRAM, body, chats::Service, outbound::is_closed, showing, topic,
    words,
};
use crate::{Core, CoreError, Inner, browsers::IDLE_END, now};

/// How the trial went by one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trial {
    pub way: NoticeWay,
    /// Of a browser: whether it is the one that asked.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub here: bool,
    /// Why it did not arrive. Absent when it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<TrialWhy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TrialWhy {
    /// Notices are not on in any browser or phone.
    Off,
    /// The browser stopped taking them.
    Gone,
    /// The service of the browser or of the chat did not take it.
    Refused,
    /// The service could not be reached.
    Offline,
    /// The chat is connected and the code was not sent to it yet.
    Untied,
    /// Only a ready message is taken until the person writes there.
    Closed,
    /// The person blocked the bot there.
    Blocked,
}

impl Core {
    /// Sends a notice to every place of this person, and says how each went.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be used.
    pub async fn test_notices(
        &self,
        browser: &BrowserId,
        person: &PersonId,
        language: Language,
    ) -> Result<Vec<Trial>, CoreError> {
        let inner = &self.inner;
        let mut trials = inner.try_browsers(browser, person, language).await?;
        trials.extend(inner.try_chats(person).await?);
        Ok(trials)
    }

    /// Reminds this person, where their devices are, that `name` is linked at the computer of the
    /// server.
    pub fn ask_at_the_computer(&self, name: &str, person: PersonId) {
        let name = clean(name.trim()).into_owned();
        let happened = Happened::OpenThere { name, person };
        self.inner.notices.happened(happened);
    }

    /// Reminds this person, where their devices are, to allow at the computer of the server that
    /// it stays awake.
    pub fn ask_to_allow_awake(&self, person: PersonId) {
        let happened = Happened::AllowAwake { person };
        self.inner.notices.happened(happened);
    }
}

impl Inner {
    async fn try_browsers(
        &self,
        browser: &BrowserId,
        person: &PersonId,
        language: Language,
    ) -> Result<Vec<Trial>, CoreError> {
        let of = Some(person.clone());
        let subscriptions = self.store.subscriptions(now() - IDLE_END, of).await?;
        let push = |here, why| Trial {
            way: NoticeWay::Push,
            here,
            why,
        };
        if subscriptions.is_empty() {
            return Ok(vec![push(true, Some(TrialWhy::Off))]);
        }
        let key = self.push_identity().await?;
        let notice = Notice::of(Kind::Trial, PROGRAM);
        let mut trials = Vec::with_capacity(subscriptions.len());
        for (_, subscription) in subscriptions {
            let here = subscription.browser_id == *browser;
            let language = if here {
                language
            } else {
                subscription.language
            };
            let payload = showing(&notice, false, language).to_string();
            let lasting = super::LASTING;
            let sent = self
                .push_one(&key, subscription, &payload, &topic("trial"), lasting)
                .await;
            let why = match sent {
                Some(Delivery::Delivered) => None,
                Some(Delivery::Gone) => Some(TrialWhy::Gone),
                Some(Delivery::Failed) => Some(TrialWhy::Refused),
                None => Some(TrialWhy::Offline),
            };
            trials.push(push(here, why));
        }
        Ok(trials)
    }

    async fn try_chats(&self, person: &PersonId) -> Result<Vec<Trial>, CoreError> {
        let statuses = self.chat_statuses(person).await?;
        let connected = [
            (NoticeWay::Telegram, statuses.telegram.map(|bot| bot.tied)),
            (
                NoticeWay::Whatsapp,
                statuses.whatsapp.map(|number| number.tied),
            ),
            (NoticeWay::Slack, statuses.slack.map(|bot| bot.tied)),
            (NoticeWay::Discord, statuses.discord.map(|bot| bot.tied)),
        ];
        let chats = self.store.chats().await?;
        let mut trials = Vec::new();
        for (way, tied) in connected {
            let why = match tied {
                None => continue,
                Some(false) => Some(TrialWhy::Untied),
                Some(true) => {
                    let chat = chats
                        .iter()
                        .find(|chat| chat.way == way && chat.person == *person);
                    let service = self.service(way).await?;
                    match chat.zip(service) {
                        Some((chat, _)) if is_closed(chat) => Some(TrialWhy::Closed),
                        Some((chat, (service, _))) => {
                            tried(&service, &chat.chat, chat.language).await
                        }
                        None => Some(TrialWhy::Offline),
                    }
                }
            };
            trials.push(Trial {
                way,
                here: false,
                why,
            });
        }
        Ok(trials)
    }
}

async fn tried(service: &Service, chat: &str, language: Language) -> Option<TrialWhy> {
    let notice = Notice::of(Kind::Trial, PROGRAM);
    let text = format!("{PROGRAM}: {}", body(&notice, false, words::of(language)));
    match service.send(chat, &text, &[]).await {
        Ok(_) => None,
        Err(ChatError::Closed) => Some(TrialWhy::Closed),
        Err(ChatError::Blocked) => Some(TrialWhy::Blocked),
        Err(ChatError::BadToken | ChatError::Refused) => Some(TrialWhy::Refused),
        Err(_) => Some(TrialWhy::Offline),
    }
}
