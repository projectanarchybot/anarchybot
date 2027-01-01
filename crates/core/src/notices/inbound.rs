//! What arrives from the chats. A chat nobody tied takes only what ties it; a tied one
//! is its person, who may do there what they may at the screen, and nothing more. Everything
//! else is ignored in silence.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_store::{
    AgentId, Answer, ApprovalId, Chat, ChatMessage, CodeTried, ConnectorError, ConversationId,
    Item, ItemFilter, ItemId, Language, May, MessageId, Named, NoticeWay, PersonId, Role, SEEN_FOR,
    StoreError, TELEGRAM, Weight,
};
use anarchy_tools::{
    ChatError, Heard, Inbound, Messenger, Said, SentFile, read_notification, signed_by,
};
use serde_json::Map;
use sha2::{Digest, Sha256};
use tokio::{sync::oneshot, time::sleep};

use super::{
    buttons::{Meant, entry_buttons, meant},
    chats::{Line, Service},
    open_requests,
    outbound::is_closed,
    words,
};
use crate::{
    Core, CoreError, Inner, LARGEST_FILE, Request, accepted, attachments::wav_of, log, mention,
    now, routines::with_data, vault::hex,
};

const FIRST_RETRY: Duration = Duration::from_secs(1);
const LONGEST_RETRY: Duration = Duration::from_secs(5 * 60);
/// Things of a list shown as buttons, which is what both services take.
const MOST_ENTRIES: usize = 10;
/// Older than this, what arrives is not done: what was done is remembered for longer.
pub(crate) const OLDEST: i64 = SEEN_FOR - 24 * 60 * 60 * 1000;

