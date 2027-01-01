//! One call from its beginning to its end. It takes what the person says, what the conversation
//! does and what the browser tells, and decides what is said, shown and done.

use std::{collections::VecDeque, sync::Arc, time::Duration};

use anarchy_store::{
    AgentId, Answer, ApprovalId, CallId, ConversationId, Meeting, MeetingState, MessageId,
    NewMessage, QueueChange, Voice,
};
use anarchy_voice::{HEARD_RATE, Heard, Language, Listening, spoken};
use tokio::{
    sync::{broadcast, mpsc},
    time::{Instant, sleep_until},
};

use super::{
    Aside, CallControl, CallEnd, CallGuest, CallNews, CallState, Caller, Order, consent,
    recording::Recording,
    speaker::{Speaker, Voiced},
    split::Splitter,
};
use crate::{ActivityState, CoreError, Event, Inner, log, now};

/// Sentences remembered, to tell how far one was heard.
const REMEMBERED: usize = 64;
/// Silence given to the hearing when the line falls, so that what was being said ends.
const SILENT_FRAMES: usize = 10;
/// How long what was held to be said waits for the last of it to be written down.
const RELEASE_WAIT: Duration = Duration::from_secs(3);

/// What a call says by itself, in the language of the person.
struct Lines {
    anybody_there: &'static str,
    ending_soon: &'static str,
    needs_a_touch: &'static str,
    may_it: &'static str,
    dropped: &'static str,
    stopped: &'static str,
    recording: &'static str,
    recorded: &'static str,
    /// What a recording is called, before the name of the bot.
    recording_of: &'static str,
}

/// The sentence of what was left to be done beside the talk, once it ended.
fn aside_line(language: Language, name: Option<&str>, failed: bool) -> String {
    match (language, name, failed) {
        (Language::Pt, None, false) => {
            "A tarefa paralela foi concluída. O resultado está na conversa.".to_owned()
        }
        (Language::Pt, None, true) => {
            "Não foi possível concluir a tarefa paralela. Veja na conversa.".to_owned()
        }
        (Language::Pt, Some(name), false) => {
            format!("{name} terminou. O resultado está na conversa.")
        }
        (Language::Pt, Some(name), true) => {
            format!("{name} não conseguiu terminar. Veja na conversa.")
        }
        (Language::Es, None, false) => {
            "Terminé lo que quedó aparte. El resultado está en la conversación.".to_owned()
        }
        (Language::Es, None, true) => {
            "No se pudo completar la tarea paralela. Revisa la conversación.".to_owned()
        }
        (Language::Es, Some(name), false) => {
            format!("{name} terminó. El resultado está en la conversación.")
        }
        (Language::Es, Some(name), true) => {
            format!("{name} no pudo terminar. Míralo en la conversación.")
        }
        (Language::En, None, false) => {
            "The side task is complete. The result is in the conversation.".to_owned()
        }
        (Language::En, None, true) => {
            "The side task could not be completed. See the conversation.".to_owned()
        }
        (Language::En, Some(name), false) => {
            format!("{name} is done. The result is in the conversation.")
        }
        (Language::En, Some(name), true) => {
            format!("{name} could not finish. Have a look at the conversation.")
        }
    }
}

fn lines(language: Language) -> Lines {
    match language {
        Language::Pt => Lines {
            anybody_there: "Você ainda está na ligação?",
            ending_soon: "Vamos encerrar esta ligação em cinco minutos.",
            needs_a_touch: "Para isso é necessário o seu toque na tela.",
            may_it: "Posso fazer? Diga sim ou toque na tela.",
            dropped: "Certo, cancelado.",
            stopped: "Certo, interrompido.",
            recording: "Gravando esta ligação.",
            recorded: "Gravação encerrada.",
            recording_of: "Ligação com",
        },
        Language::Es => Lines {
            anybody_there: "¿Sigues ahí?",
            ending_soon: "Vamos a terminar esta llamada en cinco minutos.",
            needs_a_touch: "Para eso necesito que toques la pantalla.",
            may_it: "¿Puedo hacerlo? Di que sí o toca la pantalla.",
            dropped: "De acuerdo, cancelado.",
            stopped: "De acuerdo, paré.",
            recording: "Estoy grabando esta llamada.",
            recorded: "Grabación detenida.",
            recording_of: "Llamada con",
        },
        Language::En => Lines {
            anybody_there: "Are you still there?",
            ending_soon: "We will end this call in five minutes.",
            needs_a_touch: "For that I need your touch on the screen.",
            may_it: "May I? Say yes or touch the screen.",
            dropped: "Okay, I let it go.",
            stopped: "Okay, I stopped.",
            recording: "Recording this call.",
            recorded: "Recording stopped.",
            recording_of: "Call with",
        },
    }
}

/// A request waiting for the person.
struct Asked {
    id: ApprovalId,
    /// Its card was seen on the screen.
    shown: bool,
}

