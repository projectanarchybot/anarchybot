//! What the server says in the chats: notices, whole answers with their files, what was decided
//! of a request, and that a bot is at work.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anarchy_store::{
    Answer, ApprovalId, Asked, Awaiting, Chat, ChatMessage, ConnectorError, ConversationId,
    Language, NoticeWay, PersonId, Voice, Weight,
};
use anarchy_tools::{Button, ChatError, Messenger, OutFile, fits, pieces, within_limit};
use anarchy_voice::{SAMPLE_RATE, spoken, wav_file};
use tokio::time::{Instant, sleep};

use super::{
    Kind, Notice, body,
    buttons::{asked_for, reminder_buttons, request_buttons, request_text, visible},
    chats::Service,
    open_requests, screen_of,
    words::{self, Words},
};
use crate::{ActivityState, CoreError, Inner, LARGEST_FILE, event::activities, log, now};

/// For how long after a person wrote WhatsApp still takes a free message.
const WINDOW: i64 = 24 * 60 * 60 * 1000;
/// Files of one answer that go to a chat.
const MOST_FILES: usize = 5;
/// The start of an answer that is spoken, in characters.
const LONGEST_SPOKEN: usize = 2_000;
/// No longer than this is a bot said to be typing.
const LONGEST_TYPING: Duration = Duration::from_secs(10 * 60);
/// The requests one message holds, and the buttons it takes, before the next goes by itself.
const MOST_HELD: usize = 4;
const MOST_BUTTONS: usize = 10;

/// What a message of ours is about, for replies, buttons and what takes its place.
pub(super) struct About<'a> {
    pub(super) conversation_id: Option<&'a ConversationId>,
    pub(super) approval_id: Option<&'a ApprovalId>,
    pub(super) replaceable: bool,
    /// What is sent in its place when free messages are not taken, and whom it names.
    pub(super) template: &'static str,
    pub(super) who: &'a str,
}

/// Whether a message of ours reached the chat of a person of the house, and why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reached {
    Sent,
    /// Their hours of silence hold it.
    Quiet,
    /// They wrote too long ago for their service to take a free message.
    Closed,
    NoWay,
}

/// Whether only a message approved beforehand is taken by this chat now.
pub(super) fn is_closed(chat: &Chat) -> bool {
    chat.way == NoticeWay::Whatsapp && now() - chat.heard_at > WINDOW
}

/// What a request asks for, as read in the language of these words.
fn about_of(asked: &Asked, words: &Words) -> String {
    if asked.approval.proof {
        return words.proof.to_owned();
    }
    let change = asked.approval.change.as_ref();
    change.map_or_else(|| asked_for(asked), |change| visible(&words.change(change)))
}

/// The kind of a file a person opens, which alone goes to a chat.
fn mime_of(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "pdf" => "application/pdf",
        "txt" | "md" | "csv" => "text/plain",
        "gif" | "webp" | "docx" | "xlsx" | "pptx" | "odt" | "ods" | "zip" | "mp3" | "wav"
        | "m4a" | "ogg" | "ics" | "vcf" => "application/octet-stream",
        _ => return None,
    })
}

async fn read_small(path: &Path) -> Option<Vec<u8>> {
    // A link is not followed: it may lead out of the folder of the conversation.
    let kept = tokio::fs::symlink_metadata(path).await.ok()?;
    if !kept.is_file() || kept.len() > LARGEST_FILE {
        return None;
    }
    tokio::fs::read(path).await.ok()
}