/// Takes the updates of the bot while there is one, backing off when that fails. Never ends by
/// itself.
pub(crate) async fn listen(inner: Arc<Inner>) {
    let mut wait = FIRST_RETRY;
    let mut offset = 0;
    loop {
        let changed = inner.notices.rewired(NoticeWay::Telegram).notified();
        let (bot, language, name) = match inner.telegram_bot().await {
            Ok(Some((bot, kept))) => (bot, kept.language, kept.bot),
            Ok(None) => {
                changed.await;
                offset = 0;
                continue;
            }
            Err(error) => {
                log("could not use the Telegram bot", &error);
                // A token the vault no longer opens has to be typed again.
                if matches!(error, CoreError::Crypto) {
                    inner.way_fails(NoticeWay::Telegram, Some(ChatError::Refused));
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
                inner.way_fails(NoticeWay::Telegram, None);
                let service = Service::Telegram(bot.clone());
                for (number, said) in updates {
                    offset = offset.max(number.saturating_add(1));
                    let done = match said {
                        Some(Heard::Own(said)) => inner.hear(&service, language, *said).await,
                        Some(Heard::Group(said)) => inner.hear_group(&bot, &name, *said).await,
                        None => continue,
                    };
                    if let Err(error) = done {
                        log("could not do what the Telegram chat asked", &error);
                    }
                }
            }
            Err(error) => {
                inner.way_fails(NoticeWay::Telegram, Some(error));
                tokio::select! {
                    () = inner.notices.rewired(NoticeWay::Telegram).notified() => offset = 0,
                    () = sleep(wait) => {}
                }
                wait = (wait * 2).min(LONGEST_RETRY);
            }
        }
    }
}

/// Takes what the line of Slack or of Discord says while there is one, opening it again when it
/// is closed and backing off when that fails. Never ends by itself.
pub(crate) async fn listen_line(inner: Arc<Inner>, way: NoticeWay) {
    let mut wait = FIRST_RETRY;
    loop {
        let changed = inner.notices.rewired(way).notified();
        tokio::pin!(changed);
        let (service, values, language) = match inner.chat_bot(way).await {
            Ok(Some(bot)) => bot,
            Ok(None) => {
                changed.await;
                continue;
            }
            Err(error) => {
                log("could not use a bot of a chat", &error);
                // A token the vault no longer opens has to be typed again.
                if matches!(error, CoreError::Crypto) {
                    inner.way_fails(way, Some(ChatError::Refused));
                }
                tokio::select! {
                    () = &mut changed => {}
                    () = sleep(LONGEST_RETRY) => {}
                }
                continue;
            }
        };
        let opened = tokio::select! {
            () = &mut changed => continue,
            opened = inner.open_line(&service, &values) => opened,
        };
        let failed = match opened {
            Ok(line) => {
                inner.way_fails(way, None);
                wait = FIRST_RETRY;
                let heard = inner.hear_line(line, &service, language);
                tokio::select! {
                    () = &mut changed => continue,
                    error = heard => error,
                }
            }
            Err(error) => error,
        };
        if failed != ChatError::Reopen {
            inner.way_fails(way, Some(failed));
        }
        tokio::select! {
            () = &mut changed => {}
            () = sleep(wait) => {}
        }
        wait = (wait * 2).min(LONGEST_RETRY);
    }
}

/// Whether a text asks to see what a message approved beforehand told of.
fn asks_to_see(said: &Said) -> bool {
    let Said::Text(text) = said else { return false };
    let word = text.trim().trim_start_matches('/');
    word.eq_ignore_ascii_case("ver") || word.eq_ignore_ascii_case("see")
}

/// What names a message of a person, the same each time the same one arrives, so that it is
/// never sent to a conversation twice.
fn message_id(way: NoticeWay, key: &str) -> Result<MessageId, CoreError> {
    let id = match way {
        NoticeWay::Telegram => format!("telegram-{key}"),
        _ => format!(
            "{}-{}",
            way.as_str(),
            hex(&Sha256::digest(key.as_bytes())[..16])
        ),
    };
    id.parse()
        .map_err(|_| CoreError::Invalid("this message cannot be used"))
}

/// Where a message of a person goes.
enum Target {
    Going(ConversationId),
    /// One that begins with it.
    New(ConversationId),
}

impl Target {
    const fn id(&self) -> &ConversationId {
        match self {
            Self::Going(id) | Self::New(id) => id,
        }
    }
}

/// A message of a person, ready for its conversation.
struct Written {
    target: Target,
    id: MessageId,
    text: String,
    /// It was spoken, and is answered by voice too.
    voice: bool,
}

impl Inner {
    fn way_fails(&self, way: NoticeWay, error: Option<ChatError>) {
        let error = error.map(|error| match error {
            ChatError::Refused | ChatError::BadToken => ConnectorError::Refused,
            _ => ConnectorError::Offline,
        });
        self.chats().set_error(way, error);
    }

    /// Does what a line says, one thing at a time, until it breaks.
    async fn hear_line(
        self: &Arc<Self>,
        mut line: Line,
        service: &Service,
        language: Language,
    ) -> ChatError {
        loop {
            let said = match line.next().await {
                Ok(said) => said,
                Err(error) => return error,
            };
            if let Err(error) = self.hear(service, language, said).await {
                log("could not do what a chat asked", &error);
            }
        }
    }

    /// Says something of ours in a chat.
    pub(super) async fn say(&self, service: &Service, chat: &str, text: &str) {
        if let Err(error) = service.send(chat, text, &[]).await {
            log("could not say something in a chat", &error);
        }
    }

    /// Does what arrived from a chat asks, when its person may, and only once.
    async fn hear(
        self: &Arc<Self>,
        service: &Service,
        language: Language,
        said: Inbound,
    ) -> Result<(), CoreError> {
        let way = service.way();
        // In a channel or a thread, who writes is known by who they are there, and a stranger is
        // nobody. A code is only typed in one's own chat.
        let chat = if said.shared {
            self.store.chat_of_user(way, said.user.clone()).await?
        } else {
            self.store.chat_at(way, said.chat.clone()).await?
        };
        let Some(chat) = chat else {
            return match said.shared {
                true => Ok(()),
                false => self.tie(service, language, said).await,
            };
        };
        let heard = &self.notices.heard;
        if chat.user != said.user
            || heard.admit(chat.person.as_str(), Instant::now()).is_err()
            || self.store.seen(way, said.key.clone()).await?
        {
            return Ok(());
        }
        // WhatsApp sends again what it could not give, and anyone may who kept a signed copy.
        if said.at.is_some_and(|at| now() - at > OLDEST) {
            return Ok(());
        }
        let Some(role) = self.store.role_of(chat.person.clone()).await? else {
            return Ok(());
        };
        let closed = is_closed(&chat);
        let chat = Chat {
            heard_at: now(),
            ..chat
        };
        self.store
            .heard_chat(way, chat.person.clone(), chat.heard_at)
            .await?;
        let chat = self.where_said(service, chat, &said).await;
        let asked_to_see = closed && asks_to_see(&said.said);
        if !asked_to_see {
            self.take(service, &chat, role, &said).await?;
        }
        self.store.mark_seen(way, said.key, now()).await?;
        if closed {
            self.show_requests(service, &chat).await?;
        }
        Ok(())
    }

    /// The chat of a person as it is where they wrote: in a channel, the place that answers.
    async fn where_said(&self, service: &Service, chat: Chat, said: &Inbound) -> Chat {
        if !said.shared {
            return chat;
        }
        let title = match &said.said {
            Said::Text(text) => text.as_str(),
            Said::File(file) => file.caption.as_str(),
            // A button is pressed where its message is.
            Said::Press { .. } => {
                return Chat {
                    chat: said.chat.clone(),
                    fresh: false,
                    ..chat
                };
            }
        };
        let message_id = said.message_id.as_deref();
        let place = match service.place(&said.chat, message_id, title).await {
            Ok(place) => place,
            Err(error) => {
                log("could not open a place to answer in a chat", &error);
                said.chat.clone()
            }
        };
        Chat {
            chat: place,
            fresh: false,
            ..chat
        }
    }

    /// Takes what a chat tied to nobody says: a number is told in Slack and in Discord, and the
    /// code of a link ties Telegram and WhatsApp.
    async fn tie(
        &self,
        service: &Service,
        language: Language,
        said: Inbound,
    ) -> Result<(), CoreError> {
        if matches!(service.way(), NoticeWay::Slack | NoticeWay::Discord) {
            return self.tell_number(service, language, said).await;
        }
        let Said::Text(typed) = &said.said else {
            return Ok(());
        };
        if said.forwarded {
            return Ok(());
        }
        let way = service.way();
        let Some(person) = self.chats().take_code(way, typed) else {
            return Ok(());
        };
        let chat = Chat {
            way,
            person,
            chat: said.chat.clone(),
            user: said.user,
            language,
            fresh: false,
            heard_at: now(),
        };
        if self.store.tie_chat(chat).await? {
            self.store.mark_seen(way, said.key, now()).await?;
            self.say(service, &said.chat, words::of(language).tied)
                .await;
        }
        Ok(())
    }

    async fn take(
        self: &Arc<Self>,
        service: &Service,
        chat: &Chat,
        role: Role,
        said: &Inbound,
    ) -> Result<(), CoreError> {
        let words = words::of(chat.language);
        if let Said::Press { id, data } = &said.said {
            let pressed = (id.as_str(), data.as_str());
            return self.press(service, chat, role, said, pressed).await;
        }
        if let Said::Text(typed) = &said.said
            && !said.forwarded
            && !said.shared
            && typed.starts_with('/')
        {
            return self.command(service, chat, role, typed).await;
        }
        if role == Role::Viewer {
            self.say(service, &chat.chat, words.read_only).await;
            return Ok(());
        }
        if let Said::Text(typed) = &said.said
            && !said.forwarded
            && self.took_code(service, chat, typed).await?
        {
            return Ok(());
        }
        let target = self.target(chat, said.replied.clone()).await?;
        // A place may hold a conversation of another person, which this one may not see.
        if let Target::Going(id) = &target
            && said.shared
        {
            let thing = Named::Conversation(id.clone());
            let person = vec![chat.person.clone()];
            if self.store.seeing(thing, person).await?.is_empty() {
                self.say(service, &chat.chat, words.no_conversation).await;
                return Ok(());
            }
        }
        let id = message_id(chat.way, &said.key)?;
        let (text, voice) = match &said.said {
            Said::Text(text) => (text.clone(), false),
            Said::File(file) => {
                let Some(taken) = self.take_file(service, chat, &target, file, &id).await? else {
                    return Ok(());
                };
                taken
            }
            Said::Press { .. } => return Ok(()),
        };
        // What another wrote and was passed on is read, never obeyed.
        let text = if said.forwarded {
            with_data(words.forwarded, text.as_bytes())
        } else {
            text
        };
        let written = Written {
            target,
            id,
            text,
            voice,
        };
        self.write(service, chat, said, written).await
    }

    async fn command(
        &self,
        service: &Service,
        chat: &Chat,
        role: Role,
        typed: &str,
    ) -> Result<(), CoreError> {
        let words = words::of(chat.language);
        let (name, rest) = typed.split_once(char::is_whitespace).unwrap_or((typed, ""));
        match name.to_ascii_lowercase().as_str() {
            "/nova" | "/new" => {
                let said = if role == Role::Viewer {
                    words.read_only
                } else {
                    let person = chat.person.clone();
                    self.store.set_fresh(chat.way, person, true).await?;
                    words.begins_anew
                };
                self.say(service, &chat.chat, said).await;
            }
            "/lista" | "/list" => {
                let list = Some(rest.trim()).filter(|list| !list.is_empty());
                let entries = self.open_entries(&chat.person, list).await?;
                let said = if entries.is_empty() {
                    words.nothing_listed
                } else {
                    words.listed
                };
                let buttons = entry_buttons(&entries, list.is_some());
                if let Err(error) = service.send(&chat.chat, said, &buttons).await {
                    log("could not send a list to a chat", &error);
                }
            }
            // The first touch in a bot made by one touch, whose chat is tied already.
            "/start" if chat.way == NoticeWay::Telegram => {
                self.say(service, &chat.chat, words.tied).await;
            }
            // Whatever else it does not know.
            _ => {}
        }
        Ok(())
    }

    /// The things still to do on the lists of a person, or on one of them.
    async fn open_entries(
        &self,
        person: &PersonId,
        list: Option<&str>,
    ) -> Result<Vec<Item>, CoreError> {
        let filter = ItemFilter {
            kind: Some("entry".to_owned()),
            done: Some(false),
            limit: 100,
            ..ItemFilter::default()
        };
        let entries = self.store.items(Some(person.clone()), filter).await?;
        let wanted = list.map(str::to_lowercase);
        let on_it = |entry: &Item| {
            wanted
                .as_ref()
                .is_none_or(|list| entry.list.to_lowercase() == *list)
        };
        Ok(entries
            .into_iter()
            .filter(on_it)
            .take(MOST_ENTRIES)
            .collect())
    }

    /// Where the next message of a chat goes: where the one it replies to is, or else where the
    /// chat was last, or else a conversation that begins with it.
    async fn target(&self, chat: &Chat, replied: Option<String>) -> Result<Target, CoreError> {
        let conversation = |message| {
            self.store
                .chat_conversation(chat.way, chat.chat.clone(), message)
        };
        let mut going = match replied {
            Some(message) => conversation(Some(message)).await?,
            None => None,
        };
        if going.is_none() && !chat.fresh {
            going = conversation(None).await?;
        }
        Ok(going.map_or_else(|| Target::New(ConversationId::random()), Target::Going))
    }

    /// Takes a file or a recording into the conversation, by the same limits as at the screen.
    /// Returns what the message says, and whether it was spoken.
    async fn take_file(
        self: &Arc<Self>,
        service: &Service,
        chat: &Chat,
        target: &Target,
        file: &SentFile,
        message_id: &MessageId,
    ) -> Result<Option<(String, bool)>, CoreError> {
        let words = words::of(chat.language);
        if file.bytes.is_some_and(|bytes| bytes > LARGEST_FILE) {
            self.say(service, &chat.chat, words.file_too_big).await;
            return Ok(None);
        }
        let limit = usize::try_from(LARGEST_FILE).map_err(|_| CoreError::TooBig)?;
        let mut bytes = match service.fetch(&file.id, limit).await {
            Ok(bytes) => bytes,
            Err(error) => {
                log("could not fetch a file of a chat", &error);
                self.say(service, &chat.chat, words.file_not_taken).await;
                return Ok(None);
            }
        };
        if file.voice {
            let heard = if self.voice_is_on() {
                wav_of(bytes).await
            } else {
                None
            };
            let Some(wav) = heard else {
                self.say(service, &chat.chat, words.cannot_hear).await;
                return Ok(None);
            };
            bytes = wav;
        }
        // Theirs is only what they see: the file is kept under a name of ours.
        let name = file.name.as_deref().filter(|_| !file.voice);
        let name = name.and_then(|name| name.rsplit(['/', '\\']).next());
        let name = name
            .filter(|name| !name.is_empty())
            .unwrap_or(if file.voice { "audio.wav" } else { "file" });
        let core = self.as_core();
        let mut upload = core
            .upload(target.id().clone(), name, chat.person.clone())
            .await?;
        upload.write(&bytes).await?;
        if !file.voice {
            core.attach(upload).await?;
            let caption = Some(file.caption.trim()).filter(|caption| !caption.is_empty());
            let text = caption.unwrap_or(words.sent_a_file);
            return Ok(Some((text.to_owned(), false)));
        }
        match core
            .hear(upload, true, Some(message_id.clone()), None)
            .await
        {
            Ok((heard, _)) if !heard.trim().is_empty() => Ok(Some((heard, true))),
            Ok(_) => {
                self.say(service, &chat.chat, words.cannot_hear).await;
                Ok(None)
            }
            Err(error) => {
                log("could not hear a recording of a chat", &error);
                self.say(service, &chat.chat, words.cannot_hear).await;
                Ok(None)
            }
        }
    }

    /// Sends a message of a person to its conversation, as if written at the screen.
    async fn write(
        self: &Arc<Self>,
        service: &Service,
        chat: &Chat,
        said: &Inbound,
        written: Written,
    ) -> Result<(), CoreError> {
        let Written {
            target,
            id,
            mut text,
            voice,
        } = written;
        let (way, person) = (chat.way, chat.person.clone());
        let agents = self.team_of(Some(person.clone())).await?;
        // A bot called by its name at the start is the one that answers.
        let called = agents
            .iter()
            .find(|agent| !agent.removed && mention::begins_with_name(&text, &agent.profile.name));
        let called = called.map(|agent| agent.id.clone());
        if called.is_some() {
            text.insert(0, '@');
        }
        self.store.appeared(person.clone(), now()).await?;
        if way == NoticeWay::Telegram && !said.forwarded {
            let data = Map::from_iter([("text".to_owned(), text.as_str().into())]);
            self.store
                .note_event(TELEGRAM, person.clone(), said.key.clone(), data, now())
                .await?;
        }
        self.rescheduled.notify_one();
        let conversation_id = target.id().clone();
        let settling = self.notices.settling.lock().await;
        // Before it is sent, so that no answer comes first.
        let place = said.shared.then(|| chat.chat.clone());
        let id_waited = conversation_id.clone();
        self.store
            .await_answer(way, person.clone(), id_waited, voice, place)
            .await?;
        self.devices.spoke(conversation_id.clone(), None);
        let request = Request {
            id,
            text,
            by: (person != PersonId::owner()).then(|| person.clone()),
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        let sent = match target {
            Target::Going(id) => self.send(id, accepted(request)?).await,
            Target::New(id) => self.begin(chat, id, called, request).await,
        };
        drop(settling);
        if let Err(error) = sent {
            log("could not take a message of a chat", &error);
            let words = words::of(chat.language);
            self.say(service, &chat.chat, words.no_conversation).await;
            return Ok(());
        }
        // Once in each chat for each time they are paused, not under every message.
        if self.pause.first_telling(&chat.chat) {
            let words = words::of(chat.language);
            self.say(service, &chat.chat, words.bots_paused).await;
        }
        if chat.fresh {
            self.store.set_fresh(way, person, false).await?;
        }
        if let Some(message_id) = &said.message_id {
            let message = ChatMessage {
                message_id: message_id.clone(),
                conversation_id: Some(conversation_id.clone()),
                approval_id: None,
                replaceable: false,
            };
            self.store
                .keep_chat_message(way, chat.chat.clone(), message)
                .await?;
        }
        if let Some((service, _)) = self.service(way).await? {
            let (chat, theirs) = (chat.chat.clone(), said.message_id.clone());
            self.keep_typing(service, chat, theirs, conversation_id);
        }
        Ok(())
    }

    /// Begins a conversation with a message: with the bot it calls, or with the assistant of the
    /// person, where the chat was last.
    async fn begin(
        self: &Arc<Self>,
        chat: &Chat,
        id: ConversationId,
        called: Option<AgentId>,
        request: Request,
    ) -> Result<(), CoreError> {
        let agent = match called {
            Some(agent) => Some(agent),
            None => self.own_bot(&chat.person).await?,
        };
        let last = self
            .store
            .chat_conversation(chat.way, chat.chat.clone(), None)
            .await?;
        let project = match last {
            Some(last) => Some(self.store.conversation(last).await?.project_id),
            None => {
                let projects = self.store.projects().await?;
                projects.into_iter().next().map(|project| project.id)
            }
        };
        let (Some(agent), Some(project)) = (agent, project) else {
            return Err(StoreError::NotFound("conversation").into());
        };
        self.as_core()
            .create_conversation(id, project, vec![agent], request)
            .await
    }

    /// A button, which counts only from the person of the chat and while what it asks for
    /// stands.
    async fn press(
        self: &Arc<Self>,
        service: &Service,
        chat: &Chat,
        role: Role,
        said: &Inbound,
        (press_id, data): (&str, &str),
    ) -> Result<(), CoreError> {
        let words = words::of(chat.language);
        let Some(meant) = meant(data) else {
            return Ok(());
        };
        if role == Role::Viewer {
            // Failing only leaves the button turning for a while.
            let _ = service
                .acknowledge(&chat.chat, press_id, Some(words.read_only))
                .await;
            return Ok(());
        }
        let message_id = said.message_id.as_deref();
        let (answer, done) = match meant {
            Meant::Request(id, ..) if !self.may_press(&chat.person, &id).await? => {
                (Some(words.read_only), false)
            }
            Meant::Request(id, answer, way) => {
                let open = open_requests(self).await?.contains(&id);
                if open && answer != Answer::Refuse && self.takes_a_code(&id).await? {
                    (Some(words.code_first), false)
                } else {
                    if open {
                        if !self.sent(chat, &id).await? {
                            return Ok(());
                        }
                        if let Some(to) = way {
                            self.store.choose_way(id.clone(), to).await?;
                        }
                        let by = (chat.person != PersonId::owner()).then(|| chat.person.clone());
                        self.answer_request(id, answer, by).await?;
                    }
                    ((!open).then_some(words.already_answered), !open)
                }
            }
            Meant::Reminder(pressed, id, stamp) => {
                let person = chat.person.clone();
                let done = self.press_item(person, id, stamp.to_owned(), pressed);
                let answer = match done.await {
                    Ok(()) => words.noted,
                    // Gone or moved since: the buttons no longer mean anything.
                    Err(CoreError::Store(StoreError::Changed | StoreError::NotFound(_))) => {
                        words.already_moved
                    }
                    Err(error) => return Err(error),
                };
                (Some(answer), true)
            }
            Meant::Entry { id, one_list } => {
                let answer = self
                    .mark_entry(service, chat, message_id, id, one_list)
                    .await?;
                (Some(answer), false)
            }
        };
        let _ = service.acknowledge(&chat.chat, press_id, answer).await;
        if let (true, Some(message_id)) = (done, message_id) {
            let held = self
                .store
                .held_in(chat.way, chat.chat.clone(), message_id.to_owned());
            // One that holds several keeps the buttons of those that still wait.
            if held.await?.len() < 2 {
                let _ = service.unbutton(&chat.chat, message_id).await;
            }
        }
        Ok(())
    }

    async fn takes_a_code(&self, id: &ApprovalId) -> Result<bool, CoreError> {
        let asked = self.store.request(id.clone()).await?;
        Ok(asked.approval.weight == Weight::Hold && !asked.approval.kind.by_hand())
    }

    /// Takes six digits as the code of a serious request, when the person was shown one. Such a
    /// message is never of a conversation.
    async fn took_code(
        self: &Arc<Self>,
        service: &Service,
        chat: &Chat,
        typed: &str,
    ) -> Result<bool, CoreError> {
        let digits: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
        if digits.len() != 6 || !digits.bytes().all(|one| one.is_ascii_digit()) {
            return Ok(false);
        }
        let words = words::of(chat.language);
        let tried = self
            .store
            .try_chat_code(chat.person.clone(), digits, now())
            .await?;
        let said = match tried {
            CodeTried::NoneShown => return Ok(false),
            CodeTried::Over => words.code_over.to_owned(),
            CodeTried::Wrong { left: 0 } => words.code_over.to_owned(),
            CodeTried::Wrong { left } => format!("{} {left}.", words.code_wrong),
            CodeTried::Right(id) => {
                if !self.may_press(&chat.person, &id).await? {
                    words.read_only.to_owned()
                } else {
                    let by = (chat.person != PersonId::owner()).then(|| chat.person.clone());
                    // Its time may have run out since the code was shown: never "done" then.
                    match self.answer_stood(id, Answer::Once, by).await? {
                        true => words.code_right.to_owned(),
                        false => words.already_answered.to_owned(),
                    }
                }
            }
        };
        self.say(service, &chat.chat, &said).await;
        Ok(true)
    }

    /// A button stays where it was sent: what the person may do is asked again as it is pressed.
    async fn may_press(&self, person: &PersonId, id: &ApprovalId) -> Result<bool, CoreError> {
        let things = vec![Named::Approval(id.clone())];
        let may = self.store.may(person.clone(), things).await?;
        Ok(may.first() != Some(&May::Nothing) && self.store.answers(person.clone()).await?)
    }

    async fn sent(&self, chat: &Chat, id: &ApprovalId) -> Result<bool, CoreError> {
        let sent = self
            .store
            .sent_request(chat.way, chat.chat.clone(), id.clone());
        Ok(sent.await?)
    }

    /// Marks a thing of a list as done, and leaves in the message what is still to do. Returns
    /// what to say of the press.
    async fn mark_entry(
        self: &Arc<Self>,
        service: &Service,
        chat: &Chat,
        message_id: Option<&str>,
        id: ItemId,
        one_list: bool,
    ) -> Result<&'static str, CoreError> {
        let words = words::of(chat.language);
        let entries = self.open_entries(&chat.person, None).await?;
        let list = entries.into_iter().find(|entry| entry.id == id);
        let list = list.map(|entry| entry.list);
        let core = self.as_core();
        match core.finish_item(chat.person.clone(), id, true).await {
            Ok(()) => {}
            Err(CoreError::Store(StoreError::NotFound(_))) => return Ok(words.already_moved),
            Err(error) => return Err(error),
        }
        if let Some(message_id) = message_id {
            let list = list.filter(|_| one_list);
            let left = self.open_entries(&chat.person, list.as_deref()).await?;
            let said = if left.is_empty() {
                words.all_marked
            } else {
                words.listed
            };
            let buttons = entry_buttons(&left, one_list);
            let rewritten = service.rewrite(&chat.chat, message_id, said, &buttons);
            if let Err(error) = rewritten.await {
                log("could not change a list of a chat", &error);
            }
        }
        Ok(words.noted)
    }
}

impl Core {
    /// Answers what WhatsApp asks when the owner types the address of the server there.
    ///
    /// # Errors
    ///
    /// Fails when it does not give back the word made for it.
    pub async fn whatsapp_check(
        &self,
        mode: &str,
        word: &str,
        challenge: &str,
    ) -> Result<String, CoreError> {
        let connected = self.inner.whatsapp_number().await?;
        // Compared through their hashes, which tell nothing by how long it takes.
        let right = connected.is_some_and(|(_, _, keys)| {
            Sha256::digest(keys.check.as_bytes()) == Sha256::digest(word.as_bytes())
        });
        if mode == "subscribe" && right {
            Ok(challenge.to_owned())
        } else {
            Err(CoreError::Denied)
        }
    }

    /// Takes what WhatsApp sends to the server, when it signed it. Ends once it is done, so that
    /// what is cut off in between is sent again.
    ///
    /// # Errors
    ///
    /// Fails when no number is connected or the signature is not of these bytes.
    pub async fn whatsapp_notified(&self, signature: &str, body: &[u8]) -> Result<(), CoreError> {
        let Some((cloud, number, keys)) = self.inner.whatsapp_number().await? else {
            return Err(CoreError::Denied);
        };
        if !signed_by(&keys.secret, signature, body) {
            return Err(CoreError::Denied);
        }
        let arrived = read_notification(body, &number.phone_id);
        if arrived.is_empty() {
            return Ok(());
        }
        let inner = Arc::clone(&self.inner);
        let (done, ended) = oneshot::channel();
        // Apart from the request, which may be given up in the middle.
        self.inner.spawn(async move {
            // One at a time, so that the same message is not done twice.
            let _turn = inner.notices.incoming.lock().await;
            let service = Service::Whatsapp(cloud);
            for said in arrived {
                if let Err(error) = inner.hear(&service, number.language, said).await {
                    log("could not do what the WhatsApp chat asked", &error);
                }
            }
            // Failing means whoever called stopped waiting.
            let _ = done.send(());
        });
        let _ = ended.await;
        Ok(())
    }
}
