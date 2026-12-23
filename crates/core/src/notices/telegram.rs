//! The Telegram bot: long polling while it is connected, tied to one private chat by a code of
//! one use, answering only to the person who typed it. Everything else is ignored in silence.

use std::{
    borrow::Cow,
    collections::HashSet,
    sync::{Arc, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_store::{
    Answer, ApprovalId, Asked, ConnectorError, ConversationId, ItemId, Language, MessageId,
    PersonId, StepKind, StoreError, TELEGRAM, TelegramLink, TelegramMessage, Way,
};
use anarchy_tools::{
    Bot, Button, Incoming, Press, TelegramError, Update, fits, text::is_hidden, within_limit,
};
use serde_json::Map;
use tokio::time::sleep;

use super::{Kind, Notice, TelegramStatus, body, open_requests, words};
use crate::{
    ActivityState, Core, CoreError, Inner, Request, accepted, event::activities, items::Pressed,
    log, now, vault::Secret,
};

/// What the token of the bot is sealed under. No secret nor engine key can have it.
const TOKEN_ID: &str = "notices:telegram";
const CODE_LENGTH: usize = 8;
/// Thirty-two, so that each is as likely as another, without the ones that look alike.
const CODE_LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LASTS: Duration = Duration::from_secs(10 * 60);
/// Wrong tries before the code is thrown away.
const TRIES: u8 = 5;
const FIRST_RETRY: Duration = Duration::from_secs(1);
const LONGEST_RETRY: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Default)]
pub(super) struct State {
    code: Option<Code>,
    /// Conversations the person wrote to from the chat, whose answers go there.
    awaiting: HashSet<ConversationId>,
    error: Option<ConnectorError>,
}

#[derive(Debug)]
struct Code {
    value: String,
    until: Instant,
    wrong: u8,
}

impl State {
    /// The code to show, while it holds.
    fn shown(&self) -> Option<String> {
        let code = self
            .code
            .as_ref()
            .filter(|code| code.until > Instant::now());
        code.map(|code| code.value.clone())
    }

    /// Whether `typed` is the code, which then stops holding.
    fn take_code(&mut self, typed: &str) -> bool {
        let Some(code) = self
            .code
            .as_mut()
            .filter(|code| code.until > Instant::now())
        else {
            return false;
        };
        let typed = typed.strip_prefix("/start").unwrap_or(typed).trim();
        // The button that opens a bot says only that.
        if typed.is_empty() {
            return false;
        }
        if typed.eq_ignore_ascii_case(&code.value) {
            self.code = None;
            return true;
        }
        code.wrong += 1;
        if code.wrong >= TRIES {
            self.code = None;
        }
        false
    }
}

fn new_code() -> Result<Code, CoreError> {
    let mut bytes = [0; CODE_LENGTH];
    getrandom::fill(&mut bytes).map_err(|_| CoreError::Crypto)?;
    let letter = |byte: u8| char::from(CODE_LETTERS[usize::from(byte) % CODE_LETTERS.len()]);
    Ok(Code {
        value: bytes.into_iter().map(letter).collect(),
        until: Instant::now() + CODE_LASTS,
        wrong: 0,
    })
}

/// What a request asks for, with whatever would hide or reorder it made visible: it is read to
/// decide.
pub(super) fn asked_for(asked: &Asked) -> String {
    let approval = &asked.approval;
    let text = match (&approval.command, approval.kind) {
        // What is paid says nothing without where.
        (Some(amount), StepKind::Pay) => Cow::Owned(format!("{} · {amount}", approval.target)),
        (command, _) => Cow::Borrowed(command.as_ref().unwrap_or(&approval.target)),
    };
    visible(&text)
}

pub(super) fn visible(text: &str) -> String {
    text.chars().fold(String::new(), |mut shown, c| {
        if is_hidden(c) {
            shown.push_str(&format!("<U+{:04X}>", u32::from(c)));
        } else {
            shown.push(c);
        }
        shown
    })
}

