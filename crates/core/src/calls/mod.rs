//! A live call with one bot: what is said both ways over the voice program, on top of a
//! conversation whose turns are the usual ones.

mod consent;
mod record;
mod session;
mod speaker;
mod split;

use std::{
    collections::{HashMap, HashSet},
    sync::{self, Arc, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_engine::ToolCall;
use anarchy_store::{
    AgentId, Answer, ApprovalId, BrowserId, CallId, CallStart, ConversationId, May, Named, Paired,
    PersonId, StoreError,
};
use anarchy_voice::{Failure, Language, Microphone, PartKind};
use serde::Serialize;
use tokio::sync::mpsc;

use crate::{Core, CoreError, Inner, log, now};

/// News and commands that may wait, each way.
const WAITING: usize = 256;

/// The times a call works with.
#[derive(Debug, Clone, Copy)]
pub struct CallTimes {
    /// Quiet for this long and the bot asks whether anybody is there.
    pub ask_after: Duration,
    /// Quiet for this long and the call ends.
    pub end_after: Duration,
    /// A call that nobody ends, ends by itself.
    pub longest: Duration,
    /// How long before that it is told.
    pub warn_before: Duration,
    /// How long a call whose line fell waits for it.
    pub wait_for_line: Duration,
}

impl Default for CallTimes {
    fn default() -> Self {
        Self {
            ask_after: Duration::from_secs(4 * 60),
            end_after: Duration::from_secs(5 * 60),
            longest: Duration::from_secs(2 * 60 * 60),
            warn_before: Duration::from_secs(5 * 60),
            wait_for_line: Duration::from_secs(2 * 60),
        }
    }
}

/// How a call stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallState {
    Calling,
    Listening,
    Thinking,
    Speaking,
    /// Asking whether anybody is there.
    Asking,
    /// The line fell.
    OnHold,
}

/// Why a call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallEnd {
    HungUp,
    Silence,
    TooLong,
    /// The line did not come back.
    Lost,
    /// The voice or the conversation was taken away.
    Gone,
}

impl CallEnd {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::HungUp => "hungUp",
            Self::Silence => "silence",
            Self::TooLong => "tooLong",
            Self::Lost => "lost",
            Self::Gone => "gone",
        }
    }
}

/// What the browser holding a call is told.
#[derive(Debug, Clone, PartialEq)]
pub enum CallNews {
    State(CallState),
    /// What the person is saying, or said.
    Heard {
        text: String,
        done: bool,
    },
    /// The sentence whose sound follows, numbered through the call.
    Sentence {
        number: u32,
        text: String,
    },
    /// 16-bit samples of one channel, at [`anarchy_voice::SAMPLE_RATE`].
    Sound(Vec<u8>),
    /// What of the answer is for reading, as markdown, all of it so far.
    Shown(String),
    /// What was being said is not to be heard any more.
    Hush,
    /// The call ends by itself in that long.
    EndingSoon {
        minutes: u64,
    },
    Ended(CallEnd),
}

/// What the browser holding a call says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallControl {
    HangUp,
    /// The latest sentence that began to sound, and whether all the sound that came has played.
    Played {
        sentence: u32,
        done: bool,
    },
    /// The card of a request is on the screen.
    CardShown(ApprovalId),
}

pub(crate) enum Order {
    Control(CallControl),
    /// The line came back.
    Back(mpsc::Sender<CallNews>),
}

struct Live {
    person: PersonId,
    holder: BrowserId,
    conversation_id: ConversationId,
    agent_id: AgentId,
    /// Of a meeting, where any bot of it speaks.
    meeting: bool,
    orders: mpsc::Sender<Order>,
    microphone: Microphone,
    on_hold: bool,
    /// The last sentence heard of an answer that was spoken over, not yet told to the bot.
    interrupted: Option<String>,
}

/// The calls going on.
#[derive(Default)]
pub(crate) struct Calls {
    live: sync::Mutex<HashMap<CallId, Live>>,
    /// The requests that a spoken yes may answer.
    speakable: sync::Mutex<HashSet<ApprovalId>>,
}

impl std::fmt::Debug for Calls {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Calls")
    }
}