impl Inner {
    /// Sends one message to a chat, or what stands for it, and remembers what it is about. Returns
    /// it, when it went.
    pub(super) async fn post(
        &self,
        service: &Service,
        chat: &Chat,
        text: &str,
        buttons: &[Button],
        about: About<'_>,
    ) -> Result<Option<String>, CoreError> {
        let way = service.way();
        let mut sent = if is_closed(chat) {
            Err(ChatError::Closed)
        } else {
            service.send(&chat.chat, text, buttons).await
        };
        let mut pressable = !buttons.is_empty();
        if sent == Err(ChatError::Closed) {
            pressable = false;
            sent = service
                .ready(&chat.chat, about.template, chat.language, about.who)
                .await;
        }
        match sent {
            Ok(message_id) => {
                self.chats().set_error(way, None);
                let message = ChatMessage {
                    message_id: message_id.clone(),
                    conversation_id: about.conversation_id.cloned(),
                    approval_id: about.approval_id.filter(|_| pressable).cloned(),
                    replaceable: about.replaceable,
                };
                self.store
                    .keep_chat_message(way, chat.chat.clone(), message)
                    .await?;
                Ok(Some(message_id))
            }
            Err(error) => {
                log("could not send to a chat", &error);
                if error == ChatError::Refused {
                    self.chats().set_error(way, Some(ConnectorError::Refused));
                }
                Ok(None)
            }
        }
    }

    /// Says `text` as it is in a chat of this person, by the way they wrote there. No template
    /// stands for it: it would not say what was agreed to.
    pub(crate) async fn tell_person(
        &self,
        person: &PersonId,
        text: &str,
    ) -> Result<Reached, CoreError> {
        if self.quiet_of_until(person, now()).await?.is_some() {
            return Ok(Reached::Quiet);
        }
        let mut reached = Reached::NoWay;
        let chats = self.store.chats().await?;
        for chat in chats.into_iter().filter(|chat| chat.person == *person) {
            if is_closed(&chat) {
                reached = Reached::Closed;
                continue;
            }
            let Some((service, _)) = self.service(chat.way).await? else {
                continue;
            };
            let text = within_limit(text.to_owned(), service.limit());
            match service.send(&chat.chat, &text, &[]).await {
                Ok(_) => return Ok(Reached::Sent),
                Err(error) => log("could not send to a chat", &error),
            }
        }
        Ok(reached)
    }

    /// Where to go for what only the person at the screen does.
    fn how_to_reach(
        &self,
        screen: &str,
        conversation_id: &ConversationId,
        words: &Words,
    ) -> String {
        match self.notices.address() {
            Some(address) => format!("{address}/#/{screen}/{conversation_id}"),
            None => words.open_the_program.to_owned(),
        }
    }

    /// What one message of a chat says of the requests it holds: each by its number when there are
    /// several, with its buttons while it waits. `None` when several do not all fit.
    async fn held_message(
        &self,
        service: &Service,
        language: Language,
        held: &[(Asked, bool)],
    ) -> Result<Option<(String, Vec<Button>)>, CoreError> {
        let words = words::of(language);
        let several = held.len() > 1;
        let (mut texts, mut buttons) = (Vec::new(), Vec::new());
        for (number, (asked, pressable)) in (1..).zip(held) {
            let verdict = asked.approval.answer.map(|answer| match answer {
                Answer::Once | Answer::Always | Answer::Turn => words.allowed,
                Answer::Refuse => words.refused,
                Answer::Expired => words.expired,
            });
            let screen = (verdict.is_none() && asked.approval.kind.by_hand()).then(|| {
                let screen = screen_of(asked.approval.proof);
                self.how_to_reach(screen, &asked.conversation_id, words)
            });
            let who = self.agent_name(&asked.agent_id).await?;
            let coded = asked.approval.weight == Weight::Hold && !asked.approval.kind.by_hand();
            let mut what = about_of(asked, words);
            if coded && verdict.is_none() {
                what = format!("{what}\n\n{}", words.code_first);
            }
            let limit = service.limit();
            let (mut text, whole) = request_text(&who, &what, words, screen.as_deref(), limit);
            if several && !whole {
                return Ok(None);
            }
            if let Some(verdict) = verdict {
                text = format!("{verdict}\n\n{text}");
            } else if *pressable {
                let id = &asked.approval.id;
                let ways = self.store.ways_asked(id.clone()).await?;
                buttons.extend(request_buttons(id, &ways, words, coded).into_iter().map(
                    |mut one| {
                        if several {
                            one.label = format!("{number}. {}", one.label).into();
                        }
                        one
                    },
                ));
            }
            texts.push(if several {
                format!("{number}. {text}")
            } else {
                text
            });
        }
        let text = texts.join("\n\n");
        if several && !(fits(&text, service.limit()) && buttons.len() <= MOST_BUTTONS) {
            return Ok(None);
        }
        Ok(Some((within_limit(text, service.limit()), buttons)))
    }

