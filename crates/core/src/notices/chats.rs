//! The chats of the house, by Telegram, WhatsApp, Slack and Discord: what is connected, the codes
//! each person ties their own chat with, and one face for all of them.

use std::{
    collections::BTreeMap,
    sync::{MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_store::{
    ConnectorError, Language, NoticeWay, PersonId, Registration, TelegramBot, WhatsappNumber,
};
use anarchy_tools::{
    Bot, Button, ChatError, Cloud, Discord, DiscordLine, Inbound, Messenger, OutFile, SLACK_API,
    Slack, SlackLine,
};
use serde::{Deserialize, Serialize};

use super::{BotStatus, LinkStatus, WhatsappStatus, numbered::Waits, one_touch::Linking, words};
use crate::{
    Core, CoreError, Inner,
    registrations::{Provider, Values},
    vault::{Secret, hex},
};

/// What the token of the bot and the keys of the number are sealed under. No secret nor engine
/// key can have either.
const TELEGRAM_KEY_ID: &str = "notices:telegram";
const WHATSAPP_KEY_ID: &str = "notices:whatsapp";
const CODE_LENGTH: usize = 8;
/// Thirty-two, so that each is as likely as another, without the ones that look alike.
const CODE_LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LASTS: Duration = Duration::from_secs(10 * 60);
/// Wrong tries before a code is thrown away.
const TRIES: u8 = 5;

#[derive(Debug, Default)]
pub(super) struct State {
    codes: Vec<Code>,
    /// Why nothing arrives or goes by a way.
    errors: BTreeMap<NoticeWay, ConnectorError>,
    /// The link of one touch whose bot is awaited.
    pub(super) linking: Option<Linking>,
    /// Who waits for their chat of Slack or of Discord.
    pub(super) waits: Waits,
}

#[derive(Debug)]
struct Code {
    way: NoticeWay,
    person: PersonId,
    value: String,
    until: Instant,
    wrong: u8,
}

impl State {
    /// The code to show a person, while it holds.
    fn shown(&self, way: NoticeWay, person: &PersonId) -> Option<String> {
        let now = Instant::now();
        let theirs = self
            .codes
            .iter()
            .find(|code| code.way == way && code.person == *person && code.until > now);
        theirs.map(|code| code.value.clone())
    }

    /// Makes a code for a person, in the place of the one they had.
    fn give(&mut self, way: NoticeWay, person: PersonId) -> Result<(), CoreError> {
        let mut bytes = [0; CODE_LENGTH];
        getrandom::fill(&mut bytes).map_err(|_| CoreError::Crypto)?;
        let letter = |byte: u8| char::from(CODE_LETTERS[usize::from(byte) % CODE_LETTERS.len()]);
        self.codes
            .retain(|code| code.way != way || code.person != person);
        self.codes.push(Code {
            way,
            person,
            value: bytes.into_iter().map(letter).collect(),
            until: Instant::now() + CODE_LASTS,
            wrong: 0,
        });
        Ok(())
    }

    /// Whose code `typed` is, which then stops holding. A wrong one counts against all that
    /// wait by that way.
    pub(super) fn take_code(&mut self, way: NoticeWay, typed: &str) -> Option<PersonId> {
        let typed = typed.strip_prefix("/start").unwrap_or(typed).trim();
        // The button that opens a bot says only that.
        if typed.is_empty() {
            return None;
        }
        let now = Instant::now();
        self.codes.retain(|code| code.until > now);
        let right = self
            .codes
            .iter()
            .position(|code| code.way == way && typed.eq_ignore_ascii_case(&code.value));
        if let Some(at) = right {
            return Some(self.codes.remove(at).person);
        }
        for code in self.codes.iter_mut().filter(|code| code.way == way) {
            code.wrong += 1;
        }
        self.codes.retain(|code| code.wrong < TRIES);
        None
    }

    fn forget(&mut self, way: NoticeWay) {
        self.codes.retain(|code| code.way != way);
        self.waits.forget(way);
        self.errors.remove(&way);
        if way == NoticeWay::Telegram {
            self.linking = None;
        }
    }

    pub(super) fn set_error(&mut self, way: NoticeWay, error: Option<ConnectorError>) {
        match error {
            Some(error) => self.errors.insert(way, error),
            None => self.errors.remove(&way),
        };
    }
}

/// The keys of a number: the one it is asked with, the one that signs what the service sends, and
/// the word the service gives back to prove that the address was typed there by the owner.
#[derive(Serialize, Deserialize)]
pub(super) struct Keys {
    token: String,
    pub(super) secret: String,
    pub(super) check: String,
}

/// Whichever service a chat is on.
pub(super) enum Service {
    Telegram(Bot),
    Whatsapp(Cloud),
    Slack(Slack),
    Discord(Discord),
}

macro_rules! either {
    ($service:expr, $one:ident => $call:expr) => {
        match $service {
            Service::Telegram($one) => $call.await,
            Service::Whatsapp($one) => $call.await,
            Service::Slack($one) => $call.await,
            Service::Discord($one) => $call.await,
        }
    };
}

macro_rules! each {
    ($service:expr, $one:ident => $call:expr) => {
        match $service {
            Service::Telegram($one) => $call,
            Service::Whatsapp($one) => $call,
            Service::Slack($one) => $call,
            Service::Discord($one) => $call,
        }
    };
}

/// The line a service that is written to through one keeps open.
pub(super) enum Line {
    Slack(SlackLine),
    Discord(DiscordLine),
}

impl Line {
    pub(super) async fn next(&mut self) -> Result<Inbound, ChatError> {
        match self {
            Self::Slack(line) => line.next().await,
            Self::Discord(line) => line.next().await,
        }
    }
}

impl Service {
    pub(super) const fn way(&self) -> NoticeWay {
        match self {
            Self::Telegram(_) => NoticeWay::Telegram,
            Self::Whatsapp(_) => NoticeWay::Whatsapp,
            Self::Slack(_) => NoticeWay::Slack,
            Self::Discord(_) => NoticeWay::Discord,
        }
    }

    /// Sends a message approved beforehand, where the service has such a thing.
    pub(super) async fn ready(
        &self,
        chat: &str,
        name: &str,
        language: Language,
        who: &str,
    ) -> Result<String, ChatError> {
        match self {
            Self::Telegram(_) | Self::Slack(_) | Self::Discord(_) => Err(ChatError::Closed),
            Self::Whatsapp(cloud) => {
                let language = words::of(language).template_language;
                cloud.template(chat, name, language, &[who]).await
            }
        }
    }
}

impl Messenger for Service {
    async fn send(&self, chat: &str, text: &str, buttons: &[Button]) -> Result<String, ChatError> {
        either!(self, one => one.send(chat, text, buttons))
    }

    async fn rewrite(
        &self,
        chat: &str,
        message_id: &str,
        text: &str,
        buttons: &[Button],
    ) -> Result<Option<String>, ChatError> {
        either!(self, one => one.rewrite(chat, message_id, text, buttons))
    }

    async fn retract(&self, chat: &str, message_id: &str) -> Result<(), ChatError> {
        either!(self, one => one.retract(chat, message_id))
    }

    async fn unbutton(&self, chat: &str, message_id: &str) -> Result<(), ChatError> {
        either!(self, one => one.unbutton(chat, message_id))
    }

    async fn acknowledge(
        &self,
        chat: &str,
        press_id: &str,
        said: Option<&str>,
    ) -> Result<(), ChatError> {
        either!(self, one => one.acknowledge(chat, press_id, said))
    }

    async fn typing(&self, chat: &str, message_id: Option<&str>) -> Result<(), ChatError> {
        either!(self, one => one.typing(chat, message_id))
    }

    fn typing_lasts(&self) -> Duration {
        each!(self, one => one.typing_lasts())
    }

    fn limit(&self) -> usize {
        each!(self, one => one.limit())
    }

    async fn place(
        &self,
        chat: &str,
        message_id: Option<&str>,
        title: &str,
    ) -> Result<String, ChatError> {
        either!(self, one => one.place(chat, message_id, title))
    }

    async fn send_file(&self, chat: &str, file: OutFile<'_>) -> Result<String, ChatError> {
        either!(self, one => one.send_file(chat, file))
    }

    async fn fetch(&self, id: &str, limit: usize) -> Result<Vec<u8>, ChatError> {
        either!(self, one => one.fetch(id, limit))
    }
}

impl Inner {
    pub(super) fn chats(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic.
        let state = &self.notices.chats;
        state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) async fn telegram_bot(&self) -> Result<Option<(Bot, TelegramBot)>, CoreError> {
        let Some(kept) = self.store.telegram().await? else {
            return Ok(None);
        };
        let token = self
            .accounts
            .vault()?
            .unseal(TELEGRAM_KEY_ID, &kept.token)?;
        let notices = &self.notices;
        let bot = Bot::new(notices.http.clone(), &notices.apis.telegram, token.expose())
            .map_err(|_| CoreError::Crypto)?;
        Ok(Some((bot, kept)))
    }

    fn keys(&self, number: &WhatsappNumber) -> Result<Keys, CoreError> {
        let kept = self
            .accounts
            .vault()?
            .unseal(WHATSAPP_KEY_ID, &number.keys)?;
        serde_json::from_str(kept.expose()).map_err(|_| CoreError::Crypto)
    }

    fn cloud(&self, token: &str, phone_id: &str, language: Language) -> Result<Cloud, ChatError> {
        let notices = &self.notices;
        let pick = words::of(language).pick;
        Cloud::new(
            notices.http.clone(),
            &notices.apis.whatsapp,
            token,
            phone_id,
            pick,
        )
    }

    pub(super) async fn whatsapp_number(
        &self,
    ) -> Result<Option<(Cloud, WhatsappNumber, Keys)>, CoreError> {
        let Some(number) = self.store.whatsapp().await? else {
            return Ok(None);
        };
        let keys = self.keys(&number)?;
        let cloud = self
            .cloud(&keys.token, &number.phone_id, number.language)
            .map_err(|_| CoreError::Crypto)?;
        Ok(Some((cloud, number, keys)))
    }

    /// Keeps a bot of Telegram by its token, once Telegram takes it.
    pub(super) async fn connect_bot(
        &self,
        token: Secret,
        language: Language,
    ) -> Result<(), CoreError> {
        let notices = &self.notices;
        let unusable = |error| match error {
            ChatError::Unreachable => CoreError::Offline,
            _ => CoreError::Invalid("Telegram did not take this token"),
        };
        let given = token.expose().trim();
        let bot =
            Bot::new(notices.http.clone(), &notices.apis.telegram, given).map_err(unusable)?;
        let name = bot.name().await.map_err(unusable)?;
        let sealed = self
            .accounts
            .vault()?
            .seal(TELEGRAM_KEY_ID, &Secret::new(given.to_owned()))?;
        self.store.connect_telegram(sealed, name, language).await?;
        let mut state = self.chats();
        state.forget(NoticeWay::Telegram);
        state.give(NoticeWay::Telegram, PersonId::owner())?;
        notices.rewired(NoticeWay::Telegram).notify_one();
        Ok(())
    }

    /// The service of a way, when it is connected, and what it speaks.
    pub(super) async fn service(
        &self,
        way: NoticeWay,
    ) -> Result<Option<(Service, Language)>, CoreError> {
        Ok(match way {
            NoticeWay::Telegram => self
                .telegram_bot()
                .await?
                .map(|(bot, kept)| (Service::Telegram(bot), kept.language)),
            NoticeWay::Whatsapp => self
                .whatsapp_number()
                .await?
                .map(|(cloud, number, _)| (Service::Whatsapp(cloud), number.language)),
            NoticeWay::Slack | NoticeWay::Discord => self
                .chat_bot(way)
                .await?
                .map(|(service, _, language)| (service, language)),
            NoticeWay::Push => None,
        })
    }

    /// The bot of Slack or of Discord, what was registered of it and the language it speaks.
    pub(super) async fn chat_bot(
        &self,
        way: NoticeWay,
    ) -> Result<Option<(Service, Values, Language)>, CoreError> {
        let provider = match way {
            NoticeWay::Slack => Provider::SlackChat,
            NoticeWay::Discord => Provider::Discord,
            _ => return Ok(None),
        };
        let Some(values) = self.registered(provider, None).await? else {
            return Ok(None);
        };
        let token = values.get("botToken").ok_or(CoreError::Crypto)?;
        let notices = &self.notices;
        let http = notices.http.clone();
        let service = match way {
            NoticeWay::Slack => Slack::new(http, &notices.apis.slack, token).map(Service::Slack),
            _ => Discord::new(http, &notices.apis.discord, token).map(Service::Discord),
        };
        let language = match values.get("language").map(|one| one.as_str()) {
            Some("en") => Language::En,
            Some("es") => Language::Es,
            _ => Language::Pt,
        };
        let service = service.map_err(|_| CoreError::Crypto)?;
        Ok(Some((service, values, language)))
    }

    /// Opens the line a bot is written to through.
    pub(super) async fn open_line(
        &self,
        service: &Service,
        values: &Values,
    ) -> Result<Line, ChatError> {
        let notices = &self.notices;
        let me = values.get("botUser").ok_or(ChatError::BadToken)?;
        match service {
            Service::Slack(_) => {
                let token = values.get("appToken").ok_or(ChatError::BadToken)?;
                let app = Slack::new(notices.http.clone(), &notices.apis.slack, token)?;
                // What is only pretended to be Slack runs on this machine.
                let public_only = notices.apis.slack == SLACK_API;
                Ok(Line::Slack(app.line(me, public_only).await?))
            }
            Service::Discord(bot) => {
                let public_only = notices.apis.discord == anarchy_tools::DISCORD_API;
                Ok(Line::Discord(bot.line(me, public_only).await?))
            }
            Service::Telegram(_) | Service::Whatsapp(_) => Err(ChatError::Failed),
        }
    }

    /// A bot of a chat was connected or forgotten: everything about the one before goes, and
    /// whoever had tied a chat to it ties it again.
    pub(crate) async fn chat_replaced(&self, way: NoticeWay) -> Result<(), CoreError> {
        self.store.forget_chats(way).await?;
        self.chats().forget(way);
        self.notices.rewired(way).notify_one();
        Ok(())
    }

    /// How each service stands for one person.
    pub(super) async fn chat_statuses(&self, person: &PersonId) -> Result<ChatStatuses, CoreError> {
        let chats = self.store.chats().await?;
        let tied = |way| {
            let theirs = |one: &anarchy_store::Chat| one.way == way && one.person == *person;
            chats.iter().any(theirs)
        };
        let bot = self.store.telegram().await?;
        let number = self.store.whatsapp().await?;
        let slack = Provider::SlackChat.as_str();
        let slack = self.store.registration(slack, None).await?;
        let discord = Provider::Discord.as_str();
        let discord = self.store.registration(discord, None).await?;
        let keys = number.as_ref().map(|number| self.keys(number));
        let setup = self.notices.setting().state;
        let links = [&slack, &discord].map(|kept| {
            let kept = kept.as_ref()?;
            let provider = Provider::parse(&kept.provider)?;
            chat_link(provider, &self.registration_values(provider, kept).ok()?)
        });
        let [slack_link, discord_link] = links;
        let now = Instant::now();
        let state = self.chats();
        let code = |way| state.shown(way, person).filter(|_| !tied(way));
        let error = |way| state.errors.get(&way).copied();
        let status = |way, bot| BotStatus {
            tied: tied(way),
            code: code(way),
            error: error(way),
            bot,
            open: None,
            wait: None,
        };
        let offered = self.central.as_ref().and_then(|central| central.offers());
        let offered = offered.is_some_and(|offers| offers.telegram);
        let telegram_link =
            (bot.is_none() && offered).then(|| Linking::status(state.linking.as_ref()));
        let telegram = bot.map(|bot| status(NoticeWay::Telegram, bot.bot));
        let app = |way, bot, link: Option<String>| {
            let status = status(way, bot);
            if status.tied {
                return status;
            }
            BotStatus {
                open: link,
                wait: state.waits.status(way, person, now),
                ..status
            }
        };
        let slack = slack.map(|kept| app(NoticeWay::Slack, kept.shown, slack_link));
        let discord = discord.map(|kept| app(NoticeWay::Discord, kept.shown, discord_link));
        let whatsapp = number.zip(keys).map(|(number, keys)| {
            WhatsappStatus {
                tied: tied(NoticeWay::Whatsapp),
                code: code(NoticeWay::Whatsapp),
                // Keys the vault no longer opens have to be typed again.
                error: error(NoticeWay::Whatsapp)
                    .or_else(|| keys.is_err().then_some(ConnectorError::Refused)),
                number: number.number,
                setup,
            }
        });
        Ok(ChatStatuses {
            telegram,
            telegram_link,
            whatsapp,
            slack,
            discord,
        })
    }
}

/// Where the chat with the bot of Slack or of Discord opens, when what was registered says enough.
fn chat_link(provider: Provider, values: &Values) -> Option<String> {
    let named = |id: &&str| !id.is_empty() && id.bytes().all(|one| one.is_ascii_alphanumeric());
    match provider {
        // The token of an app of Slack names the app in its third part.
        Provider::SlackChat => {
            let app = values.get("appToken")?.split('-').nth(2);
            let app = app.filter(|id| id.starts_with('A')).filter(named)?;
            Some(format!("https://slack.com/app_redirect?app={app}"))
        }
        Provider::Discord => {
            let user = values.get("botUser").map(|id| id.as_str()).filter(named)?;
            Some(format!("https://discord.com/users/{user}"))
        }
        _ => None,
    }
}

/// How each chat stands for one person.
pub(super) struct ChatStatuses {
    pub(super) telegram: Option<BotStatus>,
    pub(super) telegram_link: Option<LinkStatus>,
    pub(super) whatsapp: Option<WhatsappStatus>,
    pub(super) slack: Option<BotStatus>,
    pub(super) discord: Option<BotStatus>,
}

impl Core {
    /// Connects a bot by its token, forgetting any before, and makes the code that ties the chat
    /// of the owner.
    ///
    /// # Errors
    ///
    /// Fails when it is not the token of a bot, or Telegram does not answer.
    pub async fn connect_telegram(
        &self,
        token: Secret,
        language: Language,
    ) -> Result<(), CoreError> {
        self.inner.connect_bot(token, language).await
    }

    /// Connects a number of WhatsApp by its keys, forgetting any before, and makes the code that
    /// ties the chat of the owner.
    ///
    /// # Errors
    ///
    /// Fails when the keys are not of the number, or the service does not answer.
    pub async fn connect_whatsapp(
        &self,
        token: Secret,
        secret: Secret,
        phone_id: &str,
        language: Language,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let unusable = |error| match error {
            ChatError::Unreachable => CoreError::Offline,
            _ => CoreError::Invalid("WhatsApp did not take these keys"),
        };
        let (token, secret) = (token.expose().trim(), secret.expose().trim());
        if secret.is_empty() {
            return Err(unusable(ChatError::BadToken));
        }
        let phone_id = phone_id.trim();
        let cloud = inner.cloud(token, phone_id, language).map_err(unusable)?;
        let number = cloud.number().await.map_err(unusable)?;
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(|_| CoreError::Crypto)?;
        let keys = Keys {
            token: token.to_owned(),
            secret: secret.to_owned(),
            check: hex(&random),
        };
        let keys = serde_json::to_string(&keys).map_err(|_| CoreError::Crypto)?;
        let keys = inner
            .accounts
            .vault()?
            .seal(WHATSAPP_KEY_ID, &Secret::new(keys))?;
        let number = WhatsappNumber {
            keys,
            phone_id: phone_id.to_owned(),
            number,
            language,
        };
        inner.store.connect_whatsapp(number).await?;
        inner.set_up_number();
        let mut state = inner.chats();
        state.forget(NoticeWay::Whatsapp);
        state.give(NoticeWay::Whatsapp, PersonId::owner())
    }

    /// Makes another code for a person to tie their chat of Telegram or of WhatsApp with.
    ///
    /// # Errors
    ///
    /// Fails when the system gives no randomness.
    pub fn new_chat_code(&self, way: NoticeWay, person: PersonId) -> Result<(), CoreError> {
        self.inner.chats().give(way, person)
    }

    /// Unties the chat of one person, which from then on is not answered.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn untie_chat(&self, way: NoticeWay, person: PersonId) -> Result<(), CoreError> {
        Ok(self.inner.store.untie_chat(way, person).await?)
    }

    /// Forgets the bot, its token and every chat.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn disconnect_telegram(&self) -> Result<(), CoreError> {
        self.inner.store.disconnect_telegram().await?;
        self.inner.chats().forget(NoticeWay::Telegram);
        self.inner.notices.rewired(NoticeWay::Telegram).notify_one();
        Ok(())
    }

    /// Forgets the number, its keys and every chat.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn disconnect_whatsapp(&self) -> Result<(), CoreError> {
        self.inner.store.disconnect_whatsapp().await?;
        self.inner.chats().forget(NoticeWay::Whatsapp);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use zeroize::Zeroizing;

    use super::*;

    fn coded(person: &PersonId) -> Result<(State, String)> {
        let mut state = State::default();
        state.give(NoticeWay::Telegram, person.clone())?;
        let code = state.shown(NoticeWay::Telegram, person);
        Ok((state, code.context("no code")?))
    }

    // Catches a button that leads nowhere, or to an address made of what a service said.
    #[test]
    fn the_chat_of_a_bot_opens_where_what_was_registered_names_it() {
        let link = |provider, name: &str, value: &str| {
            let value = Zeroizing::new(value.to_owned());
            chat_link(provider, &Values::from([(name.to_owned(), value)]))
        };
        let slack = |token| link(Provider::SlackChat, "appToken", token);
        let discord = |user| link(Provider::Discord, "botUser", user);

        let app = "https://slack.com/app_redirect?app=A123";
        assert_eq!(slack("xapp-1-A123-456-abc").as_deref(), Some(app));
        assert_eq!(slack("xapp-good-token"), None);
        assert_eq!(slack("xapp-1-A1&x=y-456"), None);
        let user = "https://discord.com/users/500";
        assert_eq!(discord("500").as_deref(), Some(user));
        assert_eq!(discord("../500"), None);
        assert_eq!(link(Provider::Github, "botUser", "500"), None);
    }

    #[test]
    fn a_code_works_once_and_for_whom_it_was_made() -> Result<()> {
        let person = PersonId::random();
        let (mut state, code) = coded(&person)?;
        let way = NoticeWay::Telegram;

        assert_eq!(state.take_code(way, "/start"), None);
        assert_eq!(state.take_code(NoticeWay::Whatsapp, &code), None);
        let typed = format!("/start {}", code.to_lowercase());
        assert_eq!(state.take_code(way, &typed), Some(person.clone()));
        assert_eq!(state.take_code(way, &code), None);
        assert_eq!(state.shown(way, &person), None);
        Ok(())
    }

    #[test]
    fn a_code_ends_after_a_few_wrong_tries_and_after_its_time() -> Result<()> {
        let person = PersonId::random();
        let way = NoticeWay::Telegram;
        let (mut guessed, code) = coded(&person)?;
        for _ in 0..TRIES {
            assert_eq!(guessed.take_code(way, "NOPE"), None);
        }
        assert_eq!(guessed.take_code(way, &code), None);

        let (mut late, code) = coded(&person)?;
        late.codes.first_mut().context("no code")?.until = Instant::now();
        assert_eq!(late.shown(way, &person), None);
        assert_eq!(late.take_code(way, &code), None);
        Ok(())
    }
}