/// The message about a request, and whether it shows all of it: without all of it, nothing can be
/// decided from the chat.
fn request_text(who: &str, about: &str, language: Language) -> (String, bool) {
    let words = words::of(language);
    let whole = format!("{who}: {}\n\n{about}", words.request);
    if fits(&whole) {
        (whole, true)
    } else {
        let short = format!("{who}: {}\n\n{}", words.request, words.too_long);
        (short, false)
    }
}

/// The data of a button says which request and which way, and nothing more.
fn button(label: &'static str, approval_id: &ApprovalId, answer: char) -> Button {
    Button {
        label: label.into(),
        data: format!("{answer}:{approval_id}"),
    }
}

/// The buttons of a request: yes and no, or, where the person has to say which way the flow
/// goes, one for each way and no.
fn request_buttons(approval_id: &ApprovalId, ways: &[Way], words: &words::Words) -> Vec<Button> {
    let way = |way: &Way| Button {
        label: way.when.clone().unwrap_or_default().into(),
        data: format!("{}:{approval_id}", way.to),
    };
    let mut buttons = match ways {
        [] => vec![button(words.allow, approval_id, 'a')],
        ways => ways.iter().map(way).collect(),
    };
    buttons.push(button(words.refuse, approval_id, 'r'));
    buttons
}

/// The button of a way, which says where it leads.
fn pressed_way(data: &str) -> Option<(ApprovalId, u32)> {
    let (to, id) = data.split_once(':')?;
    Some((id.parse().ok()?, to.parse().ok()?))
}

/// The buttons of a reminder say which thing, of which time, and what to do with it.
fn item_buttons(item: &ItemId, stamp: &str, words: &words::Words) -> Vec<Button> {
    let button = |label: &'static str, answer| Button {
        label: label.into(),
        data: format!("{answer}:{item}:{stamp}"),
    };
    vec![
        button(words.done, 'd'),
        button(words.in_an_hour, 'h'),
        button(words.tomorrow, 't'),
    ]
}

fn pressed_item(data: &str) -> Option<(Pressed, ItemId, &str)> {
    let (answer, rest) = data.split_once(':')?;
    let answer = match answer {
        "d" => Pressed::Done,
        "h" => Pressed::InAnHour,
        "t" => Pressed::Tomorrow,
        _ => return None,
    };
    let (id, stamp) = rest.split_once(':')?;
    Some((answer, id.parse().ok()?, stamp))
}

fn pressed(data: &str) -> Option<(ApprovalId, Answer)> {
    let (answer, id) = data.split_once(':')?;
    let answer = match answer {
        "a" => Answer::Once,
        "r" => Answer::Refuse,
        _ => return None,
    };
    Some((id.parse().ok()?, answer))
}

/// Takes the updates of the bot while there is one, backing off when that fails. Never ends by
/// itself.
pub(crate) async fn listen(inner: Arc<Inner>) {
    let mut wait = FIRST_RETRY;
    let mut offset = 0;
    loop {
        let changed = inner.notices.reconnected.notified();
        let bot = match inner.bot().await {
            Ok(Some((bot, _))) => bot,
            Ok(None) => {
                changed.await;
                offset = 0;
                continue;
            }
            Err(error) => {
                log("could not use the Telegram bot", &error);
                // A token the vault no longer opens has to be typed again.
                if matches!(error, CoreError::Crypto) {
                    inner.telegram().error = Some(ConnectorError::Refused);
                }
                tokio::select! {
                    () = changed => {}
                    () = sleep(LONGEST_RETRY) => {}
                }
                continue;
            }
        };
        let updates = tokio::select! {
            () = changed => {
                offset = 0;
                continue;
            }
            updates = bot.updates(offset) => updates,
        };
        match updates {
            Ok(updates) => {
                wait = FIRST_RETRY;
                inner.telegram().error = None;
                for update in updates {
                    offset = offset.max(update.update_id.saturating_add(1));
                    if let Err(error) = inner.hear(&bot, update).await {
                        log("could not do what the Telegram chat asked", &error);
                    }
                }
            }
            Err(error) => {
                inner.telegram().error = Some(if error == TelegramError::Refused {
                    ConnectorError::Refused
                } else {
                    ConnectorError::Offline
                });
                tokio::select! {
                    () = inner.notices.reconnected.notified() => offset = 0,
                    () = sleep(wait) => {}
                }
                wait = (wait * 2).min(LONGEST_RETRY);
            }
        }
    }
}