/// How long after the last thing heard of the person the next speaker of a meeting still waits
/// for them to finish.
const TALKING: Duration = Duration::from_secs(6);

/// A bot brought into the call.
struct Guest {
    id: AgentId,
    name: String,
    heard_from: u64,
    /// The first thing said since it came in: it is told nothing before it.
    since: Option<MessageId>,
}

/// The meeting a call is, when it is of a group.
struct Sitting {
    meeting: Meeting,
    /// What was last asked of the next speaker: to wait.
    held: bool,
    /// The meeting ended: the call ends once what closes it is heard.
    over: bool,
}

impl Sitting {
    fn seats(&self, agent_id: &AgentId) -> bool {
        self.meeting
            .bots
            .iter()
            .any(|bot| bot.agent_id == *agent_id)
    }
}

pub(super) struct Session {
    inner: Arc<Inner>,
    id: CallId,
    conversation_id: ConversationId,
    /// The bot of the call, or the one speaking in its meeting.
    agent_id: AgentId,
    /// The bot called, or who leads the meeting: a recording goes by its name.
    called: AgentId,
    guests: Vec<Guest>,
    host_name: String,
    /// Who was to say each sentence given and not yet begun, for a recording.
    said_by: VecDeque<String>,
    /// The name of the bot speaking and of the person, as a recording writes them.
    names: (String, String),
    recording: Option<Recording>,
    /// What was written down of what the person holds to say.
    held: Option<Vec<String>>,
    /// Since they let go, while the last of it is being written down.
    releasing: Option<Instant>,
    /// The bot used its browser in this call.
    sited: bool,
    sitting: Option<Sitting>,
    caller: Caller,
    events: broadcast::Receiver<Event>,
    /// Absent while the line is down.
    news: Option<mpsc::Sender<CallNews>>,
    told: Option<CallState>,
    speaker: Speaker,
    /// How fast the person has the voice speak.
    speed: u16,
    /// What was last asked in this call, which "never mind" takes back.
    last_asked: Option<MessageId>,
    /// That of the bot speaking.
    voice: Voice,
    /// Sentences given to be said and not yet made into sound.
    queued: usize,
    /// The browser still has sound to play.
    sounding: bool,
    number: u32,
    sentences: VecDeque<(u32, String, String)>,
    heard: u32,
    /// The open message being said.
    answer: Option<MessageId>,
    splitter: Splitter,
    /// The rest of this answer is not to be said.
    hushed: bool,
    /// The person said something that nothing answers yet.
    awaiting: bool,
    working: bool,
    /// Since when something of what the person is saying was heard.
    talking: Option<Instant>,
    /// What goes on beside the talk, and what is to be said of what ended.
    beside: usize,
    to_say: VecDeque<String>,
    asked: Option<Asked>,
    quiet_since: Instant,
    /// Since when the bot asks whether anybody is there.
    asking: Option<Instant>,
    began: Instant,
    warned: bool,
    fallen: Option<Instant>,
    /// The goodbye was answered: the call ends once it is heard.
    leaving: bool,
}

impl Session {
    pub(super) fn new(
        inner: Arc<Inner>,
        id: CallId,
        conversation_id: ConversationId,
        agent_id: AgentId,
        meeting: Option<Meeting>,
        (caller, speed): (Caller, u16),
        news: mpsc::Sender<CallNews>,
    ) -> Self {
        let speaker = speaker_of(&inner, caller.language, speed);
        Self {
            events: inner.events.subscribe(),
            inner,
            id,
            conversation_id,
            called: agent_id.clone(),
            guests: Vec::new(),
            host_name: String::new(),
            said_by: VecDeque::new(),
            agent_id,
            names: Default::default(),
            recording: None,
            held: None,
            releasing: None,
            sited: false,
            sitting: meeting.map(|meeting| Sitting {
                meeting,
                held: false,
                over: false,
            }),
            caller,
            news: Some(news),
            told: None,
            speaker,
            speed,
            last_asked: None,
            voice: Voice::default(),
            queued: 0,
            sounding: false,
            number: 0,
            sentences: VecDeque::new(),
            heard: 0,
            answer: None,
            splitter: Splitter::default(),
            hushed: false,
            awaiting: false,
            working: false,
            talking: None,
            beside: 0,
            to_say: VecDeque::new(),
            asked: None,
            quiet_since: Instant::now(),
            asking: None,
            began: Instant::now(),
            warned: false,
            fallen: None,
            leaving: false,
        }
    }