    /// Puts a new request in the message of a chat where others still wait, which is changed
    /// without a sound. False when there is none, or it does not fit: it then goes by itself.
    async fn join_waiting(
        &self,
        service: &Service,
        chat: &Chat,
        id: &ApprovalId,
        pressable: bool,
    ) -> Result<bool, CoreError> {
        let (way, address) = (chat.way, chat.chat.clone());
        let Some(message_id) = self.store.waiting_message(way, address.clone()).await? else {
            return Ok(false);
        };
        let held = self.store.held_in(way, address.clone(), message_id.clone());
        let mut held = held.await?;
        if held.len() >= MOST_HELD || held.iter().any(|(one, _)| one.approval.id == *id) {
            return Ok(false);
        }
        held.push((self.store.request(id.clone()).await?, pressable));
        let Some((text, buttons)) = self.held_message(service, chat.language, &held).await? else {
            return Ok(false);
        };
        if let Err(error) = service
            .rewrite(&address, &message_id, &text, &buttons)
            .await
        {
            log("could not change a message of a chat", &error);
            return Ok(false);
        }
        self.store
            .keep_held(way, address, message_id, id.clone(), pressable)
            .await?;
        Ok(true)
    }

    /// The message about a request, with its buttons when the chat may decide it.
    async fn request_message(
        &self,
        service: &Service,
        language: Language,
        (id, conversation_id): (&ApprovalId, &ConversationId),
        (who, about): (&str, &str),
        // Where it is done, when only the person at the screen does it, and whether it is serious.
        (by_hand, held): (Option<&str>, bool),
        may: bool,
    ) -> Result<(String, Vec<Button>), CoreError> {
        let words = words::of(language);
        let screen = by_hand.map(|screen| self.how_to_reach(screen, conversation_id, words));
        let coded = held && by_hand.is_none();
        let about = match coded {
            true => format!("{about}\n\n{}", words.code_first),
            false => about.to_owned(),
        };
        let (text, whole) = request_text(who, &about, words, screen.as_deref(), service.limit());
        let buttons = if whole && by_hand.is_none() && may {
            let ways = self.store.ways_asked(id.clone()).await?;
            request_buttons(id, &ways, words, coded)
        } else {
            Vec::new()
        };
        Ok((text, buttons))
    }

