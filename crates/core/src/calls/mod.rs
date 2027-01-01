//! A live call with one bot: what is said both ways over the voice program, on top of a
//! conversation whose turns are the usual ones.

mod beside;
mod consent;
mod record;
mod recording;
mod ring;
mod session;
mod speaker;
mod split;
mod tape;

use std::{
    collections::{HashMap, HashSet},
    sync::{self, Arc, MutexGuard, PoisonError},
    time::Duration,
};

pub(crate) use beside::{Aside, Beside};
pub(crate) use recording::recover as recover_recordings;

use anarchy_engine::{OfferedTool, ToolCall};
use anarchy_store::{
    AgentId, Answer, ApprovalId, BrowserId, CallId, CallStart, ConversationId, May, MessageId,
    Named, PersonId, StoreError,
};
use anarchy_voice::{Failure, Language, Microphone, PartKind};
use serde::Serialize;
use tokio::sync::mpsc;

use crate::{Core, CoreError, Inner, log, now, voice::pause_of};

/// News and commands that may wait, each way.
const WAITING: usize = 256;

/// The tool by which a bot ends the call it is on.
pub(crate) const END_CALL: &str = "call_end";

/// Offered to every bot where there is a voice, on a call or not, so that a session never restarts
/// over it.
pub(crate) fn end_call_tool() -> OfferedTool {
    OfferedTool::new(
        END_CALL,
        "Ends the live call, once your answer has been heard. Only when the person on the call \
         clearly says goodbye or asks you to hang up. A goodbye they want passed on to somebody \
         else, or one they only talk about, is not that.",
        &[],
        &[],
    )
}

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
    /// How long a bot rings for the person.
    pub ring_for: Duration,
}

impl Default for CallTimes {
    fn default() -> Self {
        Self {
            ask_after: Duration::from_secs(4 * 60),
            end_after: Duration::from_secs(5 * 60),
            longest: Duration::from_secs(2 * 60 * 60),
            warn_before: Duration::from_secs(5 * 60),
            wait_for_line: Duration::from_secs(2 * 60),
            ring_for: Duration::from_secs(30),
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

/// A bot brought into a call of another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CallGuest {
    pub agent_id: AgentId,
    /// How long into the call it was brought in, in milliseconds.
    pub heard_from: u64,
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
    /// The call is being recorded, for this long so far, in milliseconds; or no longer is.
    Recording(Option<u64>),
    /// It could not be recorded, or what was could not be kept.
    NotRecorded,
    /// The bot used its browser: there is a page to look at.
    Site,
    /// Who was brought into the call, and who speaks now.
    Cast {
        speaker: AgentId,
        guests: Vec<CallGuest>,
    },
    /// The call went on to another line, and this one is closed.
    Moved,
    Ended(CallEnd),
}

/// The calls of a person, as every tab of theirs sees them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Phone {
    /// A bot calls and nobody took it yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ringing: Option<Ringing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ongoing: Option<Ongoing>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ringing {
    pub id: CallId,
    pub agent_id: AgentId,
    pub conversation_id: ConversationId,
}

/// The call a person is on, in whatever device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ongoing {
    pub id: CallId,
    pub agent_id: AgentId,
    pub conversation_id: ConversationId,
    /// When it began.
    pub since: i64,
    /// The device it is on is a phone.
    pub phone: bool,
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
    /// The person asks to record, or to stop.
    Record(bool),
    /// The person holds to speak, or lets go.
    Hold(bool),
    /// Takes a bot that was brought in out of the call.
    Dismiss(AgentId),
}

pub(crate) enum Order {
    Control(CallControl),
    /// The line came back.
    Back(mpsc::Sender<CallNews>),
    /// Another device takes the call: this is its line.
    Take(mpsc::Sender<CallNews>),
    /// What is to be said at the next silences.
    Say(Vec<String>),
    /// Of what the call left to be done beside the talk.
    Beside(Aside),
    /// The bot used its browser.
    Site,
    /// Brings another bot in.
    Invite(AgentId),
}

struct Live {
    person: PersonId,
    holder: BrowserId,
    /// The tab whose microphone is heard: no other, even of the same browser.
    tab: u64,
    phone: bool,
    since: i64,
    conversation_id: ConversationId,
    agent_id: AgentId,
    /// Of a meeting, where any bot of it speaks.
    meeting: bool,
    /// Those brought in, besides the bot called.
    guests: Vec<AgentId>,
    orders: mpsc::Sender<Order>,
    microphone: Microphone,
    on_hold: bool,
    /// The last sentence heard of an answer that was spoken over, not yet told to the bot.
    interrupted: Option<String>,
    /// The JPEG of what the person shows now: kept in memory alone, and only while they show it.
    shown: Option<Arc<[u8]>>,
    /// The person spoke and the answer to it has not looked yet.
    unseen: bool,
    /// The bot said goodbye: the call ends once that is heard.
    leaving: bool,
    /// Where what the microphone takes goes too, while the call is recorded.
    tape: Option<Arc<tape::Tape>>,
}