    pub(super) async fn run(mut self, mut orders: mpsc::Receiver<Order>, mut listening: Listening) {
        self.tell(CallNews::State(CallState::Calling)).await;
        self.take_voice().await;
        // After the events are followed, so that the first word of it is not missed.
        self.join_meeting(true).await;
        let end = loop {
            let state = self.state();
            if self.told != Some(state) {
                self.told = Some(state);
                self.tell(CallNews::State(state)).await;
            }
            let busy = self.busy();
            let deadline = self.deadline();
            tokio::select! {
                order = orders.recv() => match order {
                    Some(order) => if let Some(end) = self.obey(order).await {
                        break end;
                    },
                    // The server is closing: the call stays open, for the next start to end.
                    None => return,
                },
                heard = listening.next() => match heard {
                    Some(Ok(heard)) => self.hear(heard).await,
                    Some(Err(error)) => {
                        log("the hearing of a call stopped", &error);
                        break CallEnd::Gone;
                    }
                    None => break CallEnd::Gone,
                },
                event = self.events.recv() => match event {
                    Ok(event) => if let Some(end) = self.see(event).await {
                        break end;
                    },
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => break CallEnd::Gone,
                },
                Some(voiced) = self.speaker.voiced.recv() => self.voiced(voiced).await,
                () = dropped(self.news.clone()) => self.fall(),
                () = sleep_until(deadline) => if let Some(end) = self.time_passed() {
                    break end;
                },
            }
            if self
                .releasing
                .is_some_and(|since| since.elapsed() >= RELEASE_WAIT)
            {
                self.send_held().await;
            }
            self.write_recording().await;
            // Quiet is counted from when the bot last did something.
            if busy || self.busy() {
                self.quiet_since = Instant::now();
            }
            self.pace().await;
            self.say_at_silence();
            let said_goodbye = self.leaving && self.queued == 0 && !self.sounding;
            if said_goodbye
                || self.sitting.as_ref().is_some_and(|sitting| sitting.over) && !self.busy()
            {
                break CallEnd::HungUp;
            }
        };
        self.finish(end).await;
    }

    async fn join_meeting(&self, heard: bool) {
        let Some(sitting) = &self.sitting else {
            return;
        };
        if let Err(error) = self.inner.voice_meeting(&sitting.meeting, heard).await {
            log("could not take the meeting of a call", &error);
        }
    }

    /// Has the next speaker of a meeting wait while the one before is heard, the person is
    /// speaking or the line is down.
    async fn pace(&mut self) {
        let sounding = self.answer.is_some() || self.sounding || self.queued > 0;
        let down = self.fallen.is_some();
        let Some(sitting) = &mut self.sitting else {
            return;
        };
        let held = sounding || down || self.talking.is_some();
        if held == sitting.held {
            return;
        }
        sitting.held = held;
        if let Err(error) = self.inner.hold_meeting(&self.conversation_id, held).await {
            log("could not hold a meeting", &error);
        }
    }

    fn busy(&self) -> bool {
        self.working || self.awaiting || self.sounding || self.queued > 0
    }

    /// Says one thing that waited for a silence: nobody speaking, nothing being answered and no
    /// question open.
    fn say_at_silence(&mut self) {
        if self.busy() || self.talking.is_some() || self.asked.is_some() || self.asking.is_some() {
            return;
        }
        if self.news.is_some()
            && let Some(sentence) = self.to_say.pop_front()
        {
            self.say(sentence);
        }
    }

    fn state(&self) -> CallState {
        if self.news.is_none() {
            CallState::OnHold
        } else if self.asking.is_some() {
            CallState::Asking
        } else if self.sounding || self.queued > 0 {
            CallState::Speaking
        } else if self.awaiting || self.working {
            CallState::Thinking
        } else {
            CallState::Listening
        }
    }

    fn deadline(&self) -> Instant {
        let times = self.inner.call_times;
        let longest = match self.warned {
            true => times.longest,
            false => times.longest.saturating_sub(times.warn_before),
        };
        let longest = self.began + longest;
        let other = if let Some(fallen) = self.fallen {
            fallen + times.wait_for_line
        } else if let Some(asking) = self.asking {
            asking + times.end_after.saturating_sub(times.ask_after)
        } else if self.busy() || self.beside > 0 {
            longest
        } else {
            self.quiet_since + times.ask_after
        };
        let waits = [
            self.talking.map(|since| since + TALKING),
            self.releasing.map(|since| since + RELEASE_WAIT),
            self.recording.as_ref().map(Recording::due),
        ];
        waits
            .into_iter()
            .flatten()
            .fold(other.min(longest), Instant::min)
    }