    /// Sends the notice to a chat, in the place of the one before about the same conversation.
    /// In a shared place the buttons are shown to all, and only who may answer is heard.
    pub(super) async fn notify_chat(
        &self,
        chat: &Chat,
        notice: &Notice,
        with_text: bool,
        shared: bool,
    ) -> Result<(), CoreError> {
        let Some((service, _)) = self.service(chat.way).await? else {
            return Ok(());
        };
        let words = words::of(chat.language);
        let may = shared || self.store.answers(chat.person.clone()).await?;
        let asked = notice
            .approval_id
            .as_ref()
            .zip(notice.conversation_id.as_ref())
            .filter(|_| notice.kind == Kind::Request);
        let (text, buttons) = match asked {
            Some(ids) => {
                let about = notice.about_in(words);
                let said = (notice.who.as_str(), about.as_ref());
                let by_hand = notice.by_hand.then(|| screen_of(notice.proof));
                let how = (by_hand, notice.held);
                self.request_message(&service, chat.language, ids, said, how, may)
                    .await?
            }
            None => {
                let text = format!("{}: {}", notice.who, body(notice, with_text, words));
                let item = notice.item.as_ref().filter(|_| may);
                let buttons = item.map(|item| reminder_buttons(&item.id, &item.stamp, words));
                (text, buttons.unwrap_or_default())
            }
        };
        if let Some(conversation_id) = &notice.conversation_id {
            let replaced =
                self.store
                    .take_replaced(chat.way, chat.chat.clone(), conversation_id.clone());
            for message_id in replaced.await? {
                // One too old to be deleted stays.
                let _ = service.retract(&chat.chat, &message_id).await;
            }
        }
        let about = About {
            conversation_id: notice.conversation_id.as_ref(),
            approval_id: notice.approval_id.as_ref(),
            replaceable: notice.approval_id.is_none(),
            template: match asked {
                Some(_) => words::REQUEST_TEMPLATE,
                None => words::NOTICE_TEMPLATE,
            },
            who: &notice.who,
        };
        // Where a message can be changed, the requests that wait share one.
        let changes = matches!(
            chat.way,
            NoticeWay::Telegram | NoticeWay::Slack | NoticeWay::Discord
        );
        let request = asked.map(|(id, _)| id).filter(|_| changes);
        if let Some(id) = request
            && !notice.rings
            && self
                .join_waiting(&service, chat, id, may && !notice.by_hand)
                .await?
        {
            return Ok(());
        }
        let text = within_limit(text, service.limit());
        let sent = self.post(&service, chat, &text, &buttons, about).await?;
        if let Some((message_id, id)) = sent.zip(request) {
            let pressable = !buttons.is_empty();
            self.store
                .keep_held(
                    chat.way,
                    chat.chat.clone(),
                    message_id,
                    id.clone(),
                    pressable,
                )
                .await?;
        }
        Ok(())
    }

    /// Shows the open requests of a person that their chat has no buttons for, as when they come
    /// back to it after it closed.
    pub(super) async fn show_requests(
        &self,
        service: &Service,
        chat: &Chat,
    ) -> Result<(), CoreError> {
        let words = words::of(chat.language);
        let may = self.store.answers(chat.person.clone()).await?;
        for asked in self.store.seen_requests(Some(chat.person.clone())).await? {
            let asker = self.store.conversation_asker(asked.conversation_id.clone());
            let theirs =
                chat.person == PersonId::owner() || asker.await?.as_ref() == Some(&chat.person);
            let id = &asked.approval.id;
            let sent = self
                .store
                .sent_request(chat.way, chat.chat.clone(), id.clone());
            if !theirs || sent.await? {
                continue;
            }
            let who = self.agent_name(&asked.agent_id).await?;
            let ids = (id, &asked.conversation_id);
            let by_hand = asked
                .approval
                .kind
                .by_hand()
                .then(|| screen_of(asked.approval.proof));
            let what = about_of(&asked, words);
            let said = (who.as_str(), what.as_str());
            let (text, buttons) = self
                .request_message(
                    service,
                    chat.language,
                    ids,
                    said,
                    (by_hand, asked.approval.weight == Weight::Hold),
                    may,
                )
                .await?;
            let about = About {
                conversation_id: Some(&asked.conversation_id),
                approval_id: Some(id),
                replaceable: false,
                template: words::REQUEST_TEMPLATE,
                who: &who,
            };
            let text = within_limit(text, service.limit());
            self.post(service, chat, &text, &buttons, about).await?;
        }
        Ok(())
    }

    async fn states_of(
        &self,
        conversation_id: &ConversationId,
    ) -> Result<Vec<ActivityState>, CoreError> {
        let turns = self.store.agent_turns(conversation_id.clone(), now());
        let states = activities(turns.await?).into_iter();
        Ok(states.map(|one| one.state).collect())
    }