impl Inner {
    fn telegram(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic.
        self.notices
            .telegram
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    async fn bot(&self) -> Result<Option<(Bot, TelegramLink)>, CoreError> {
        let Some(link) = self.store.telegram().await? else {
            return Ok(None);
        };
        let token = self.accounts.vault()?.unseal(TOKEN_ID, &link.token)?;
        let notices = &self.notices;
        let bot = Bot::new(notices.http.clone(), &notices.telegram_api, token.expose())
            .map_err(|_| CoreError::Crypto)?;
        Ok(Some((bot, link)))
    }

    /// The bot and the chat it is tied to, when there is one to write to.
    async fn chat(&self) -> Result<Option<(Bot, i64, Language)>, CoreError> {
        let chat = self.bot().await?.and_then(|(bot, link)| {
            let (chat, _) = link.tied?;
            Some((bot, chat, link.language))
        });
        Ok(chat)
    }

    pub(super) fn telegram_status(&self, link: TelegramLink) -> TelegramStatus {
        let state = self.telegram();
        TelegramStatus {
            tied: link.tied.is_some(),
            code: state.shown().filter(|_| link.tied.is_none()),
            error: state.error,
            bot: link.bot,
        }
    }

    async fn hear(self: &Arc<Self>, bot: &Bot, update: Update) -> Result<(), CoreError> {
        // Read for each one: disconnecting or tying takes effect at once.
        let Some(link) = self.store.telegram().await? else {
            return Ok(());
        };
        if let Some(press) = update.callback_query {
            return self.press(bot, &link, press).await;
        }
        match update.message {
            Some(message) => self.write(bot, &link, update.update_id, message).await,
            None => Ok(()),
        }
    }

    /// A button, which counts only from the person who tied the chat and while the request is
    /// open.
    async fn press(
        self: &Arc<Self>,
        bot: &Bot,
        link: &TelegramLink,
        press: Press,
    ) -> Result<(), CoreError> {
        if link.tied.is_none() || link.tied != press.by() {
            return Ok(());
        }
        if let Some((answer, id, stamp)) = press.data.as_deref().and_then(pressed_item) {
            return self
                .press_reminder(bot, link, &press, id, stamp, answer)
                .await;
        }
        let data = press.data.as_deref();
        let answered = data
            .and_then(pressed)
            .map(|(id, answer)| (id, answer, None));
        let chosen = data
            .and_then(pressed_way)
            .map(|(id, to)| (id, Answer::Once, Some(to)));
        let Some((approval_id, answer, way)) = answered.or(chosen) else {
            return Ok(());
        };
        let open = open_requests(self).await?.contains(&approval_id);
        let said = (!open).then(|| words::of(link.language).already_answered);
        if open {
            if let Some(to) = way {
                self.store.choose_way(approval_id.clone(), to).await?;
            }
            self.answer_request(approval_id, answer, None).await?;
        }
        // Failing only leaves the button turning for a while.
        let _ = bot.acknowledge(&press.id, said).await;
        if let (false, Some((chat, _)), Some(message_id)) = (open, link.tied, press.message_id()) {
            let _ = bot.remove_buttons(chat, message_id).await;
        }
        Ok(())
    }

    /// A button of a reminder, which the person who tied the chat pressed.
    async fn press_reminder(
        &self,
        bot: &Bot,
        link: &TelegramLink,
        press: &Press,
        id: ItemId,
        stamp: &str,
        answer: Pressed,
    ) -> Result<(), CoreError> {
        let words = words::of(link.language);
        let done = self.press_item(PersonId::owner(), id, stamp.to_owned(), answer);
        let said = match done.await {
            Ok(()) => words.noted,
            // Gone or moved since: the buttons no longer mean anything.
            Err(CoreError::Store(StoreError::Changed | StoreError::NotFound(_))) => {
                words.already_moved
            }
            Err(error) => return Err(error),
        };
        // Failing only leaves the button turning for a while.
        let _ = bot.acknowledge(&press.id, Some(said)).await;
        if let (Some((chat, _)), Some(message_id)) = (link.tied, press.message_id()) {
            let _ = bot.remove_buttons(chat, message_id).await;
        }
        Ok(())
    }

    /// Something typed to the bot: the code that ties it, or a message to a conversation.
    async fn write(
        self: &Arc<Self>,
        bot: &Bot,
        link: &TelegramLink,
        update_id: i64,
        message: Incoming,
    ) -> Result<(), CoreError> {
        let (Some(from), Some(text)) = (message.private(), message.text.as_deref()) else {
            return Ok(());
        };
        let words = words::of(link.language);
        let Some(tied) = link.tied else {
            let right = self.telegram().take_code(text);
            if right && self.store.tie_telegram(from.0, from.1).await? {
                let _ = bot.send(from.0, words.tied, &[]).await;
            }
            return Ok(());
        };
        if tied != from || text.starts_with('/') {
            return Ok(());
        }
        self.store.appeared(PersonId::owner(), now()).await?;
        let data = Map::from_iter([("text".to_owned(), text.into())]);
        let key = update_id.to_string();
        self.store
            .note_event(TELEGRAM, PersonId::owner(), key, data, now())
            .await?;
        self.rescheduled.notify_one();
        let replied = match message.replied() {
            Some(message_id) => self.store.telegram_conversation(Some(message_id)).await?,
            None => None,
        };
        let conversation_id = match replied {
            Some(id) => Some(id),
            None => self.store.telegram_conversation(None).await?,
        };
        let sent = match conversation_id {
            Some(conversation_id) => {
                // Before it is sent, so that no answer comes first.
                self.telegram().awaiting.insert(conversation_id.clone());
                // The same update delivered again sends nothing twice.
                let id: MessageId = format!("telegram-{update_id}")
                    .parse()
                    .map_err(|_| CoreError::Invalid("this update cannot be used"))?;
                let request = Request {
                    id,
                    text: text.to_owned(),
                    by: None,
                };
                self.devices.spoke(conversation_id.clone(), None);
                self.send(conversation_id, accepted(request)?).await.is_ok()
            }
            None => false,
        };
        if !sent {
            let _ = bot.send(tied.0, words.no_conversation, &[]).await;
        }
        Ok(())
    }

    /// Sends the notice to the chat, in the place of the one before about the same conversation.
    pub(super) async fn notify_on_telegram(
        &self,
        notice: &Notice,
        with_text: bool,
    ) -> Result<(), CoreError> {
        let Some((bot, chat, language)) = self.chat().await? else {
            return Ok(());
        };
        let reminder = notice.item.as_ref().map(|item| {
            let words = words::of(language);
            let said = body(notice, with_text, words);
            let buttons = item_buttons(&item.id, &item.stamp, words);
            (format!("{}: {said}", notice.who), buttons)
        });
        let (text, buttons) = match (&notice.approval_id, notice.kind) {
            (Some(approval_id), Kind::Request) => {
                let words = words::of(language);
                let (text, whole) = request_text(&notice.who, &notice.about_in(words), language);
                let asked = self.store.waiting_request(approval_id.clone()).await?;
                // What has to be written is only answered in the app: from here it is refused.
                let written = asked.is_some_and(|(_, asked)| {
                    matches!(asked.approval.kind, StepKind::SignIn | StepKind::Pay)
                });
                let buttons = if written {
                    vec![button(words.refuse, approval_id, 'r')]
                } else if whole {
                    let ways = self.store.ways_asked(approval_id.clone()).await?;
                    request_buttons(approval_id, &ways, words)
                } else {
                    Vec::new()
                };
                (text, buttons)
            }
            _ => reminder.unwrap_or_else(|| {
                let said = body(notice, with_text, words::of(language));
                (format!("{}: {said}", notice.who), Vec::new())
            }),
        };
        let replaceable = notice.approval_id.is_none();
        if let Some(conversation_id) = &notice.conversation_id {
            for message_id in self.store.take_replaced(conversation_id.clone()).await? {
                // One too old to be deleted stays.
                let _ = bot.delete(chat, message_id).await;
            }
        }
        match bot.send(chat, &within_limit(text), &buttons).await {
            Ok(message_id) => {
                let message = TelegramMessage {
                    message_id,
                    conversation_id: notice.conversation_id.clone(),
                    approval_id: notice.approval_id.clone().filter(|_| !buttons.is_empty()),
                    replaceable,
                };
                self.store.keep_telegram_message(message).await?;
            }
            Err(error) => log("could not send to Telegram", &error),
        }
        Ok(())
    }

    /// Sends the whole answer to a conversation written to from the chat. Says whether it did.
    pub(super) async fn answer_on_telegram(
        &self,
        conversation_id: &ConversationId,
        who: &str,
        failed: bool,
        text: &str,
    ) -> Result<bool, CoreError> {
        if !self.telegram().awaiting.contains(conversation_id) {
            return Ok(false);
        }
        let Some((bot, chat, language)) = self.chat().await? else {
            return Ok(false);
        };
        let words = words::of(language);
        let said = match (failed, text.trim()) {
            (true, _) => words.failed,
            (false, "") => words.answered,
            (false, text) => text,
        };
        let message = within_limit(format!("{who}: {said}"));
        let message_id = bot.send(chat, &message, &[]).await;
        let turns = self.store.agent_turns(conversation_id.clone(), now());
        let still_working = activities(turns.await?).iter().any(|one| {
            matches!(
                one.state,
                ActivityState::Working { .. }
                    | ActivityState::Queued { .. }
                    | ActivityState::Paused { .. }
            )
        });
        if !still_working {
            self.telegram().awaiting.remove(conversation_id);
        }
        match message_id {
            Ok(message_id) => {
                let message = TelegramMessage {
                    message_id,
                    conversation_id: Some(conversation_id.clone()),
                    approval_id: None,
                    replaceable: false,
                };
                self.store.keep_telegram_message(message).await?;
                Ok(true)
            }
            Err(error) => {
                log("could not answer on Telegram", &error);
                Ok(false)
            }
        }
    }

    /// Says in the chat what was decided of a request, and takes its buttons away.
    pub(super) async fn settle_on_telegram(&self, asked: &Asked) -> Result<(), CoreError> {
        let messages = self.store.take_buttons(asked.approval.id.clone()).await?;
        if messages.is_empty() {
            return Ok(());
        }
        let Some((bot, chat, language)) = self.chat().await? else {
            return Ok(());
        };
        let words = words::of(language);
        let verdict = match asked.approval.answer {
            Some(Answer::Once | Answer::Always) => words.allowed,
            Some(Answer::Refuse) => words.refused,
            Some(Answer::Expired) | None => words.expired,
        };
        let who = self.agent_name(&asked.agent_id).await?;
        let about = asked
            .approval
            .change
            .as_ref()
            .map_or_else(|| asked_for(asked), |change| visible(&words.change(change)));
        let (text, _) = request_text(&who, &about, language);
        let text = within_limit(format!("{verdict}\n\n{text}"));
        for message_id in messages {
            if let Err(error) = bot.edit(chat, message_id, &text).await {
                log("could not change a message on Telegram", &error);
            }
        }
        Ok(())
    }

    /// Buttons of requests answered while the server was off.
    pub(super) async fn drop_old_buttons(&self) -> Result<(), CoreError> {
        let kept = self.store.telegram_requests().await?;
        if kept.is_empty() {
            return Ok(());
        }
        let open = open_requests(self).await?;
        let Some((bot, chat, _)) = self.chat().await? else {
            return Ok(());
        };
        for approval_id in kept.into_iter().filter(|id| !open.contains(id)) {
            for message_id in self.store.take_buttons(approval_id).await? {
                let _ = bot.remove_buttons(chat, message_id).await;
            }
        }
        Ok(())
    }
}

impl Core {
    /// Connects a bot by its token, forgetting any before, and makes the code that ties it to a
    /// chat.
    ///
    /// # Errors
    ///
    /// Fails when it is not the token of a bot, or Telegram does not answer.
    pub async fn connect_telegram(
        &self,
        token: Secret,
        language: Language,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let notices = &inner.notices;
        let unusable = |error| match error {
            TelegramError::Unreachable => CoreError::Offline,
            _ => CoreError::Invalid("Telegram did not take this token"),
        };
        let given = token.expose().trim();
        let bot = Bot::new(notices.http.clone(), &notices.telegram_api, given).map_err(unusable)?;
        let name = bot.name().await.map_err(unusable)?;
        let sealed = inner
            .accounts
            .vault()?
            .seal(TOKEN_ID, &Secret::new(given.to_owned()))?;
        let code = new_code()?;
        inner.store.connect_telegram(sealed, name, language).await?;
        *inner.telegram() = State {
            code: Some(code),
            ..State::default()
        };
        notices.reconnected.notify_one();
        Ok(())
    }