    fn time_passed(&mut self) -> Option<CallEnd> {
        let times = self.inner.call_times;
        let passed = |since: Instant, long: Duration| since.elapsed() >= long;
        if self.talking.is_some_and(|since| passed(since, TALKING)) {
            self.talking = None;
        }
        if passed(self.began, times.longest) {
            return Some(CallEnd::TooLong);
        }
        if let Some(fallen) = self.fallen {
            if passed(fallen, times.wait_for_line) {
                return Some(CallEnd::Lost);
            }
        } else if let Some(asking) = self.asking {
            if passed(asking, times.end_after.saturating_sub(times.ask_after)) {
                return Some(CallEnd::Silence);
            }
        } else if !self.busy() && self.beside == 0 && passed(self.quiet_since, times.ask_after) {
            self.asking = Some(Instant::now());
            self.say(lines(self.caller.language).anybody_there.to_owned());
        }
        if !self.warned && passed(self.began, times.longest.saturating_sub(times.warn_before)) {
            self.warned = true;
            let minutes = times.warn_before.as_secs() / 60;
            if let Some(news) = &self.news {
                let _ = news.try_send(CallNews::EndingSoon { minutes });
            }
            self.say(lines(self.caller.language).ending_soon.to_owned());
        }
        None
    }

    async fn tell(&self, news: CallNews) {
        let Some(to) = &self.news else {
            return;
        };
        // Who is too slow loses its own sound, and nothing else waits for it.
        if matches!(news, CallNews::Sound(_)) {
            let _ = to.try_send(news);
        } else {
            let _ = to.send(news).await;
        }
    }

    /// Takes the voice of the bot that is to speak, as it is chosen now.
    async fn take_voice(&mut self) {
        match self.inner.store.agent(self.agent_id.clone()).await {
            Ok(agent) => {
                self.voice = agent.profile.voice;
                self.names.0 = agent.profile.name.clone();
                if self.agent_id == self.called {
                    self.host_name = agent.profile.name;
                }
            }
            Err(error) => log("could not read the voice of a bot", &error),
        }
    }

    fn say(&mut self, sentence: String) {
        let said = (sentence, self.voice);
        if self.news.is_some() && self.speaker.sentences.try_send(said).is_ok() {
            self.queued += 1;
            self.said_by.push_back(self.names.0.clone());
        }
    }

    async fn voiced(&mut self, voiced: Voiced) {
        match voiced {
            Voiced::Begins(text) => {
                self.number += 1;
                if self.sentences.len() == REMEMBERED {
                    self.sentences.pop_front();
                }
                let name = self.said_by.pop_front().unwrap_or_default();
                self.sentences.push_back((self.number, text.clone(), name));
                let number = self.number;
                self.tell(CallNews::Sentence { number, text }).await;
            }
            Voiced::Sound(sound) => {
                self.sounding = true;
                if let Some(recording) = &self.recording {
                    recording.tape().said(&sound);
                }
                self.tell(CallNews::Sound(sound)).await;
            }
            Voiced::Ends => self.queued = self.queued.saturating_sub(1),
        }
    }

    /// Drops what was being said and was about to be.
    fn hush(&mut self) {
        self.speaker = speaker_of(&self.inner, self.caller.language, self.speed);
        self.queued = 0;
        self.said_by.clear();
        self.sounding = false;
        self.hushed = true;
        if let Some(recording) = &self.recording {
            recording.tape().hush();
        }
    }

    /// The person spoke over the bot.
    async fn interrupt(&mut self) {
        self.hush();
        self.tell(CallNews::Hush).await;
        let heard = self
            .sentences
            .iter()
            .find(|(number, ..)| *number == self.heard)
            .map(|(_, text, _)| text.clone());
        self.inner.calls.interrupted(&self.id, heard);
        // One that waits for a yes has nothing to stop: stopping it would drop what it asked.
        if self.working && self.asked.is_none() {
            let (conversation, agent) = (self.conversation_id.clone(), self.agent_id.clone());
            // Speaking over it stops what it says, not what it left to be done beside.
            let stopped = match self.sitting {
                Some(_) => self.inner.stop_agent(conversation, agent).await,
                None => self.inner.stop_talk(conversation, agent).await,
            };
            if let Err(error) = stopped {
                log("could not stop an answer spoken over", &error);
            }
        }
    }

    async fn hear(&mut self, heard: Heard) {
        // Whatever is said before it hangs up keeps the call.
        self.leaving = false;
        self.inner.calls.stay(&self.id);
        self.asking = None;
        self.quiet_since = Instant::now();
        self.talking = (!matches!(heard, Heard::Said(_) | Heard::Released(_))).then(Instant::now);
        match heard {
            Heard::Speech => {
                if self.sounding || self.queued > 0 {
                    self.interrupt().await;
                }
            }
            Heard::Partial(text) => {
                let text = self.with_held(&text);
                self.tell(CallNews::Heard { text, done: false }).await;
            }
            // What is said while held waits for the person to let go.
            Heard::Said(text) if self.held.is_some() => {
                let text = self.keep_held(text);
                self.tell(CallNews::Heard { text, done: false }).await;
            }
            Heard::Released(text) if self.held.is_some() => {
                let text = self.keep_held(text);
                // Unless they hold again already, and it all goes with what comes.
                if self.releasing.is_some() {
                    self.send_held().await;
                } else {
                    self.tell(CallNews::Heard { text, done: false }).await;
                }
            }
            Heard::Said(text) | Heard::Released(text) => self.said_by_person(text).await,
        }
    }