    /// Says that a bot is at work on what a chat asked, while it is.
    pub(super) fn keep_typing(
        self: &Arc<Self>,
        service: Service,
        chat: String,
        message_id: Option<String>,
        conversation_id: ConversationId,
    ) {
        let inner = Arc::clone(self);
        self.spawn(async move {
            let until = Instant::now() + LONGEST_TYPING;
            while Instant::now() < until {
                let Ok(states) = inner.states_of(&conversation_id).await else {
                    break;
                };
                let working = states.iter().any(|state| {
                    matches!(
                        state,
                        ActivityState::Working { .. } | ActivityState::Queued { .. }
                    )
                });
                if !working {
                    break;
                }
                // Only a sign of life: failing is of no matter.
                let _ = service.typing(&chat, message_id.as_deref()).await;
                sleep(service.typing_lasts()).await;
            }
        });
    }

    /// Sends the whole answer to the chats that wait for a conversation, with the files it made.
    /// Returns those that got it.
    pub(super) async fn answer_chats(
        self: &Arc<Self>,
        conversation_id: &ConversationId,
        (who, spoken_with): (&str, Voice),
        failed: bool,
        text: &str,
        made: &[PathBuf],
    ) -> Result<Vec<(NoticeWay, PersonId)>, CoreError> {
        let settling = self.notices.settling.lock().await;
        let awaiting = self.store.awaiting(conversation_id.clone()).await?;
        let mut answered = Vec::new();
        if awaiting.is_empty() {
            return Ok(answered);
        }
        let states = self.states_of(conversation_id).await?;
        let more_to_come = states.iter().any(|state| {
            matches!(
                state,
                ActivityState::Working { .. }
                    | ActivityState::Queued { .. }
                    | ActivityState::Paused { .. }
                    | ActivityState::Held { .. }
            )
        });
        // Settled before anything is sent, which takes a while: what the person writes meanwhile
        // is waited for on its own.
        if !more_to_come {
            self.store.stop_awaiting(conversation_id.clone()).await?;
        }
        drop(settling);
        for Awaiting { chat, voice, place } in awaiting {
            let chat = match place {
                Some(place) => Chat {
                    chat: place,
                    ..chat
                },
                None => chat,
            };
            let Some((service, _)) = self.service(chat.way).await? else {
                continue;
            };
            let words = words::of(chat.language);
            let said = match (failed, text.trim()) {
                (true, _) => words.failed,
                (false, "") => words.answered,
                (false, text) => text,
            };
            // Only one message stands for all of it.
            let closed = is_closed(&chat);
            let most = if closed { 1 } else { usize::MAX };
            let mut sent = false;
            let whole = format!("{who}: {said}");
            for piece in pieces(&whole, service.limit()).into_iter().take(most) {
                let about = About {
                    conversation_id: Some(conversation_id),
                    approval_id: None,
                    replaceable: false,
                    template: words::NOTICE_TEMPLATE,
                    who,
                };
                sent = self
                    .post(&service, &chat, &piece, &[], about)
                    .await?
                    .is_some();
                if !sent {
                    break;
                }
            }
            if !sent {
                continue;
            }
            answered.push((chat.way, chat.person.clone()));
            if closed {
                continue;
            }
            self.send_files(&service, &chat, made).await?;
            let spoken = voice
                && !failed
                && chat.way == NoticeWay::Telegram
                && !text.trim().is_empty()
                && self.voice_is_on();
            if spoken {
                self.speak_to(service, chat, text.trim(), spoken_with);
            }
        }
        Ok(answered)
    }

    async fn send_files(
        &self,
        service: &Service,
        chat: &Chat,
        made: &[PathBuf],
    ) -> Result<(), CoreError> {
        let openable = made.iter().filter_map(|path| Some((path, mime_of(path)?)));
        for (path, mime) in openable.take(MOST_FILES) {
            let name = path.file_name().and_then(|name| name.to_str());
            let Some((name, bytes)) = name.zip(read_small(path).await) else {
                continue;
            };
            let file = OutFile {
                name,
                mime,
                bytes: &bytes,
            };
            if let Err(error) = service.send_file(&chat.chat, file).await {
                log("could not send a file to a chat", &error);
                let words = words::of(chat.language);
                let text = format!("{} {name}", words.file_not_sent);
                // Failing to say it leaves the file on the screen all the same.
                let _ = service.send(&chat.chat, &text, &[]).await;
            }
        }
        Ok(())
    }