fn lock<T>(mutex: &sync::Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing done under these locks can panic.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Calls {
    /// What a turn of the bot in a call is told besides, at the end of what it is asked.
    pub(crate) fn note(
        &self,
        conversation_id: &ConversationId,
        agent_id: &AgentId,
    ) -> Option<String> {
        let mut live = lock(&self.live);
        let call = live.values_mut().find(|call| {
            call.conversation_id == *conversation_id && (call.meeting || call.agent_id == *agent_id)
        })?;
        let mut note =
            "\n\nThe person is on a live call with you and hears your answer. Answer in \
            a few short sentences, made to be heard. Leave lists, tables, code and addresses for \
            the end: what comes from the first of them on is shown on the screen, not read."
                .to_owned();
        if let Some(heard) = call.interrupted.take() {
            note.push_str(" The person spoke over your last answer, having heard it up to: \"");
            note.push_str(&heard);
            note.push('"');
        }
        Some(note)
    }

    /// Decides, as a request is made, whether a spoken yes may answer it.
    pub(crate) fn weigh(&self, id: &ApprovalId, call: &ToolCall) {
        if consent::may_be_spoken(call) {
            lock(&self.speakable).insert(id.clone());
        }
    }

    fn speakable(&self, id: &ApprovalId) -> bool {
        lock(&self.speakable).contains(id)
    }

    /// An answered request is not asked about again.
    pub(crate) fn answered(&self, id: &ApprovalId) {
        lock(&self.speakable).remove(id);
    }

    fn interrupted(&self, id: &CallId, heard: Option<String>) {
        if let Some(call) = lock(&self.live).get_mut(id) {
            call.interrupted = heard;
        }
    }

    fn orders(&self, id: &CallId, holder: &BrowserId) -> Result<mpsc::Sender<Order>, CoreError> {
        lock(&self.live)
            .get(id)
            .filter(|call| call.holder == *holder)
            .map(|call| call.orders.clone())
            .ok_or(CoreError::Invalid("there is no such call"))
    }

    /// The lines of the calls with a bot its person may no longer have work.
    pub(crate) fn of_those_kept_from(&self, pairs: &[Paired]) -> Vec<mpsc::Sender<Order>> {
        lock(&self.live)
            .values()
            .filter(|call| {
                pairs.iter().any(|pair| {
                    pair.kept_from && pair.person == call.person && pair.agent_id == call.agent_id
                })
            })
            .map(|call| call.orders.clone())
            .collect()
    }

    fn hold(&self, id: &CallId, on_hold: bool) {
        if let Some(call) = lock(&self.live).get_mut(id) {
            call.on_hold = on_hold;
        }
    }

    /// What a microphone takes is heard and forgotten.
    fn feed(&self, id: &CallId, frame: Vec<u8>) {
        if let Some(call) = lock(&self.live).get(id) {
            call.microphone.feed(frame);
        }
    }

    /// Lets go of every call, which stops it where it is.
    pub(crate) fn close(&self) {
        lock(&self.live).clear();
    }

    fn remove(&self, id: &CallId) {
        lock(&self.live).remove(id);
    }
}

/// Who calls, and what they speak.
#[derive(Debug, Clone)]
pub struct Caller {
    pub person: PersonId,
    /// The browser the call is in: only it may take it up again or command it.
    pub holder: BrowserId,
    /// The same, when it is not the owner: what they say is theirs.
    pub by: Option<PersonId>,
    pub language: Language,
}

impl Core {
    /// Calls the one bot of a conversation, or the meeting of a group, which begins with the call
    /// when it is only marked. What comes back is told until the call ends.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has not one bot, the person is on another call or the voice of
    /// calls is not on.
    pub async fn start_call(
        &self,
        conversation_id: ConversationId,
        caller: Caller,
    ) -> Result<(CallId, mpsc::Receiver<CallNews>), CoreError> {
        self.reach(&caller.person, &conversation_id).await?;
        let inner = &self.inner;
        let conversation = inner.store.conversation(conversation_id.clone()).await?;
        let meeting = match conversation.agent_ids.as_slice() {
            [_] => None,
            _ => Some(
                self.meeting_to_call(&conversation_id, &caller.person)
                    .await?,
            ),
        };
        // The chair stands for a meeting in what is kept of who is on the line.
        let agent_id = match &meeting {
            Some(meeting) => meeting.chair.clone(),
            None => conversation.agent_ids[0].clone(),
        };
        let bot = vec![Named::Agent(agent_id.clone())];
        if self.may(&caller.person, bot).await?.first() == Some(&May::Nothing) {
            return Err(StoreError::NotFound("agent").into());
        }
        if meeting.is_none() {
            let agent = inner.store.agent(agent_id.clone()).await?;
            if agent.removed || agent.paused_until.is_some_and(|until| until > now()) {
                return Err(CoreError::Invalid("this bot is paused or retired"));
            }
        }
        let client = inner.voice_client()?;
        let status = client.status().await?;
        let live_there = status
            .parts
            .iter()
            .any(|part| part.kind == PartKind::Live && part.there);
        if !status.ready || !live_there {
            return Err(CoreError::Voice(Failure::Off.into()));
        }
        // One that waits for a line that will not come back gives way.
        let held: Vec<_> = lock(&inner.calls.live)
            .values()
            .filter(|call| call.person == caller.person)
            .map(|call| (call.on_hold, call.orders.clone()))
            .collect();
        for (on_hold, orders) in held {
            if !on_hold {
                return Err(CoreError::Invalid("you are on another call"));
            }
            let _ = orders.send(Order::Control(CallControl::HangUp)).await;
        }
        let (microphone, listening) = client.listen(caller.language).await?;
        let id = CallId::random();
        // A meeting keeps its own record.
        if meeting.is_none() {
            inner
                .store
                .start_call(CallStart {
                    id: id.clone(),
                    conversation_id: conversation_id.clone(),
                    agent_id: agent_id.clone(),
                    by: caller.by.clone(),
                    at: now(),
                })
                .await?;
        }
        let (orders, ordered) = mpsc::channel(WAITING);
        let (news, told) = mpsc::channel(WAITING);
        lock(&inner.calls.live).insert(
            id.clone(),
            Live {
                person: caller.person.clone(),
                holder: caller.holder.clone(),
                conversation_id: conversation_id.clone(),
                agent_id: agent_id.clone(),
                meeting: meeting.is_some(),
                orders,
                microphone,
                on_hold: false,
                interrupted: None,
            },
        );
        let warm = meeting.is_none();
        let session = session::Session::new(
            Arc::clone(inner),
            id.clone(),
            conversation_id.clone(),
            agent_id,
            meeting,
            caller.clone(),
            news,
        );
        inner.spawn(session.run(ordered, listening));
        // So that the first answer does not wait for the tool to start.
        if warm && let Err(error) = self.warm(conversation_id, "", caller.person).await {
            log("could not start the bot of a call ahead", &error);
        }
        Ok((id, told))
    }

    /// The line of a call came back. A call whose news are let go of waits for this.
    ///
    /// # Errors
    ///
    /// Fails when the call ended meanwhile, or is of another browser.
    pub async fn return_to_call(
        &self,
        id: &CallId,
        holder: &BrowserId,
    ) -> Result<mpsc::Receiver<CallNews>, CoreError> {
        let orders = self.inner.calls.orders(id, holder)?;
        let (news, told) = mpsc::channel(WAITING);
        orders
            .send(Order::Back(news))
            .await
            .map_err(|_| CoreError::Invalid("there is no such call"))?;
        Ok(told)
    }

    /// # Errors
    ///
    /// Fails when there is no such call in that browser.
    pub async fn control_call(
        &self,
        id: &CallId,
        holder: &BrowserId,
        control: CallControl,
    ) -> Result<(), CoreError> {
        let orders = self.inner.calls.orders(id, holder)?;
        // Failing means it has just ended.
        let _ = orders.send(Order::Control(control)).await;
        Ok(())
    }

    /// What the microphone of a call takes, as 16-bit samples at [`anarchy_voice::HEARD_RATE`].
    /// It is heard and forgotten.
    pub fn hear_in_call(&self, id: &CallId, frame: Vec<u8>) {
        self.inner.calls.feed(id, frame);
    }
}

impl Inner {
    /// Tells the screens the calls of a conversation.
    async fn tell_calls(&self, conversation_id: ConversationId) {
        match self.store.calls(conversation_id.clone()).await {
            Ok(calls) => self.tell(crate::Event::Calls {
                conversation_id,
                calls,
            }),
            Err(error) => log("could not read the calls", &error),
        }
    }
}

/// What became of an answer given by voice outside a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Spoken {
    Allowed,
    Refused,
    /// A yes to what only a touch may allow.
    NeedsTouch,
    /// Neither a yes nor a no: nothing was done.
    Unsure,
}

impl Core {
    /// Answers a request with what was said, by the rule of the yes of a call: a yes or a no and
    /// nothing besides, and a yes only for what reads or looks.
    ///
    /// # Errors
    ///
    /// Fails as answering by a touch does.
    pub async fn answer_said(
        &self,
        id: ApprovalId,
        said: &str,
        language: Language,
        by: Option<PersonId>,
    ) -> Result<Spoken, CoreError> {
        let (answer, spoken) = if consent::is_no(said, language) {
            (Answer::Refuse, Spoken::Refused)
        } else if !consent::is_yes(said, language) {
            return Ok(Spoken::Unsure);
        } else if !self.inner.calls.speakable(&id) {
            return Ok(Spoken::NeedsTouch);
        } else {
            (Answer::Once, Spoken::Allowed)
        };
        self.answer_by(id, answer, by).await?;
        Ok(spoken)
    }
}