    async fn said_by_person(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        let said = CallNews::Heard {
            text: text.clone(),
            done: true,
        };
        self.tell(said).await;
        if let Some(recording) = &mut self.recording {
            recording.line(&self.names.1, &text).await;
        }
        self.take_in(text).await;
    }

    /// What was held so far, and then `more`.
    fn with_held(&self, more: &str) -> String {
        let held = self.held.iter().flatten().map(String::as_str);
        let all: Vec<&str> = held.chain([more]).filter(|one| !one.is_empty()).collect();
        all.join(" ")
    }

    fn keep_held(&mut self, text: String) -> String {
        if let Some(held) = &mut self.held
            && !text.is_empty()
        {
            held.push(text);
        }
        self.with_held("")
    }

    /// The person holds to speak: what the bot is saying stops, and nothing is sent until they
    /// let go.
    async fn hold(&mut self) {
        self.releasing = None;
        self.held.get_or_insert_default();
        self.asking = None;
        self.quiet_since = Instant::now();
        if self.sounding || self.queued > 0 {
            self.interrupt().await;
        }
    }

    fn release(&mut self) {
        if self.held.is_some() && self.releasing.is_none() {
            self.releasing = Some(Instant::now());
            self.inner.calls.feed(&self.id, None, Vec::new());
        }
    }

    async fn send_held(&mut self) {
        let text = self.with_held("");
        self.held = None;
        self.releasing = None;
        self.said_by_person(text).await;
    }

    async fn record(&mut self) {
        if self.recording.is_some() || self.news.is_none() {
            return;
        }
        match self.begin_recording().await {
            Ok(recording) => {
                self.inner
                    .calls
                    .tape(&self.id, Some(Arc::clone(recording.tape())));
                self.recording = Some(recording);
                self.tell(CallNews::Recording(Some(0))).await;
                self.say(lines(self.caller.language).recording.to_owned());
            }
            Err(error) => {
                log("could not record a call", &error);
                self.tell(CallNews::NotRecorded).await;
            }
        }
    }

    async fn begin_recording(&mut self) -> Result<Recording, CoreError> {
        let people = self.inner.store.person_names().await?;
        let person = people.into_iter().find(|one| one.id == self.caller.person);
        self.names.1 = person.map(|one| one.name).unwrap_or_default();
        let called = self.inner.store.agent(self.called.clone()).await?;
        let of = lines(self.caller.language).recording_of;
        let name = format!("{of} {}.wav", called.profile.name);
        let (conversation, agent) = (self.conversation_id.clone(), self.called.clone());
        let by = self.caller.person.clone();
        Ok(Recording::begin(&self.inner, conversation, name, agent, by).await?)
    }

    /// Ends the recording and keeps it. `false` when there was none.
    async fn stop_recording(&mut self) -> bool {
        let Some(recording) = self.recording.take() else {
            return false;
        };
        self.inner.calls.tape(&self.id, None);
        self.tell(CallNews::Recording(None)).await;
        if let Err(error) = recording.keep(&self.inner).await {
            log("could not keep the recording of a call", &error);
            self.tell(CallNews::NotRecorded).await;
        }
        true
    }

    async fn write_recording(&mut self) {
        let Some(recording) = &mut self.recording else {
            return;
        };
        // What was recorded up to here is kept.
        if let Err(error) = recording.write_due().await {
            log("could not write the recording of a call", &error);
            self.stop_recording().await;
            self.tell(CallNews::NotRecorded).await;
        }
    }