    /// Says an answer too, as a recording, which takes a while and holds nothing else up.
    fn speak_to(self: &Arc<Self>, service: Service, chat: Chat, text: &str, voice: Voice) {
        let inner = Arc::clone(self);
        let text: String = text.chars().take(LONGEST_SPOKEN).collect();
        self.spawn(async move {
            if let Err(error) = inner.speak_in_chat(&service, &chat, text, voice).await {
                log("could not speak in a chat", &error);
            }
        });
    }

    async fn speak_in_chat(
        &self,
        service: &Service,
        chat: &Chat,
        text: String,
        voice: Voice,
    ) -> Result<(), CoreError> {
        let language = spoken::language_of(&text).unwrap_or(match chat.language {
            Language::Pt => anarchy_voice::Language::Pt,
            Language::Es => anarchy_voice::Language::Es,
            Language::En => anarchy_voice::Language::En,
        });
        let client = self.voice_client()?;
        let speed = self.voice_of_person(&chat.person).await.speed;
        let mut speech = client.speak(text, language, voice.as_str(), speed).await?;
        let mut sound = Vec::new();
        while let Some(piece) = speech.next().await {
            sound.extend(piece?);
        }
        let file = wav_file(SAMPLE_RATE, &sound);
        let file = OutFile {
            name: words::of(chat.language).spoken,
            mime: "audio/wav",
            bytes: &file,
        };
        if let Err(error) = service.send_file(&chat.chat, file).await {
            log("could not send a recording to a chat", &error);
        }
        Ok(())
    }

    /// Says in the chats what was decided of a request, and takes its buttons away. A message
    /// that holds others keeps theirs.
    pub(super) async fn settle_in_chats(&self, asked: &Asked) -> Result<(), CoreError> {
        let id = asked.approval.id.clone();
        let mut messages = self.store.take_buttons(id.clone()).await?;
        for message in self.store.holding(id).await? {
            if !messages.contains(&message) {
                messages.push(message);
            }
        }
        if messages.is_empty() {
            return Ok(());
        }
        let chats = self.store.chats().await?;
        for (way, address, message_id) in messages {
            let Some((service, language)) = self.service(way).await? else {
                continue;
            };
            // A place of a channel is nobody's own chat, and speaks as the bot was connected.
            let chat = chats
                .iter()
                .find(|chat| chat.way == way && chat.chat == address);
            let language = chat.map_or(language, |chat| chat.language);
            let held = self.store.held_in(way, address.clone(), message_id.clone());
            let mut held = held.await?;
            if held.is_empty() {
                held.push((asked.clone(), false));
            }
            let Some((text, buttons)) = self.held_message(&service, language, &held).await? else {
                continue;
            };
            let done = service
                .rewrite(&address, &message_id, &text, &buttons)
                .await;
            if let Err(error) = done {
                log("could not change a message of a chat", &error);
            }
        }
        Ok(self.store.forget_held().await?)
    }

    /// Buttons of requests answered while the server was off.
    pub(super) async fn drop_old_buttons(&self) -> Result<(), CoreError> {
        for asked in self.store.answered_held().await? {
            self.settle_in_chats(&asked).await?;
        }
        let kept = self.store.chat_requests().await?;
        if kept.is_empty() {
            return Ok(());
        }
        let open = open_requests(self).await?;
        for approval_id in kept.into_iter().filter(|id| !open.contains(id)) {
            for (way, chat, message_id) in self.store.take_buttons(approval_id).await? {
                if let Some((service, _)) = self.service(way).await? {
                    let _ = service.unbutton(&chat, &message_id).await;
                }
            }
        }
        Ok(())
    }
}