    /// Makes another code to tie the chat with, when it is not tied.
    ///
    /// # Errors
    ///
    /// Fails when the system gives no randomness.
    pub fn new_telegram_code(&self) -> Result<(), CoreError> {
        self.inner.telegram().code = Some(new_code()?);
        Ok(())
    }

    /// Forgets the bot, its token and the chat.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn disconnect_telegram(&self) -> Result<(), CoreError> {
        self.inner.store.disconnect_telegram().await?;
        *self.inner.telegram() = State::default();
        self.inner.notices.reconnected.notify_one();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn state() -> Result<(State, String)> {
        let code = new_code()?;
        let value = code.value.clone();
        let state = State {
            code: Some(code),
            ..State::default()
        };
        Ok((state, value))
    }

    #[test]
    fn a_code_works_once() -> Result<()> {
        let (mut state, code) = state()?;

        assert!(!state.take_code("/start"));
        assert!(state.take_code(&format!("/start {}", code.to_lowercase())));
        assert!(!state.take_code(&code));
        assert_eq!(state.shown(), None);
        Ok(())
    }

    #[test]
    fn a_code_ends_after_a_few_wrong_tries_and_after_its_time() -> Result<()> {
        let (mut guessed, code) = state()?;
        for _ in 0..TRIES {
            assert!(!guessed.take_code("NOPE"));
        }
        assert!(!guessed.take_code(&code));

        let (mut late, code) = state()?;
        late.code.as_mut().context("no code")?.until = Instant::now();
        assert!(!late.take_code(&code));
        assert_eq!(late.shown(), None);
        Ok(())
    }