    /// What the person said: a yes to what waits for them, the word given to the next of a
    /// meeting, or something said to the bot.
    async fn take_in(&mut self, text: String) {
        if let Some(sitting) = &self.sitting
            && consent::is_pass(&text, self.caller.language)
        {
            let meeting = sitting.meeting.clone();
            self.hush();
            self.tell(CallNews::Hush).await;
            if let Err(error) = self.inner.pass_floor(&meeting).await {
                log("could not pass the floor by voice", &error);
            }
            return;
        }
        if let Some(asked) = &self.asked
            && consent::is_yes(&text, self.caller.language)
        {
            if !self.inner.calls.speakable(&asked.id) {
                self.say(lines(self.caller.language).needs_a_touch.to_owned());
                return;
            }
            let person = self.caller.person.clone();
            if asked.shown && self.inner.store.answers(person).await.unwrap_or(false) {
                let by = self.caller.by.clone();
                let answered = self
                    .inner
                    .answer_request(asked.id.clone(), Answer::Once, by);
                if let Err(error) = answered.await {
                    log("could not answer a request by voice", &error);
                }
                self.asked = None;
                return;
            }
        }
        if consent::is_drop(&text, self.caller.language) && self.take_back().await {
            return;
        }
        if self.invite_by_voice(&text).await {
            return;
        }
        let to = self.addressed(&text);
        let id = MessageId::random();
        for guest in &mut self.guests {
            guest.since.get_or_insert_with(|| id.clone());
        }
        self.last_asked = Some(id.clone());
        let message = NewMessage {
            id,
            at: now(),
            text,
            answered: None,
            by: self.caller.by.clone(),
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        self.awaiting = true;
        self.hushed = false;
        self.inner.calls.spoke(&self.id);
        // What is said lets the meeting go on.
        if let Some(sitting) = &mut self.sitting {
            sitting.held = false;
        }
        // In a call with one bot it answers, whoever else it brought into the conversation.
        let only = self.sitting.is_none().then(|| to.clone());
        let conversation = self.conversation_id.clone();
        let visitor = self.guests.iter().find(|guest| guest.id == to);
        let sent = match visitor {
            Some(guest) => {
                let since = guest.since.clone();
                let asker = self.caller.person.to_string();
                let agent = guest.id.clone();
                let visit = self
                    .inner
                    .send_visit(conversation, agent, message, since, asker);
                visit.await
            }
            None => self.inner.send_to(conversation, message, only).await,
        };
        if let Err(error) = sent {
            log("could not send what was said in a call", &error);
            self.awaiting = false;
        }
    }

    /// Who answers what was said: who is spoken to by name, or who spoke last.
    fn addressed(&self, said: &str) -> AgentId {
        if self.guests.is_empty() {
            return self.agent_id.clone();
        }
        let names: Vec<&str> = std::iter::once(self.host_name.as_str())
            .chain(self.guests.iter().map(|guest| guest.name.as_str()))
            .collect();
        match consent::named(said, &names) {
            Some(0) => self.called.clone(),
            Some(at) => self.guests[at - 1].id.clone(),
            None => self.agent_id.clone(),
        }
    }

    /// Brings in the bot that what was said asks to call. `false` when it asks for none.
    async fn invite_by_voice(&mut self, said: &str) -> bool {
        if self.sitting.is_some() {
            return false;
        }
        let team = self.inner.team_of(Some(self.caller.person.clone()));
        let Ok(team) = team.await else {
            return false;
        };
        let callable: Vec<_> = team
            .iter()
            .filter(|agent| !agent.removed && !self.speaks(&agent.id))
            .collect();
        let names: Vec<&str> = callable
            .iter()
            .map(|one| one.profile.name.as_str())
            .collect();
        let Some(at) = consent::invited(said, self.caller.language, &names) else {
            return false;
        };
        self.invite(callable[at].id.clone()).await;
        true
    }

    async fn invite(&mut self, agent_id: AgentId) {
        if self.sitting.is_some() || self.speaks(&agent_id) {
            return;
        }
        let agent = match self.inner.store.agent(agent_id.clone()).await {
            Ok(agent) => agent,
            Err(error) => {
                log("could not bring a bot into a call", &error);
                return;
            }
        };
        let heard_from = u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.guests.push(Guest {
            id: agent_id,
            name: agent.profile.name,
            heard_from,
            since: None,
        });
        self.tell_cast().await;
    }

    /// Takes a guest out, stopping what it was saying.
    async fn dismiss(&mut self, agent_id: AgentId) {
        let before = self.guests.len();
        self.guests.retain(|guest| guest.id != agent_id);
        if self.guests.len() == before {
            return;
        }
        let conversation = self.conversation_id.clone();
        if let Err(error) = self.inner.stop_agent(conversation, agent_id.clone()).await {
            log("could not stop who left a call", &error);
        }
        if self.agent_id == agent_id {
            self.hush();
            self.tell(CallNews::Hush).await;
            self.answer = None;
            self.awaiting = false;
            self.working = false;
            self.agent_id = self.called.clone();
            self.take_voice().await;
        }
        self.tell_cast().await;
    }

    async fn tell_cast(&self) {
        let guests: Vec<_> = self.guests.iter().map(|guest| guest.id.clone()).collect();
        self.inner.calls.cast(&self.id, guests);
        self.tell(CallNews::Cast {
            speaker: self.agent_id.clone(),
            guests: self
                .guests
                .iter()
                .map(|guest| CallGuest {
                    agent_id: guest.id.clone(),
                    heard_from: guest.heard_from,
                })
                .collect(),
        })
        .await;
    }

    /// Takes back what was last asked in this call: out of what waits when no bot began it,
    /// stopped as the button does when one did. `false` when there is nothing left to take back,
    /// and what was said is for the bot.
    async fn take_back(&mut self) -> bool {
        let Some(id) = self.last_asked.take() else {
            return false;
        };
        let conversation = self.conversation_id.clone();
        let person = self.caller.person.clone();
        let drop = QueueChange::Drop { id };
        let dropped = self.inner.change_queue(conversation.clone(), person, drop);
        let line = if dropped.await.is_ok() {
            lines(self.caller.language).dropped
        } else if self.working || self.awaiting {
            let agent = self.agent_id.clone();
            if let Err(error) = self.inner.stop_agent(conversation, agent).await {
                log("could not stop what was taken back", &error);
                return false;
            }
            self.hush();
            self.tell(CallNews::Hush).await;
            lines(self.caller.language).stopped
        } else {
            return false;
        };
        self.awaiting = false;
        self.say(line.to_owned());
        true
    }

    async fn obey(&mut self, order: Order) -> Option<CallEnd> {
        match order {
            Order::Control(CallControl::HangUp) => return Some(CallEnd::HungUp),
            Order::Control(CallControl::Played { sentence, done }) => {
                // What began to sound since the last time was heard, and is written down.
                if let Some(recording) = &mut self.recording {
                    let new = self.heard + 1..=sentence;
                    let heard = self.sentences.iter().filter(|(one, ..)| new.contains(one));
                    for (_, text, name) in heard {
                        recording.line(name, text).await;
                    }
                }
                self.heard = sentence;
                if done {
                    self.sounding = false;
                    self.quiet_since = Instant::now();
                }
            }
            Order::Control(CallControl::CardShown(id)) => {
                if let Some(asked) = &mut self.asked
                    && asked.id == id
                {
                    asked.shown = true;
                }
            }
            Order::Control(CallControl::Record(true)) => self.record().await,
            Order::Control(CallControl::Record(false)) => {
                if self.stop_recording().await {
                    self.say(lines(self.caller.language).recorded.to_owned());
                }
            }
            Order::Control(CallControl::Hold(true)) => self.hold().await,
            Order::Control(CallControl::Hold(false)) => self.release(),
            Order::Control(CallControl::Dismiss(agent_id)) => self.dismiss(agent_id).await,
            Order::Invite(agent_id) => self.invite(agent_id).await,
            Order::Site => {
                if !self.sited {
                    self.sited = true;
                    self.tell(CallNews::Site).await;
                }
            }
            Order::Back(news) => self.back(news).await,
            Order::Take(news) => {
                // Who does not take it in time loses it, and nothing waits for them.
                if let Some(old) = &self.news {
                    let _ = old.try_send(CallNews::Moved);
                }
                self.sounding = false;
                self.back(news).await;
            }
            Order::Say(sentences) => self.to_say.extend(sentences),
            Order::Beside(Aside::Began) => self.beside += 1,
            Order::Beside(aside) => {
                self.beside = self.beside.saturating_sub(1);
                self.quiet_since = Instant::now();
                if let Aside::Ended { name, failed } = aside {
                    let line = aside_line(self.caller.language, name.as_deref(), failed);
                    self.to_say.push_back(line);
                }
            }
        }
        None
    }

    /// Goes on in this line.
    async fn back(&mut self, news: mpsc::Sender<CallNews>) {
        self.news = Some(news);
        self.told = None;
        self.fallen = None;
        self.quiet_since = Instant::now();
        self.inner.calls.hold(&self.id, false);
        // What there is to read, which this line may not have.
        self.show(0).await;
        if let Some(recording) = &self.recording {
            self.tell(CallNews::Recording(Some(recording.elapsed())))
                .await;
        }
        if self.sited {
            self.tell(CallNews::Site).await;
        }
        if !self.guests.is_empty() {
            self.tell_cast().await;
        }
    }

    /// The line fell: the call waits for it for a while, and what was being said to it ends.
    fn fall(&mut self) {
        self.news = None;
        self.fallen = Some(Instant::now());
        self.asking = None;
        self.hush();
        self.release();
        self.inner.calls.hold(&self.id, true);
        for _ in 0..SILENT_FRAMES {
            self.inner.calls.feed(&self.id, None, silence());
        }
    }

    async fn see(&mut self, event: Event) -> Option<CallEnd> {
        match event {
            Event::Message {
                conversation_id,
                message,
            } if conversation_id == self.conversation_id
                && message.open
                && message
                    .agent_id
                    .as_ref()
                    .is_some_and(|one| self.speaks(one))
                && self.answer.as_ref() != Some(&message.id)
                && !self.inner.calls.is_aside(&message.id) =>
            {
                let changed = message.agent_id.as_ref() != Some(&self.agent_id);
                if let Some(agent_id) = message.agent_id {
                    self.agent_id = agent_id;
                }
                self.answer = Some(message.id);
                self.splitter = Splitter::default();
                self.hushed = false;
                self.awaiting = false;
                self.take_voice().await;
                if changed && !self.guests.is_empty() {
                    self.tell_cast().await;
                }
                self.take(&message.text).await;
            }
            Event::Text {
                message_id, text, ..
            } if self.answer.as_ref() == Some(&message_id) => self.take(&text).await,
            Event::Closed { message_id, .. } if self.answer.as_ref() == Some(&message_id) => {
                self.answer = None;
                if !self.hushed {
                    let shown = self.splitter.shown.len();
                    for sentence in self.splitter.end() {
                        self.say(sentence);
                    }
                    self.show(shown).await;
                }
                self.leaving = self.inner.calls.leaving(&self.id);
            }
            Event::Closed { message_id, .. } => self.inner.calls.closed(&message_id),
            Event::Approval {
                conversation_id,
                approval,
                ..
            } if conversation_id == self.conversation_id => {
                let asked = self.asked.as_ref().is_some_and(|one| one.id == approval.id);
                if approval.answer.is_some() {
                    if asked {
                        self.asked = None;
                    }
                } else if !asked {
                    let lines = lines(self.caller.language);
                    let line = match self.inner.calls.speakable(&approval.id) {
                        true => lines.may_it,
                        false => lines.needs_a_touch,
                    };
                    self.asked = Some(Asked {
                        id: approval.id,
                        shown: false,
                    });
                    self.say(line.to_owned());
                }
            }
            Event::Activities {
                conversation_id,
                activities,
                ..
            } if conversation_id == self.conversation_id => {
                let mine = || activities.iter().filter(|one| self.speaks(&one.agent_id));
                let working = mine().any(|one| {
                    matches!(
                        one.state,
                        ActivityState::Working { .. } | ActivityState::Queued { .. }
                    )
                });
                // Nothing will answer what one of these is told of.
                let ended = mine().any(|one| {
                    matches!(
                        one.state,
                        ActivityState::Limit { .. }
                            | ActivityState::Failed(_)
                            | ActivityState::Paused { .. }
                            | ActivityState::Held { .. }
                            | ActivityState::Stopped
                            | ActivityState::Done { .. }
                    )
                });
                self.working = working;
                if ended && !working {
                    self.awaiting = false;
                }
            }
            Event::Meetings {
                conversation_id,
                meetings,
            } if conversation_id == self.conversation_id => {
                if let Some(sitting) = &mut self.sitting {
                    sitting.over = meetings.iter().any(|one| {
                        one.id == sitting.meeting.id && one.state == MeetingState::Ended
                    });
                }
            }
            Event::Removed { conversation_id } if conversation_id == self.conversation_id => {
                return Some(CallEnd::Gone);
            }
            _ => {}
        }
        None
    }

    /// Whether what a bot says is said in this call.
    fn speaks(&self, agent_id: &AgentId) -> bool {
        match &self.sitting {
            Some(sitting) => sitting.seats(agent_id),
            None => {
                *agent_id == self.called || self.guests.iter().any(|guest| guest.id == *agent_id)
            }
        }
    }

    async fn take(&mut self, text: &str) {
        if self.hushed {
            return;
        }
        let shown = self.splitter.shown.len();
        for sentence in self.splitter.push(text) {
            if spoken::language_of(&sentence) == Some(Language::En) {
                let inner = Arc::clone(&self.inner);
                let text = sentence.clone();
                self.inner
                    .spawn(async move { inner.want_voice_of(&text).await });
            }
            self.say(sentence);
        }
        self.show(shown).await;
    }

    async fn show(&self, shown_before: usize) {
        if self.splitter.shown.len() != shown_before {
            self.tell(CallNews::Shown(self.splitter.shown.clone()))
                .await;
        }
    }

    fn leave(&self) {
        if let Some(person) = self.inner.calls.remove(&self.id) {
            self.inner.tell_phone(&person);
        }
    }

    async fn finish(mut self, end: CallEnd) {
        self.hush();
        self.stop_recording().await;
        // A meeting goes on in writing, and keeps a record of its own instead of one of a call.
        if self.sitting.is_some() {
            self.join_meeting(false).await;
            self.leave();
            self.tell(CallNews::Ended(end)).await;
            return;
        }
        let ended = self
            .inner
            .store
            .end_call(self.id.clone(), now(), end.name());
        if let Err(error) = ended.await {
            log("could not keep the end of a call", &error);
        }
        self.leave();
        self.tell(CallNews::Ended(end)).await;
        self.inner.tell_calls(self.conversation_id.clone()).await;
        self.inner
            .sum_up(self.id, self.conversation_id, self.caller.person)
            .await;
    }
}

/// Waits until who takes the news lets go of them; forever while the line is down.
async fn dropped(news: Option<mpsc::Sender<CallNews>>) {
    match news {
        Some(news) => news.closed().await,
        None => std::future::pending().await,
    }
}

fn silence() -> Vec<u8> {
    // A tenth of a second of 16-bit samples.
    vec![0; HEARD_RATE as usize / 5]
}

fn speaker_of(inner: &Inner, language: Language, speed: u16) -> Speaker {
    // A call only starts where there is a voice.
    let client = inner.voice_client().ok().cloned();
    Speaker::new(client, language, speed)
}