impl Inner {
    /// Ends the calls picked by who is on them and with which bot.
    pub(crate) async fn hang_up(&self, picked: impl Fn(&PersonId, &AgentId) -> bool) {
        for orders in self.calls.lines(picked) {
            // Failing means it has just ended.
            let _ = orders.send(Order::Control(CallControl::HangUp)).await;
        }
    }
}

/// The calls going on.
#[derive(Default)]
pub(crate) struct Calls {
    live: sync::Mutex<HashMap<CallId, Live>>,
    /// The requests that a spoken yes may answer.
    speakable: sync::Mutex<HashSet<ApprovalId>>,
    /// The messages being written beside a talk, which are not part of it.
    aside: sync::Mutex<HashSet<MessageId>>,
    ringing: sync::Mutex<HashMap<PersonId, ring::Ring>>,
}

impl std::fmt::Debug for Calls {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Calls")
    }
}

/// The call in which this bot is heard in this conversation: in a meeting, every bot of it is.
fn heard_by<'a>(
    live: &'a mut HashMap<CallId, Live>,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> Option<&'a mut Live> {
    live.values_mut().find(|call| {
        call.conversation_id == *conversation_id
            && (call.meeting || call.agent_id == *agent_id || call.guests.contains(agent_id))
    })
}

fn lock<T>(mutex: &sync::Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing done under these locks can panic.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Calls {
    /// Whether any call is going on or ringing.
    pub(crate) fn going(&self) -> bool {
        !lock(&self.live).is_empty() || !lock(&self.ringing).is_empty()
    }

    /// Whether this bot is alone on a call in this conversation, so that what it asks for does
    /// not hold the talk.
    pub(crate) fn talks(&self, conversation_id: &ConversationId, agent_id: &AgentId) -> bool {
        self.with_bot(conversation_id, agent_id).is_some()
    }

    /// The orders of the call of one bot, not of a meeting.
    fn with_bot(
        &self,
        conversation_id: &ConversationId,
        agent_id: &AgentId,
    ) -> Option<mpsc::Sender<Order>> {
        lock(&self.live)
            .values()
            .find(|call| {
                !call.meeting
                    && call.conversation_id == *conversation_id
                    && call.agent_id == *agent_id
            })
            .map(|call| call.orders.clone())
    }

    /// Whether the person is on a call, or one rings for them.
    fn taken(&self, person: &PersonId) -> bool {
        lock(&self.ringing).contains_key(person)
            || lock(&self.live).values().any(|call| call.person == *person)
    }

    /// Rings for the person, unless something rings already: then what was to ring is given back.
    fn begin_ring(&self, person: &PersonId, ring: ring::Ring) -> Option<ring::Ring> {
        let mut ringing = lock(&self.ringing);
        if ringing.contains_key(person) {
            return Some(ring);
        }
        ringing.insert(person.clone(), ring);
        None
    }

    fn phone(&self, person: &PersonId) -> Phone {
        let ringing = lock(&self.ringing).get(person).map(|ring| Ringing {
            id: ring.id.clone(),
            agent_id: ring.agent_id.clone(),
            conversation_id: ring.conversation_id.clone(),
        });
        let ongoing = lock(&self.live)
            .iter()
            .find(|(_, call)| call.person == *person)
            .map(|(id, call)| Ongoing {
                id: id.clone(),
                agent_id: call.agent_id.clone(),
                conversation_id: call.conversation_id.clone(),
                since: call.since,
                phone: call.phone,
            });
        Phone { ringing, ongoing }
    }

    /// The message of an answer written beside a talk, so that the call does not say it.
    pub(crate) fn write_aside(&self, message_id: MessageId) {
        lock(&self.aside).insert(message_id);
    }

    fn is_aside(&self, message_id: &MessageId) -> bool {
        lock(&self.aside).contains(message_id)
    }

    /// Nothing more is written in it.
    fn closed(&self, message_id: &MessageId) {
        lock(&self.aside).remove(message_id);
    }

    /// Whether this bot is heard on a call of this conversation now.
    pub(crate) fn on_call(&self, conversation_id: &ConversationId, agent_id: &AgentId) -> bool {
        heard_by(&mut lock(&self.live), conversation_id, agent_id).is_some()
    }

    /// What a turn of the bot in a call is told besides, at the end of what it is asked.
    pub(crate) fn note(
        &self,
        conversation_id: &ConversationId,
        agent_id: &AgentId,
    ) -> Option<String> {
        let mut live = lock(&self.live);
        let call = heard_by(&mut live, conversation_id, agent_id)?;
        let mut note =
            "\n\nThe person is on a live call with you and hears your answer. Answer in \
            a few short sentences, made to be heard. Leave lists, tables, code and addresses for \
            the end: what comes from the first of them on is shown on the screen, not read."
                .to_owned();
        // Who leads a meeting is the only one who ends it.
        if call.agent_id == *agent_id {
            note.push_str(
                " If the person says goodbye or asks to hang up, say a short goodbye and use \
                 call_end in the same answer.",
            );
        }
        if let Some(heard) = call.interrupted.take() {
            note.push_str(" The person spoke over your last answer, having heard it up to: \"");
            note.push_str(&heard);
            note.push('"');
        }
        Some(note)
    }

    /// Marks the call this bot is heard in to end once its answer is, or says why it cannot.
    pub(crate) fn goodbye(
        &self,
        conversation_id: &ConversationId,
        agent_id: &AgentId,
    ) -> Result<(), &'static str> {
        let mut live = lock(&self.live);
        let call = heard_by(&mut live, conversation_id, agent_id)
            .ok_or("The person is not on a call with you.")?;
        if call.agent_id != *agent_id {
            return Err("Only who leads the meeting ends it.");
        }
        call.leaving = true;
        Ok(())
    }

    fn leaving(&self, id: &CallId) -> bool {
        lock(&self.live).get(id).is_some_and(|call| call.leaving)
    }

    /// The person spoke: the call goes on.
    fn stay(&self, id: &CallId) {
        if let Some(call) = lock(&self.live).get_mut(id) {
            call.leaving = false;
        }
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

    /// The lines of the calls picked by who is on them and with which bot.
    fn lines(&self, picked: impl Fn(&PersonId, &AgentId) -> bool) -> Vec<mpsc::Sender<Order>> {
        lock(&self.live)
            .values()
            .filter(|call| picked(&call.person, &call.agent_id))
            .map(|call| call.orders.clone())
            .collect()
    }

    fn show(&self, id: &CallId, tab: u64, picture: Option<Arc<[u8]>>) {
        if let Some(call) = lock(&self.live).get_mut(id)
            && call.tab == tab
        {
            call.shown = picture;
        }
    }

    /// The person of the call said something: its answer sees what they show.
    fn spoke(&self, id: &CallId) {
        if let Some(call) = lock(&self.live).get_mut(id) {
            call.unseen = true;
        }
    }

    /// What this answer of the bot is to see. In a meeting every bot that answers sees it.
    pub(crate) fn picture(
        &self,
        conversation_id: &ConversationId,
        agent_id: &AgentId,
    ) -> Option<Arc<[u8]>> {
        let mut live = lock(&self.live);
        let call = heard_by(&mut live, conversation_id, agent_id)?;
        if !call.unseen {
            return None;
        }
        call.unseen = call.meeting;
        call.shown.clone()
    }

    fn cast(&self, id: &CallId, guests: Vec<AgentId>) {
        if let Some(call) = lock(&self.live).get_mut(id) {
            call.guests = guests;
        }
    }

    fn hold(&self, id: &CallId, on_hold: bool) {
        if let Some(call) = lock(&self.live).get_mut(id) {
            call.on_hold = on_hold;
        }
    }

    /// What a microphone takes is heard and forgotten, unless the call is recorded. Only that of
    /// the tab of the call is.
    fn feed(&self, id: &CallId, tab: Option<u64>, frame: Vec<u8>) {
        if let Some(call) = lock(&self.live).get(id)
            && tab.is_none_or(|tab| tab == call.tab)
        {
            if let Some(tape) = &call.tape {
                tape.heard(&frame);
            }
            call.microphone.feed(frame);
        }
    }

    fn tape(&self, id: &CallId, tape: Option<Arc<tape::Tape>>) {
        if let Some(call) = lock(&self.live).get_mut(id) {
            call.tape = tape;
        }
    }

    /// The bot heard in a call of this conversation used its browser.
    pub(crate) fn browsed(&self, conversation_id: &ConversationId, agent_id: &AgentId) {
        if let Some(call) = heard_by(&mut lock(&self.live), conversation_id, agent_id) {
            // A call too busy to be told is told by the next use.
            let _ = call.orders.try_send(Order::Site);
        }
    }

    /// Lets go of every call, which stops it where it is.
    pub(crate) fn close(&self) {
        lock(&self.live).clear();
    }

    /// Gives the person whose call ended.
    fn remove(&self, id: &CallId) -> Option<PersonId> {
        lock(&self.live).remove(id).map(|call| call.person)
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
    /// The tab of it that has the microphone.
    pub tab: u64,
    pub phone: bool,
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
        if inner.pause.on() {
            return Err(CoreError::Paused);
        }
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
        if meeting.is_some() {
            let bot = vec![Named::Agent(agent_id.clone())];
            if self.may(&caller.person, bot).await?.first() == Some(&May::Nothing) {
                return Err(StoreError::NotFound("agent").into());
            }
        } else {
            self.reach_bot(&caller.person, &agent_id).await?;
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
        let own = inner.voice_of_person(&caller.person).await;
        let (microphone, listening) = client.listen(caller.language, pause_of(own.wait)).await?;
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
                tab: caller.tab,
                phone: caller.phone,
                since: now(),
                conversation_id: conversation_id.clone(),
                agent_id: agent_id.clone(),
                meeting: meeting.is_some(),
                guests: Vec::new(),
                leaving: false,
                orders,
                microphone,
                on_hold: false,
                interrupted: None,
                shown: None,
                unseen: false,
                tape: None,
            },
        );
        inner.tell_phone(&caller.person);
        let warm = meeting.is_none();
        let session = session::Session::new(
            Arc::clone(inner),
            id.clone(),
            conversation_id.clone(),
            agent_id,
            meeting,
            (caller.clone(), own.speed),
            news,
        );
        inner.spawn(session.run(ordered, listening));
        // So that the first answer does not wait for the tool to start.
        if warm && let Err(error) = self.warm(conversation_id, "", caller.person).await {
            log("could not start the bot of a call ahead", &error);
        }
        Ok((id, told))
    }

    /// Brings another bot into a call with one bot. It hears from then on, and nothing before.
    ///
    /// # Errors
    ///
    /// Fails when there is no such call, it is a meeting, or the person does not use that bot or
    /// it is paused or retired.
    pub async fn invite_to_call(
        &self,
        id: &CallId,
        holder: &BrowserId,
        person: &PersonId,
        agent_id: AgentId,
    ) -> Result<(), CoreError> {
        let orders = self.inner.calls.orders(id, holder)?;
        self.reach_bot(person, &agent_id).await?;
        orders
            .send(Order::Invite(agent_id))
            .await
            .map_err(|_| CoreError::Invalid("there is no such call"))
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
        tab: u64,
    ) -> Result<mpsc::Receiver<CallNews>, CoreError> {
        let orders = self.inner.calls.orders(id, holder)?;
        if let Some(call) = lock(&self.inner.calls.live).get_mut(id) {
            call.tab = tab;
            // The page shows it anew, when it still does.
            call.shown = None;
        }
        let (news, told) = mpsc::channel(WAITING);
        orders
            .send(Order::Back(news))
            .await
            .map_err(|_| CoreError::Invalid("there is no such call"))?;
        Ok(told)
    }

    /// Takes the call of the person to another device. The line it had is closed here, whatever
    /// its page does, and from then on only this one is heard. Of two that ask at once, the last
    /// stays with it.
    ///
    /// # Errors
    ///
    /// Fails when the person is on no such call.
    pub fn take_call(
        &self,
        id: &CallId,
        caller: Caller,
    ) -> Result<mpsc::Receiver<CallNews>, CoreError> {
        let (news, told) = mpsc::channel(WAITING);
        {
            // Told under the lock, so that the line the session ends on is the one kept here.
            let mut live = lock(&self.inner.calls.live);
            let call = live
                .get_mut(id)
                .filter(|call| call.person == caller.person)
                .ok_or(CoreError::Invalid("there is no such call"))?;
            call.orders
                .try_send(Order::Take(news))
                .map_err(|_| CoreError::Invalid("there is no such call"))?;
            (call.holder, call.tab, call.phone) = (caller.holder, caller.tab, caller.phone);
            // What the other device showed ends with its line.
            call.shown = None;
        }
        self.inner.tell_phone(&caller.person);
        Ok(told)
    }

    /// What the tabs of a person are to show of their calls.
    #[must_use]
    pub fn phone(&self, person: &PersonId) -> Phone {
        self.inner.calls.phone(person)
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

    /// What the person shows in a call, as a JPEG, in place of what they showed; an empty one
    /// ends it. It is never written anywhere.
    pub fn show_in_call(&self, id: &CallId, tab: u64, picture: &[u8]) {
        let picture = (!picture.is_empty()).then(|| Arc::from(picture));
        self.inner.calls.show(id, tab, picture);
    }

    /// What the microphone of a call takes, as 16-bit samples at [`anarchy_voice::HEARD_RATE`].
    /// It is heard and forgotten.
    pub fn hear_in_call(&self, id: &CallId, tab: u64, frame: Vec<u8>) {
        self.inner.calls.feed(id, Some(tab), frame);
    }
}

impl Inner {
    /// Tells the tabs of a person how their calls stand.
    pub(crate) fn tell_phone(&self, person: &PersonId) {
        let phone = self.calls.phone(person);
        self.tell(crate::Event::Phone {
            person: person.clone(),
            phone,
        });
    }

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