    #[test]
    fn a_button_says_only_which_request_and_which_way() -> Result<()> {
        let id = ApprovalId::random();
        let data = button("x", &id, 'a').data;

        assert!(data.len() <= 64, "{data}");
        assert_eq!(pressed(&data), Some((id.clone(), Answer::Once)));
        assert_eq!(
            pressed(&format!("r:{id}")),
            Some((id.clone(), Answer::Refuse))
        );
        let way = Way {
            to: 11,
            when: Some("Se couber".to_owned()),
        };
        let buttons = request_buttons(&id, &[way], words::of(Language::En));
        assert!(buttons[0].data.len() <= 64, "{}", buttons[0].data);
        assert_eq!(pressed_way(&buttons[0].data), Some((id, 11)));
        assert_eq!(pressed(&buttons[0].data), None);
        for wrong in ["", "a", "x:abc", "always:abc", "a:not valid"] {
            assert_eq!(pressed(wrong), None, "{wrong}");
        }
        let item = ItemId::random();
        for button in item_buttons(&item, "2027-01-01", words::of(Language::En)) {
            assert!(button.data.len() <= 64, "{}", button.data);
            assert_eq!(pressed(&button.data), None);
            let read = pressed_item(&button.data).map(|(_, id, stamp)| (id, stamp));
            assert_eq!(read, Some((item.clone(), "2027-01-01")));
        }
        Ok(())
    }

    #[test]
    fn a_request_too_long_to_show_has_no_buttons() {
        let (short, whole) = request_text("Nina", "ls", Language::En);
        assert!(whole && short.ends_with("ls"));

        let (long, whole) = request_text("Nina", &"x".repeat(5000), Language::En);
        assert!(!whole && fits(&long) && !long.contains("xxxx"));
    }
}
