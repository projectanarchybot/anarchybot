use std::{
    collections::{HashMap, HashSet},
    iter::once,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use anarchy_engine::{
    EngineError, FailureKind as EngineFailure, QuotaWindow, TokenUsage, TurnFailure, TurnOutcome,
    TurnStatus, acp::AUTH_REQUIRED,
};
use anarchy_store::{
    Autonomy, Barred, ConversationId, CutBy, Down, Engine, Exact, Failure, FailureKind, Guard,
    Interrupted, KeptBriefing, MeetingPart, Message, MessageId, Next, StartedTurn, Step, StepKind,
    StepStatus, StoreError, SwitchWhy, Switched, Teamwork, Times, Tools, TurnEnd, TurnResult,
    Usage, Via, is_not_so, model_of,
};
use anarchy_tools::CatalogueModel;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use tokio::{
    task::JoinSet,
    time::{interval, sleep},
};
use tokio_util::sync::CancellationToken;

use crate::{
    Activity, ActivityState, Event, Inner, Signals,
    checks::{self, Used},
    delivery_proof::Seen,
    engines::{Answer, Told},
    limits::{AtLimit, reset_of},
    log,
    meetings::{self, PREPARED_AHEAD},
    next_ask::NextAsk,
    notices::{Happened, news_words},
    now, prices,
    prompt::{self, with_answers, with_interruption},
    proofs::ProofsAsked,
    recall::turns::Holds,
    rounds::Rounds,
    spent::{Clock, Phase},
    team,
    together::Together,
    toolbox::Toolbox,
    watches::told_in,
};

/// How much of an answer a crash may lose.
const SAVE_EVERY: Duration = Duration::from_secs(1);
const TIDY_EVERY: Duration = Duration::from_secs(60);
/// So that one that cannot be ended is not tried without rest.
const SOONEST_DUE: Duration = Duration::from_millis(50);

/// Starts turns as they come and as others end, until told to stop.
pub(crate) async fn schedule(inner: Arc<Inner>, stop: CancellationToken) {
    let mut running = JoinSet::new();
    let mut tidy = interval(TIDY_EVERY);
    loop {
        // A turn that waits for the person does not take the place of another.
        while running
            .len()
            .saturating_sub(inner.waiting.load(Ordering::Relaxed))
            < inner.turns_at_once()
        {
            match inner.next_turn().await {
                Ok(Some(turn)) => {
                    // Counted from the moment it leaves the queue, so that its account is not
                    // left, nor its program changed, before it reaches the tool.
                    let access = inner.access_of(&turn.via);
                    let counted = access.map(|access| inner.engines.counted(&access));
                    let inner = Arc::clone(&inner);
                    let conversation = turn.conversation_id.to_string();
                    running.spawn(async move {
                        inner.run(turn).await;
                        drop(counted);
                        inner.places.forget(&conversation);
                    });
                }
                Ok(None) => break,
                // Tried again at the next sign of life, or in a minute.
                Err(error) => {
                    log("could not take a turn out of the queue", &error);
                    break;
                }
            }
        }
        // Asked again after anything happens, so a clock that jumps is followed within a minute.
        let due = inner.until_due().await;
        tokio::select! {
            () = stop.cancelled() => break,
            () = sleep(due.unwrap_or_default()), if due.is_some() => inner.attend().await,
            () = inner.wake.notified() => {}
            Some(result) = running.join_next() => {
                if let Err(error) = result {
                    log("a turn did not end as it should", &error);
                }
            }
            _ = tidy.tick() => {
                inner.engines.tidy();
                let of_browsers = Arc::clone(&inner);
                inner.spawn(async move { of_browsers.tidy_browsers().await });
                let of_certificates = Arc::clone(&inner);
                inner.spawn(async move { of_certificates.warn_certificates().await });
            }
        }
    }
    // The next start sorts out whatever is cut here.
    running.shutdown().await;
}

/// The answer as it arrives: told at once, saved from time to time.
pub(crate) struct Draft<'a> {
    pub(crate) inner: &'a Inner,
    pub(crate) turn: &'a StartedTurn,
    /// The message being written. Another one begins after the agent reads what it was told.
    pub(crate) answer_id: MessageId,
    /// It read something that is above what it has yet to say.
    pub(crate) read_more: bool,
    /// A step or another message came since the last words.
    pub(crate) parted: bool,
    pub(crate) signals: Signals,
    text: String,
    /// Keeps back what the answer suggests asking next.
    next: NextAsk,
    /// Absent while nothing was saved.
    saved: Option<Instant>,
    /// The steps of the answer by id, with when each began and in which message it is.
    pub(crate) steps: HashMap<String, (Step, Instant, MessageId)>,
    /// The files each step that writes is about to write, by the id of the step.
    pub(crate) writing: HashMap<String, Vec<String>>,
    /// What was read in this answer, which is what can prove something was done.
    pub(crate) seen: Seen,
    /// The steps under way whose result is something read.
    pub(crate) reading: HashSet<String>,
    /// The files written where the agent works, for who waits for them in a chat.
    pub(crate) made: Vec<PathBuf>,
    /// The sites that called for a proof of being human in this answer.
    pub(crate) proofs: ProofsAsked,
    /// The person did not answer in time: the answer ends waiting for them.
    pub(crate) gave_up: bool,
    /// What was asked in this answer and left for them to answer whenever they can.
    pub(crate) left: Vec<Exact>,
    /// What the engine was at when it was ended for saying nothing.
    pub(crate) silent: Option<String>,
    /// Another tool did without asking what it had to ask for, so it was stopped.
    pub(crate) unasked: bool,
    /// Its latest uses of tools, to notice one going round.
    pub(crate) rounds: Rounds,
    /// What it went on repeating after being told, so it was stopped.
    pub(crate) looped: Option<String>,
    /// Our own tools this turn offers.
    pub(crate) toolbox: Arc<Toolbox>,
    /// What the session is told it is, kept with it.
    pub(crate) briefing: Option<KeptBriefing>,
    /// How much of the usage limits was used, when the tool said.
    pub(crate) quota: Vec<QuotaWindow>,
    /// It was said before this turn, by a process that serves many.
    pub(crate) quota_is_old: bool,
    /// All that was said, over every message, for a teammate that waits for it.
    pub(crate) whole: Option<String>,
    clock: Clock,
    /// Present while routines are answered together.
    pub(crate) together: Option<Together>,
}

impl<'a> Draft<'a> {
    /// Notes that the engine keeps this answer on disk in the record `session`.
    pub(crate) fn kept_on_disk(&self, engine: Engine, session: &str) {
        self.inner.store.note_record(self.turn.id, engine, session);
    }

    /// Where the agent of this answer works.
    pub(crate) fn folder(&self) -> &'a Path {
        Path::new(&self.turn.folder)
    }

    /// Counts the time until now, and says what the agent is at from now on.
    pub(crate) fn keep_time(&mut self) {
        let running = |(step, ..): &(Step, Instant, MessageId)| step.status == StepStatus::Running;
        let phase = if self.steps.values().any(running) {
            Phase::Tools
        } else if self.text.is_empty() && self.answer_id == self.turn.answer.id {
            Phase::Thinking
        } else {
            Phase::Writing
        };
        self.clock.enter(phase);
    }

    pub(crate) fn add(&mut self, piece: String) {
        // The others read this answer, and it already told one of them something of their own.
        if self.toolbox.told_apart() {
            return;
        }
        let mut text = self.next.pass(&piece);
        if text.is_empty() {
            return;
        }
        // Words said before and after it would come glued together.
        let broken = self.text.ends_with('\n') || text.starts_with('\n');
        if std::mem::take(&mut self.parted) && !self.text.is_empty() && !broken {
            text.insert_str(0, "\n\n");
        }
        self.show(text);
    }

    fn show(&mut self, text: String) {
        self.text.push_str(&text);
        if let Some(whole) = &mut self.whole {
            whole.push_str(&text);
        }
        // Whose it is shows only once it is whole.
        if self.together.is_some() {
            return;
        }
        self.inner.tell(Event::Text {
            conversation_id: self.turn.conversation_id.clone(),
            message_id: self.answer_id.clone(),
            text,
        });
        // The first piece at once: what has said something is never run again by itself.
        if self.saved.is_none_or(|saved| saved.elapsed() >= SAVE_EVERY) {
            self.inner
                .store
                .save_draft(self.answer_id.clone(), self.text.clone());
            self.saved = Some(Instant::now());
        }
    }

    /// Whether the answer has said or done anything.
    fn did_something(&self) -> bool {
        !self.text.is_empty() || !self.steps.is_empty() || self.answer_id != self.turn.answer.id
    }

    /// Before saying more: what comes after reading goes below what was read. A step still
    /// running keeps the message open until it ends.
    pub(crate) async fn turn_the_page(&mut self) {
        let is_busy = || {
            self.steps
                .values()
                .any(|(step, ..)| step.status == StepStatus::Running)
        };
        if !self.read_more || is_busy() {
            return;
        }
        self.open_page(None).await;
    }

    /// Closes the message being written and begins another, saying on it that the spare one
    /// answers from here on, when it does.
    async fn open_page(&mut self, spare: Option<Via>) {
        let (next, at) = (MessageId::random(), now());
        let inner = self.inner;
        let _order = inner.order.lock().await;
        let split = inner
            .store
            .split_answer(self.turn.id, next.clone(), at, self.text.clone());
        if let Err(error) = split.await {
            log("could not begin another message", &error);
            return;
        }
        let mut switched = None;
        if let Some(via) = spare {
            match inner.store.use_spare(self.turn.id, via).await {
                Ok(account) => {
                    switched = Some(Switched {
                        account,
                        why: SwitchWhy::Spare,
                    });
                }
                Err(error) => log("could not note the spare engine", &error),
            }
        }
        self.read_more = false;
        self.text.clear();
        self.saved = None;
        let message_id = std::mem::replace(&mut self.answer_id, next.clone());
        inner.tell(Event::Closed {
            conversation_id: self.turn.conversation_id.clone(),
            message_id,
            next: None,
            spent: None,
            took_ms: None,
        });
        inner.tell(Event::Message {
            conversation_id: self.turn.conversation_id.clone(),
            message: Box::new(Message {
                id: next,
                at,
                switched,
                asked: None,
                ..self.turn.answer.clone()
            }),
        });
    }
}

impl Inner {
    /// Turns that ended without running to their end: who waited for them looks again, and so
    /// does the clock, which an answer that ends wakes by itself.
    pub(crate) fn turns_ended(&self) {
        self.ended.send_replace(());
        self.rescheduled.notify_one();
    }

    async fn next_turn(&self) -> Result<Option<StartedTurn>, StoreError> {
        loop {
            // What a key went on for answers again as soon as it has room.
            self.go_back_from_keys().await;
            let order = self.order.lock().await;
            if self.pause.on() {
                return Ok(None);
            }
            match self
                .store
                .next_turn(
                    MessageId::random(),
                    now(),
                    self.turns_of_one_bot(),
                    self.engines.catalog.codex_ids(),
                )
                .await?
            {
                Some(Next::Started(turn)) => {
                    if turn.errand.as_ref().is_some_and(|errand| errand.own) {
                        self.calls.write_aside(turn.answer.id.clone());
                    }
                    self.tell(Event::Message {
                        conversation_id: turn.conversation_id.clone(),
                        message: Box::new(turn.answer.clone()),
                    });
                    return Ok(Some(*turn));
                }
                Some(Next::Barred(barred)) => {
                    drop(order);
                    self.stopped_without_access(barred).await;
                }
                Some(Next::OverLimit(conversation_id)) => {
                    drop(order);
                    self.held_by_a_limit(&conversation_id).await;
                }
                Some(Next::OverPersonLimit {
                    conversation_id,
                    reached,
                }) => {
                    drop(order);
                    self.held_by_a_limit(&conversation_id).await;
                    if let Some(person) = reached {
                        self.ask_for_more_room(person).await;
                    }
                }
                None => return Ok(None),
            }
        }
    }

    /// Shows a turn that a limit kept from beginning.
    async fn held_by_a_limit(&self, conversation_id: &ConversationId) {
        self.turns_ended();
        self.tell_meetings(conversation_id).await;
        self.tell_activities(conversation_id, None).await;
        self.tell(Event::Workspace);
    }

    /// Tells of a turn that did not begin, and who had a path going is told why.
    pub(crate) async fn stopped_without_access(&self, barred: Barred) {
        let Barred {
            conversation_id,
            person,
            path,
        } = barred;
        self.turns_ended();
        self.after_step(&conversation_id).await;
        self.tell_meetings(&conversation_id).await;
        self.tell_activities(&conversation_id, None).await;
        if let Some(name) = path {
            for event in [Event::Routines, Event::Automations, Event::Flows] {
                self.tell(event);
            }
            self.notices.happened(Happened::NoAccess {
                name,
                conversation_id,
                person,
            });
        }
        self.tell(Event::Workspace);
    }

    /// How long until a request expires or a limit comes back, when anything waits for either.
    async fn until_due(&self) -> Option<Duration> {
        let next = async {
            let expiry = self.store.next_expiry().await?;
            let resume = self.store.next_resume(now()).await?;
            let resting = self.next_resting().await?;
            let preparing = self.store.next_preparing(now(), PREPARED_AHEAD).await?;
            // Nobody is late while every bot is paused.
            let deadline = match self.pause.on() {
                true => None,
                false => self.store.next_deadline().await?,
            };
            let mail = self.store.next_request_mail().await?;
            let due = expiry.into_iter().chain(resume).chain(resting);
            Ok::<_, StoreError>(due.chain(preparing).chain(deadline).chain(mail).min())
        };
        match next.await {
            Ok(at) => {
                let left = u64::try_from(at?.saturating_sub(now())).unwrap_or_default();
                Some(Duration::from_millis(left).max(SOONEST_DUE))
            }
            Err(error) => {
                log("could not read what is waiting for its time", &error);
                None
            }
        }
    }

    /// Stops a run of a routine that passed the time it may take, so that it does not hold the
    /// next ones. What is given back says whether it did.
    fn limit_time(&self, minutes: Option<u32>, stop: &CancellationToken) -> CancellationToken {
        let over = CancellationToken::new();
        if let Some(minutes) = minutes {
            let (passed, stop) = (over.clone(), stop.clone());
            let time = self.patience.run_minute.saturating_mul(minutes);
            self.spawn(async move {
                if stop.run_until_cancelled(sleep(time)).await.is_some() {
                    passed.cancel();
                    stop.cancel();
                }
            });
        }
        over
    }

    /// Ends the requests nobody answered and goes on with what waited for a limit.
    async fn attend(self: &Arc<Self>) {
        self.expire().await;
        self.mail_long_waits().await;
        self.end_pauses().await;
        if !self.pause.on() {
            self.overdue().await;
            self.rest();
        }
        match self.store.prepare_meetings(now(), PREPARED_AHEAD).await {
            Ok(true) => self.wake.notify_one(),
            Ok(false) => {}
            Err(error) => log("could not prepare a meeting", &error),
        }
        match self.store.resume_due(now()).await {
            Ok(resumed) => {
                for conversation_id in resumed {
                    self.tell_activities(&conversation_id, None).await;
                }
            }
            Err(error) => log("could not go on with what waited for a limit", &error),
        }
    }

    async fn run(self: &Arc<Self>, mut turn: StartedTurn) {
        // Before anything looks at what the agent may do.
        if let Some(errand) = &turn.errand {
            team::lend(&mut turn.agent.profile, &mut turn.folder, &errand.ceiling);
            // Another program hears nothing of how the person is to be treated.
            if errand.outside {
                turn.agent.persona = None;
            }
        }
        // What a bot gave it as work gives it no more than that bot could do.
        if let Some(ceiling) = &turn.held {
            team::lend(&mut turn.agent.profile, &mut turn.folder, ceiling);
        }
        // One asked once from outside the group has the question, and the web.
        if turn.visit.is_some_and(|visit| visit.once) {
            turn.agent.profile.autonomy = Autonomy::Read;
            let web = turn.agent.profile.tools.web;
            turn.agent.profile.tools = Tools {
                web,
                files: false,
                commands: false,
                ..Tools::default()
            };
            turn.agent.profile.team = Teamwork::default();
            turn.agent.persona = None;
        }
        // Where a guest reads, a bot works with what was said there and nothing else: it reads and
        // changes nothing on the machine, and nothing of the person's is told to it.
        if self.guested(&turn.conversation_id).await {
            turn.agent.profile.autonomy = Autonomy::Read;
            turn.agent.profile.tools = Tools::default();
            turn.agent.profile.team = Teamwork::default();
            turn.agent.persona = None;
            // A session it kept was told what is not for a guest.
            turn.session = None;
            turn.briefing = None;
            turn.recalled = None;
        }
        // A run of an automation never does by itself what leaves, and a test changes nothing.
        let guard = turn.step.as_ref().and_then(|step| step.guard);
        if let Some(guard) = guard {
            let most = match guard {
                Guard::Test => Autonomy::Read,
                Guard::All | Guard::Leaving => Autonomy::Ask,
            };
            turn.agent.profile.autonomy = turn.agent.profile.autonomy.min(most);
        }
        // What looks for something to offer only reads.
        if turn.routine && self.is_looking(turn.id).await {
            turn.agent.profile.autonomy = Autonomy::Read;
        }
        // Preparing for a meeting only reads, and in one with nobody there nothing is done that
        // would need a yes.
        if let Some(meeting) = &turn.meeting {
            let most = match meeting.part {
                MeetingPart::Prepare => Autonomy::Read,
                _ if meeting.alone => Autonomy::Ask,
                _ => turn.agent.profile.autonomy,
            };
            turn.agent.profile.autonomy = turn.agent.profile.autonomy.min(most);
        }
        let watch = self.watch_changes(&turn);
        let conversation_id = &turn.conversation_id;
        // Nobody was writing to start it for: a routine has its browser started as it begins.
        if turn.routine {
            let asker = self.store.turn_asker(turn.id).await.ok().flatten();
            let agent_id = turn.agent.id.clone();
            self.ready_browser(conversation_id.clone(), agent_id, asker);
        }
        self.tell_activities(conversation_id, None).await;

        let signals = self.signals(turn.id).await;
        let asked = signals.stop.clone();
        // A stop of any of those answered together ends the request they share. The end of the time
        // a run may take stops it too, and that is not the person stopping it.
        let stop = if turn.joined.is_empty() && turn.max_minutes.is_none() {
            asked.clone()
        } else {
            asked.child_token()
        };
        let over = self.limit_time(turn.max_minutes, &stop);
        let _timed = turn.max_minutes.map(|_| stop.clone().drop_guard());
        let together = self.together(&turn, &stop).await;
        let mut draft = Draft {
            inner: self,
            turn: &turn,
            answer_id: turn.answer.id.clone(),
            read_more: false,
            parted: false,
            signals,
            text: String::new(),
            next: NextAsk::default(),
            saved: None,
            steps: HashMap::new(),
            writing: HashMap::new(),
            seen: Seen::default(),
            reading: HashSet::new(),
            made: Vec::new(),
            proofs: ProofsAsked::default(),
            gave_up: false,
            left: Vec::new(),
            silent: None,
            unasked: false,
            rounds: Rounds::default(),
            looped: None,
            briefing: None,
            toolbox: self
                .toolbox(&turn.agent, &turn.conversation_id, true, Some(&turn), None)
                .await,
            quota: Vec::new(),
            quota_is_old: false,
            whole: turn.errand.is_some().then(String::new),
            clock: Clock::start(),
            together,
        };
        let mut answer = self.answer(&turn, &stop, &mut draft).await;
        self.ask_included_at_limit(&turn.via, &answer, &mut draft)
            .await;
        let spared = self.go_to_spare(&turn, &answer, &stop, &mut draft).await;
        if let Some(next) = &spared {
            answer = self.answer(next, &stop, &mut draft).await;
        }
        // Who in the end was asked, which what it cost and the session it left are of.
        let ran = spared.as_ref().unwrap_or(&turn);
        let resumed = match draft.silent.clone() {
            Some(at) if !stop.is_cancelled() && draft.together.is_none() => {
                self.after_silence(ran, at, &mut draft).await
            }
            _ => None,
        };
        if let Some(next) = &resumed {
            draft.silent = None;
            answer = self.answer(next, &stop, &mut draft).await;
        }
        let ran = resumed.as_ref().unwrap_or(ran);
        if spared.is_some() || resumed.is_some() {
            self.ask_included_at_limit(&ran.via, &answer, &mut draft)
                .await;
        }
        if let Via::Account(account) = &ran.via
            && !draft.quota_is_old
        {
            self.note_limits(&account.id, &draft.quota).await;
        }
        draft.toolbox.answer_ended();
        let (left, next) = draft.next.end();
        if !left.is_empty() {
            draft.show(left);
        }
        if let Some(together) = draft.together.take() {
            let (text, spent) = (draft.text, draft.clock.stop());
            self.end_together(&turn, together, asked.is_cancelled(), answer, text, spent)
                .await;
            self.end_watch(watch);
            return;
        }
        // A research cut short still gives what it found.
        let finished = matches!(
            &answer,
            Ok(answer) if answer.outcome.status == TurnStatus::Completed
        );
        if !finished && let Some(researcher) = draft.toolbox.researcher() {
            let read = draft
                .steps
                .values()
                .filter(|(step, ..)| step.kind == StepKind::Web && step.status == StepStatus::Done)
                .map(|(step, ..)| step.target.clone())
                .collect();
            researcher.deliver_found(&draft.text, read).await;
        }
        let toolbox = Arc::clone(&draft.toolbox);
        let quiet = draft.toolbox.quiet();
        let apart = draft.toolbox.told_apart();
        if let Some(whole) = draft.whole.take() {
            self.store.keep_answer(turn.id, team::cut_answer(whole));
        }
        let did_something = draft.did_something();
        let resets_at = reset_of(&draft.quota, now());
        let used = used_by(&draft.steps);
        let context = answer.as_ref().map_or(0, |answer| answer.outcome.context);
        let silent = draft.silent.filter(|_| !stop.is_cancelled());
        let (text, gave_up, answer_id) = (draft.text, draft.gave_up, draft.answer_id);
        // Before the end is kept, so that no next turn of the conversation is at the page.
        if finished
            && !apart
            && let Some(of) = toolbox.own_browser()
        {
            self.keep_ending(of, turn.id, &answer_id).await;
        }
        let looped = draft.looped;
        let briefing = draft.briefing;
        let made = draft.made;
        let claimed = draft.toolbox.take_claimed();
        // Said under the answer of one who is not in the group.
        if turn.visit.is_some_and(|visit| visit.once) {
            let put = self.store.put_card_part(turn.id, "once", &true).await;
            self.tell_card(put, "could not note who answered once");
        }
        let seen = draft.seen;

        // Stopped before the end is read, so that the parts never add up to more than the whole.
        let spent = draft.clock.stop();
        let at = now();
        let listed = self.engines.catalog.of_service(&ran.agent.profile.model);
        let mut end = conclude(ran, answer, text, at, listed.as_ref());
        end.briefing = briefing;
        end.spent = spent;
        if let Some(message) = silent {
            end.result = TurnResult::Failed(Failure {
                kind: FailureKind::Silent,
                message,
                resets_at: None,
            });
        }
        if over.is_cancelled() && !asked.is_cancelled() {
            end.result = TurnResult::Failed(Failure {
                kind: FailureKind::Overtime,
                message: turn.max_minutes.unwrap_or_default().to_string(),
                resets_at: None,
            });
        }
        if draft.unasked {
            if let Via::Tool(tool) = &ran.via {
                self.tool_did_not_ask(tool.id.clone()).await;
            }
            end.result = TurnResult::Failed(Failure {
                kind: FailureKind::Unasked,
                message: String::new(),
                resets_at: None,
            });
        }
        let room = (context, u64::from(end.window));
        end.summarize_at = self.summarize_at(ran, &end.result, room, at);
        let mut switch_to = None;
        if let TurnResult::Failed(failure) = &mut end.result
            && failure.kind == FailureKind::QuotaExceeded
            // A teammate waits for this one: it is told at once, so another may answer.
            && turn.errand.is_none()
        {
            failure.resets_at = resets_at;
            // What it already did is in the session, where it goes on without doing it again.
            end.session = end.session.filter(|_| did_something);
            let since = turn.held_since.unwrap_or(at);
            match self.at_limit(&ran.via, resets_at, turn.alone, since).await {
                AtLimit::Stop => {}
                AtLimit::Wait => end.result = TurnResult::Paused(failure.clone()),
                AtLimit::Switch(account) => switch_to = Some(account),
            }
        } else if let TurnResult::Failed(failure) = &mut end.result
            && failure.kind == FailureKind::Overloaded
            && turn.errand.is_none()
            && guard != Some(Guard::Test)
            && let Some((down, again_at)) = self.wait_for_service(&turn, at)
        {
            failure.resets_at = Some(again_at);
            end.down = Some(down);
            end.session = end.session.filter(|_| did_something);
            end.result = TurnResult::Paused(failure.clone());
        } else if let TurnResult::Failed(_) = end.result {
            // The request may not have entered the session, so it goes again next time.
            end.session = None;
        }
        if let Some(message) = looped.filter(|_| !asked.is_cancelled()) {
            end.result = TurnResult::Failed(Failure {
                kind: FailureKind::Repeating,
                message,
                resets_at: None,
            });
        }
        if gave_up && end.result == TurnResult::Done {
            end.result = TurnResult::Waiting;
        }
        let took_ms = (end.result == TurnResult::Done).then(|| at - turn.answer.at);
        let done = took_ms.map(|took_ms| Activity {
            agent_id: turn.agent.id.clone(),
            state: ActivityState::Done { took_ms },
        });
        // What it was asked stays out of the session its own answers go on from.
        if turn.errand.is_some() || turn.step.is_some() || turn.visit.is_some() {
            end.session = None;
        }
        // One the person stopped, that waits for them or that goes on with another account is not
        // worth a notice of its own, and neither is one a teammate asked for: who asked goes on
        // with it.
        let ends = matches!(end.result, TurnResult::Done | TurnResult::Failed(_));
        end.retried = switch_to.is_some();
        // What was not so does not trouble the person, and a test is watched by who asked for it.
        let unseen = guard == Some(Guard::Test)
            || turn
                .step
                .as_ref()
                .is_some_and(|step| step.condition.is_some())
                && is_not_so(&end.text);
        // A meeting tells of itself, at its end.
        // All it had to say went to one person, who has a notice of that.
        let apart = apart && end.text.is_empty();
        let worth = ends
            && !apart
            && !unseen
            && switch_to.is_none()
            && turn.errand.is_none()
            && turn.meeting.is_none();
        let headline = self.watched(&turn, &end).await;
        let ended = worth.then(|| Happened::Ended {
            conversation_id: conversation_id.clone(),
            agent_id: turn.agent.id.clone(),
            failed: end.result != TurnResult::Done,
            routine: turn.routine,
            text: headline.unwrap_or_else(|| end.text.clone()),
            made,
        });
        let cost = end.usage.cost_usd.unwrap_or_default();
        let quiet = quiet.filter(|_| end.result == TurnResult::Done);
        // What it read and wrote is taken away: the next turn goes on from before it.
        if quiet.is_some() {
            end.session = None;
        }
        // A turn a person asked: not a teammate's, a step or part of a meeting.
        let own = turn.errand.is_none() && turn.step.is_none() && turn.meeting.is_none();
        if end.result == TurnResult::Done && own && !apart {
            let unbacked = self.check(&turn, &end.text, used, at);
            if !turn.routine {
                self.prove(&turn, claimed, &seen, unbacked).await;
            }
        }
        // Of what a person asked and got an answer to.
        let answers_person = end.result == TurnResult::Done && own && !turn.routine;
        let next = next.filter(|_| answers_person);
        if let Some(next) = &next
            && let Err(error) = self
                .store
                .set_next_ask(answer_id.clone(), next.clone())
                .await
        {
            log("could not keep what to ask next", &error);
        }
        let engine = ran.agent.profile.engine;
        let session = end.session.clone();
        // Read before the end takes away what a run with nothing to tell wrote.
        let compared = match turn.routine && turn.joined.is_empty() {
            true => self.store.turn_routine(turn.id).await.ok().flatten(),
            false => None,
        };
        let compared = compared.map(|routine| (routine, end.text.clone(), quiet.is_some()));
        let done_well = end.result == TurnResult::Done;
        // So that the next answer of this conversation is never told before the end of this one.
        let order = self.order.lock().await;
        let finished = self.store.finish_turn(turn.id, engine, end).await;
        self.signals.lock().await.remove(&turn.id);
        self.ended.send_replace(());
        // What it wrote of words taken away meanwhile goes now that it wrote it.
        self.delete_later();
        if let Ok(true) = finished {
            // Deleted while it ran: the process given back for the next turn has none to wait for.
            drop(order);
            self.engines.forget(conversation_id, session.as_slice());
            self.end_watch(watch);
            return;
        }
        // What a routine found, which its person may be called about.
        let mut to_ring = None;
        if let Err(error) = finished {
            log("could not save the end of a turn", &error);
        } else {
            let spent = (cost > 0.0).then_some(Happened::Spent(cost));
            let between = turn.step.is_some() && self.between_steps(&turn, done_well).await;
            let ended = ended.filter(|_| !between);
            let ended = match self.gave_up_routine(&turn, ends && !between).await {
                Some(gave_up) => Some(gave_up),
                None => ended.filter(|_| quiet.is_none()),
            };
            // Calling about it waits for the lock to be let go: it asks more than a notice.
            let ended = match ended {
                Some(happened @ Happened::Ended { routine: true, .. }) => {
                    to_ring = Some(happened);
                    None
                }
                other => other,
            };
            for happened in ended.into_iter().chain(spent) {
                self.notices.happened(happened);
            }
        }
        let spent = self.store.answer_spent(answer_id.clone()).await;
        let spent = spent.unwrap_or_else(|error| {
            log("could not read the times of an answer", &error);
            None
        });
        self.tell(Event::Closed {
            conversation_id: conversation_id.clone(),
            message_id: answer_id,
            next,
            spent,
            took_ms,
        });
        drop(order);
        self.end_watch(watch);
        if let Some(happened) = to_ring {
            self.ring_or_tell(turn.id, happened).await;
        }
        if answers_person {
            let (inner, id) = (Arc::clone(self), conversation_id.clone());
            self.spawn(async move { inner.name_by_subject(id).await });
        }
        if let Some(quiet) = quiet {
            let gone = quiet.task.into_iter().chain([turn.answer.id.clone()]);
            self.take_away(conversation_id, gone.collect()).await;
        }
        if turn.step.is_some() {
            self.after_step(conversation_id).await;
        }
        if let Some(happened) = self.after_meeting_turn(&turn).await {
            self.notices.happened(happened);
        }
        if guard.is_some() {
            self.tell(Event::Automations);
        }
        // Its end may set an automation off.
        self.rescheduled.notify_one();
        if let Some(key) = switch_to
            && let Via::Account(limited) = &ran.via
        {
            self.go_on_with(limited.id.clone(), key, conversation_id, &turn.agent.id)
                .await;
        }
        self.advance_line().await;
        let answered = done.is_some();
        if let Some((routine, answer, quiet)) = compared.filter(|_| answered) {
            let (inner, turn, began) = (Arc::clone(self), turn.id, turn.answer.at);
            self.spawn(async move {
                let done = inner.compare_recipe(routine, turn, began, quiet, answer, cost);
                if let Err(error) = done.await {
                    log("could not compare a recipe with its bot", &error);
                }
            });
        }
        self.tell_activities(conversation_id, done).await;
        self.tell(Event::Workspace);
        if answered && let Err(error) = self.keep_spare(&turn).await {
            log("could not keep a tool for the next conversation", &error);
        }
    }

    /// What a run of a watch leaves behind: what news it told, and the change the notice says in
    /// place of the answer.
    async fn watched(&self, turn: &StartedTurn, end: &TurnEnd) -> Option<String> {
        if !turn.routine || end.result != TurnResult::Done {
            return None;
        }
        if turn.only_news
            && let Err(error) = self.store.keep_told(turn.id, told_in(&end.text)).await
        {
            log("could not remember what was told", &error);
        }
        let news = self.store.news_of(turn.id).await.ok().flatten()?;
        let owner = self
            .store
            .routine_owner(news.routine_id.clone())
            .await
            .ok()?;
        let language = self.language_of(owner).await.ok()?;
        let (title, was) = news_words(language, &news);
        Some(match was {
            Some(was) => format!("{title}\n{was}"),
            None => title,
        })
    }

    /// When to try a service that is down again, and the wait it is part of. `None` once it was
    /// down for too long.
    fn wait_for_service(&self, turn: &StartedTurn, at: i64) -> Option<(Down, i64)> {
        let down = turn.down.unwrap_or(Down {
            since: turn.answer.at,
            tries: 0,
        });
        let down_for = u64::try_from(at.saturating_sub(down.since)).unwrap_or_default();
        let pause = self
            .retries
            .pause(down.tries, Duration::from_millis(down_for))?;
        let pause = i64::try_from(pause.as_millis()).unwrap_or(i64::MAX);
        let next = Down {
            tries: down.tries.saturating_add(1),
            ..down
        };
        Some((next, at.saturating_add(pause)))
    }

    /// The turn that takes up what an engine left when it was ended for saying nothing: it is
    /// told what stopped, what was done and what was said, over the whole conversation.
    async fn after_silence(
        &self,
        turn: &StartedTurn,
        at: String,
        draft: &mut Draft<'_>,
    ) -> Option<StartedTurn> {
        let (news, recalled) = match self.store.whole_story(turn.id).await {
            Ok(story) => story,
            Err(error) => {
                log("could not read the conversation again", &error);
                return None;
            }
        };
        // What it was allowed to do and had not ended does not run again without a new yes.
        let conversation_id = turn.conversation_id.clone();
        let cut = self
            .store
            .actions_cut(conversation_id, turn.agent.id.clone());
        if let Err(error) = cut.await {
            log("could not note what was cut short", &error);
            return None;
        }
        let (mut done, mut unfinished, mut running) = (Vec::new(), Vec::new(), Vec::new());
        for (id, (step, ..)) in &draft.steps {
            let what = (step.kind, step.target.clone());
            match step.status {
                StepStatus::Done => done.push(what),
                StepStatus::Running => {
                    running.push(id.clone());
                    unfinished.push(what);
                }
                StepStatus::Failed => unfinished.push(what),
                // The person said no to it.
                StepStatus::Refused => {}
            }
        }
        for id in running {
            draft.end_step(&id, false, None).await;
        }
        let mut next = turn.clone();
        next.session = None;
        next.news = news;
        next.recalled = recalled;
        next.interrupted = Some(Interrupted {
            why: CutBy::Silence(at),
            done,
            unfinished,
            said: draft.text.clone(),
        });
        if !draft.text.is_empty() {
            draft.open_page(None).await;
        }
        Some(next)
    }

    /// Notes what the checks find in an answer to the person, and says whether it says something
    /// was done that no tool did.
    fn check(&self, turn: &StartedTurn, answer: &str, used: Used, at: i64) -> bool {
        let Some(asked) = turn.news.iter().rfind(|line| line.by_person) else {
            return false;
        };
        let found = checks::found(&asked.text, answer, used);
        let unbacked = found.contains(&checks::UNBACKED);
        if !found.is_empty() {
            self.store.count_checks(found, at);
        }
        unbacked
    }

    /// Of a flow, the person hears of the end and of what goes wrong, not of each step, nor of
    /// one that is tried again. An item of a list is told of with the whole list.
    async fn between_steps(&self, turn: &StartedTurn, done_well: bool) -> bool {
        if turn.step.as_ref().is_some_and(|step| step.each.is_some()) {
            return true;
        }
        match self.store.goes_on(turn.id).await {
            Ok((running, again)) => again || done_well && running,
            Err(error) => {
                log("could not read how a run goes on", &error);
                false
            }
        }
    }

    /// Counts how the run of a routine went, and returns the one notice of the third failure in
    /// a row, which takes the place of the notice of this one.
    pub(crate) async fn gave_up_routine(
        &self,
        turn: &StartedTurn,
        ended: bool,
    ) -> Option<Happened> {
        if !(turn.routine && ended) {
            return None;
        }
        // A time of it may be waiting for this run to end.
        self.rescheduled.notify_one();
        match self.store.count_run(turn.id).await {
            Ok(Some((name, failure))) => {
                self.tell(Event::Routines);
                Some(Happened::RoutineGaveUp {
                    name,
                    conversation_id: turn.conversation_id.clone(),
                    failure,
                })
            }
            Ok(None) => None,
            Err(error) => {
                log("could not count how a routine went", &error);
                None
            }
        }
    }

    /// Tells the pages that the messages of a run with nothing to tell are gone, and takes away
    /// the conversation when it held nothing else.
    pub(crate) async fn take_away(
        self: &Arc<Self>,
        conversation_id: &ConversationId,
        gone: Vec<MessageId>,
    ) {
        for message_id in gone {
            self.tell(Event::Gone {
                conversation_id: conversation_id.clone(),
                message_id,
            });
        }
        if let Err(error) = self.remove_empty(conversation_id).await {
            log("could not take away an empty conversation", &error);
        }
    }

    /// Puts the spare engine in the place of one whose provider failed before the bot did
    /// anything, and returns the turn it is asked with.
    async fn go_to_spare(
        &self,
        turn: &StartedTurn,
        answer: &Result<Answer, EngineError>,
        stop: &CancellationToken,
        draft: &mut Draft<'_>,
    ) -> Option<StartedTurn> {
        let failure = match answer {
            Ok(Answer {
                outcome:
                    TurnOutcome {
                        status: TurnStatus::Failed(failure),
                        ..
                    },
                ..
            }) => failure.kind,
            _ => return None,
        };
        // A teammate that fails has another to answer in its place.
        if draft.did_something()
            || draft.together.is_some()
            || turn.errand.is_some()
            || stop.is_cancelled()
        {
            return None;
        }
        let next = self.spare_for(turn, failure).await?;
        if let Via::Account(account) = &turn.via
            && failure == EngineFailure::QuotaExceeded
        {
            let at = now();
            let resets_at = reset_of(&draft.quota, at);
            let noted = self.store.limit_reached(account.id.clone(), at, resets_at);
            if let Err(error) = noted.await {
                log("could not note a limit", &error);
            }
            self.note_limits(&account.id, &draft.quota).await;
        }
        draft.quota.clear();
        draft.quota_is_old = false;
        draft.open_page(Some(next.via.clone())).await;
        Some(next)
    }

    async fn answer(
        &self,
        turn: &StartedTurn,
        stop: &CancellationToken,
        draft: &mut Draft<'_>,
    ) -> Result<Answer, EngineError> {
        let Some(access) = self.access_of(&turn.via) else {
            return Ok(service_gone());
        };
        // What is asked of it beside a call is no part of the talk.
        let call = turn
            .errand
            .is_none()
            .then(|| self.calls.note(&turn.conversation_id, &turn.agent.id))
            .flatten();
        // What the person shows in the call goes with this answer and stays out of its session.
        let engine = turn.agent.profile.engine;
        let picture = (call.is_some() && engine != Engine::Acp)
            .then(|| self.calls.picture(&turn.conversation_id, &turn.agent.id))
            .flatten()
            .map(|jpeg| STANDARD.encode(jpeg));
        if picture.is_some()
            && let Err(error) = self.store.answer_apart(turn.id).await
        {
            log("could not note an answer given apart", &error);
        }
        // Codex cannot look at a thread without keeping what it looks at: a new one is told all.
        let anew = picture.is_some() && engine == Engine::Codex && turn.session.is_some();
        let session = turn.session.as_deref().filter(|_| !anew);
        let files = self.files.of(&turn.conversation_id);
        let interrupted = turn.interrupted.as_ref();
        let current = prompt::briefing(&turn.agent, draft.toolbox.brief());
        let kept = session.and(turn.briefing.as_ref());
        let (began, changes) = match kept {
            Some(kept) => (kept.began.clone(), prompt::changes(&kept.heard, &current)),
            None => (current.clone(), String::new()),
        };
        let told = match (&turn.step, &turn.errand, &turn.wake) {
            _ if let Some(together) = &draft.together => {
                let mut found = Vec::new();
                if !draft.toolbox.guested {
                    // The session holds none of the others and goes on from none of them.
                    for one in once(turn).chain(&turn.joined) {
                        let holds = Holds {
                            anew: true,
                            told: &current.memory,
                        };
                        found.push(self.go_with(one, holds).await);
                    }
                }
                together.prompt(turn, &found)
            }
            _ if let Some(meeting) = &turn.meeting => meetings::prompt(meeting),
            (Some(step), ..) => prompt::step(step),
            (None, Some(errand), _) if errand.outside => {
                prompt::app_asks(&errand.from, &errand.task)
            }
            (None, Some(errand), _) if errand.own => prompt::own_errand(&turn.news, &errand.task),
            (None, Some(errand), _) => prompt::errand(&turn.news, &errand.from, &errand.task),
            (None, None, Some(wake)) => prompt::woken(&turn.news, wake),
            (None, None, None) => prompt::prompt(&turn.news),
        };
        // What is due today is the person's, and no word of it goes out to an app.
        let day = match &turn.errand {
            Some(errand) if errand.outside => String::new(),
            _ if draft.toolbox.guested => String::new(),
            _ => self.day_line(turn).await,
        };
        draft.briefing = Some(KeptBriefing {
            began: began.clone(),
            heard: current.clone(),
        });
        let told = match &turn.recalled {
            Some(recalled) => prompt::recalled(recalled, &told),
            None => told,
        };
        let told = with_answers(told, &turn.answered);
        // What is only prepared is made at low cost, as what is said in a call.
        let preparing = turn.meeting.as_ref();
        let preparing = preparing.is_some_and(|meeting| meeting.part == MeetingPart::Prepare);
        let in_call = call.is_some() || preparing;
        let mut call = call.unwrap_or_default();
        if picture.is_some() {
            call.push_str(prompt::SHOWN);
        }
        let picture = picture.as_deref();
        // What ends every request, whether the tool has the conversation or is told it again.
        let tab = self.tab_note(turn.id, &turn.conversation_id, &turn.agent.id);
        let ending = self.driving.note(&turn.conversation_id).to_owned()
            + tab.await
            + &day
            + draft.toolbox.waiting_told()
            + &call
            + &prompt::beside(&turn.beside)
            + &prompt::waiting(&turn.waiting)
            + &turn
                .told_before
                .as_deref()
                .map_or_else(String::new, prompt::told_before);
        // What goes with the message of a person, never with an answer to another.
        let looks = !draft.toolbox.guested && draft.together.is_none();
        let holds = Holds {
            anew: session.is_none(),
            told: &format!("{}{}", began.memory, current.memory),
        };
        let found = match looks {
            true => self.go_with(turn, holds).await,
            false => String::new(),
        };
        let last = ending.clone() + &found;
        // A turn of a meeting is told its part whole, with or without a session.
        let news = match anew && turn.meeting.is_none() {
            true => self.story(turn, &last).await,
            false => None,
        };
        let news = news.unwrap_or_else(|| {
            with_interruption(told, interrupted, &turn.unfinished)
                + &self.files.told(&turn.conversation_id, &turn.files, false)
                + &changes
                + &last
        });
        let answer = self
            .engines
            .answer(
                turn,
                &access,
                Told {
                    session,
                    briefing: &began,
                    prompt: &news,
                    pictures: self
                        .files
                        .pictures(&turn.conversation_id, &turn.files, false),
                    in_call,
                    picture,
                },
                &files,
                stop,
                draft,
            )
            .await;
        if session.is_none() || !lost_session(&answer) || draft.did_something() {
            return answer;
        }
        // The tool forgot the conversation, but we did not.
        let holds = Holds {
            anew: true,
            told: &current.memory,
        };
        let found = match looks {
            true => self.go_with(turn, holds).await,
            false => String::new(),
        };
        let Some(story) = self.story(turn, &(ending + &found)).await else {
            return answer;
        };
        draft.briefing = Some(KeptBriefing {
            began: current.clone(),
            heard: current.clone(),
        });
        self.engines
            .answer(
                turn,
                &access,
                Told {
                    session: None,
                    briefing: &current,
                    prompt: &story,
                    pictures: self
                        .files
                        .pictures(&turn.conversation_id, &turn.files, true),
                    in_call,
                    picture,
                },
                &files,
                stop,
                draft,
            )
            .await
    }

    /// The whole conversation, for a tool that has none of it, ending in `last`.
    async fn story(&self, turn: &StartedTurn, last: &str) -> Option<String> {
        let (story, recalled) = match self.store.whole_story(turn.id).await {
            Ok(read) => read,
            Err(error) => {
                log("could not read the conversation again", &error);
                return None;
            }
        };
        let story = match &turn.wake {
            Some(wake) => prompt::woken(&story, wake),
            None => prompt::prompt(&story),
        };
        let story = match &recalled {
            Some(recalled) => prompt::recalled(recalled, &story),
            None => story,
        };
        let story = with_answers(story, &turn.answered);
        let story = with_interruption(story, turn.interrupted.as_ref(), &turn.unfinished)
            + &self.files.told(&turn.conversation_id, &turn.files, true);
        Some(story + last)
    }

    /// Tells what everyone in a conversation is doing, and who has just finished.
    pub(crate) async fn tell_activities(
        &self,
        conversation_id: &ConversationId,
        done: Option<Activity>,
    ) {
        let _order = self.order.lock().await;
        let read = tokio::try_join!(
            self.activities(conversation_id),
            self.store.waiting(conversation_id.clone())
        );
        match read {
            Ok((mut activities, waiting)) => {
                if let Some(done) = done
                    // Unless it already has something else to do.
                    && activities.iter().all(|one| one.agent_id != done.agent_id)
                {
                    activities.push(done);
                }
                self.tell(Event::Activities {
                    conversation_id: conversation_id.clone(),
                    activities,
                    waiting,
                });
            }
            Err(error) => log("could not read what the agents are doing", &error),
        }
    }
}

/// Whether the engine could not continue the session, as opposed to failing to answer.
fn lost_session(answer: &Result<Answer, EngineError>) -> bool {
    match answer {
        Ok(answer) => matches!(
            &answer.outcome.status,
            TurnStatus::Failed(failure) if failure.kind == EngineFailure::SessionLost
        ),
        Err(error) => matches!(
            error,
            EngineError::SessionLost
                | EngineError::Refused {
                    method: "thread/resume",
                    ..
                }
        ),
    }
}

/// The answer of a turn whose service of models, or whose tool, was removed.
fn service_gone() -> Answer {
    Answer {
        outcome: TurnOutcome {
            status: TurnStatus::Failed(TurnFailure {
                kind: EngineFailure::Other,
                message: "the service or tool of this model was removed".to_owned(),
            }),
            usage: TokenUsage::default(),
            cost_usd: None,
            context: 0,
            window: 0,
        },
        session: None,
    }
}

pub(crate) fn conclude(
    turn: &StartedTurn,
    answer: Result<Answer, EngineError>,
    text: String,
    at: i64,
    listed: Option<&CatalogueModel>,
) -> TurnEnd {
    let Answer { outcome, session } = match answer {
        Ok(answer) => answer,
        Err(error) => {
            let kind = match &error {
                EngineError::NoReadOnlyMode => FailureKind::Unasked,
                EngineError::Refused {
                    code: AUTH_REQUIRED,
                    ..
                } => FailureKind::SignedOut,
                _ => FailureKind::Other,
            };
            let failure = Failure {
                kind,
                message: error.to_string(),
                resets_at: None,
            };
            return TurnEnd {
                context: 0,
                window: 0,
                at,
                text,
                result: TurnResult::Failed(failure),
                session: None,
                briefing: None,
                summarize_at: None,
                usage: Usage::default(),
                retried: false,
                down: None,
                spent: Times::default(),
            };
        }
    };
    let usage = usage_of(
        turn.agent.profile.engine,
        &turn.agent.profile.model,
        &turn.via,
        &outcome,
        listed,
    );
    let result = match (outcome.status, &turn.via) {
        (TurnStatus::Completed, _) => TurnResult::Done,
        (TurnStatus::Interrupted, _) => TurnResult::Stopped,
        // It says what is switched off, rather than that a service failed.
        (TurnStatus::Failed(_), Via::Off(name)) => TurnResult::Failed(Failure {
            kind: FailureKind::Off,
            message: name.clone(),
            resets_at: None,
        }),
        (TurnStatus::Failed(failure), _) => TurnResult::Failed(translate(failure)),
    };
    TurnEnd {
        context: tokens(outcome.context),
        window: tokens(outcome.window),
        at,
        text,
        result,
        session,
        briefing: None,
        summarize_at: None,
        usage,
        retried: false,
        down: None,
        spent: Times::default(),
    }
}

/// A count of tokens as it is kept: no tool reads at once more than it holds.
fn tokens(count: u64) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// What the answer used, for the checks on it.
fn used_by(steps: &HashMap<String, (Step, Instant, MessageId)>) -> Used {
    let acted = steps.values().any(|(step, ..)| {
        step.status == StepStatus::Done
            && !matches!(step.kind, StepKind::Read | StepKind::Search | StepKind::Web)
    });
    Used {
        any: !steps.is_empty(),
        acted,
    }
}

/// What a turn took, with the cost worked out from the tokens when the engine does not say.
/// What a service of the person charges is not known here, and is never taken for nothing;
/// the services of models known by themselves say theirs, which is `listed`.
pub(crate) fn usage_of(
    engine: Engine,
    model: &str,
    via: &Via,
    outcome: &TurnOutcome,
    listed: Option<&CatalogueModel>,
) -> Usage {
    let count = |tokens: u64| i64::try_from(tokens).unwrap_or(i64::MAX);
    // Another tool is priced only when it says the cost itself.
    let priced = matches!(via, Via::Account(_) | Via::Tool(_));
    let of_service = listed
        .filter(|_| matches!(via, Via::Provider(_)))
        .and_then(|listed| prices::listed(listed, outcome.usage));
    let of_account =
        outcome.cost_usd.is_none() && engine == Engine::Codex && matches!(via, Via::Account(_));
    let estimated = of_account || of_service.is_some();
    let cost_usd = of_service.or_else(|| {
        outcome
            .cost_usd
            .or_else(|| of_account.then(|| prices::estimate(model_of(model).1, outcome.usage)))
            .filter(|_| priced)
    });
    Usage {
        input: count(outcome.usage.input),
        cached_input: count(outcome.usage.cached_input),
        output: count(outcome.usage.output),
        cost_usd,
        estimated,
    }
}

fn translate(failure: TurnFailure) -> Failure {
    Failure {
        kind: match failure.kind {
            EngineFailure::SignedOut => FailureKind::SignedOut,
            EngineFailure::QuotaExceeded => FailureKind::QuotaExceeded,
            EngineFailure::Overloaded => FailureKind::Overloaded,
            EngineFailure::ContextFull => FailureKind::ContextFull,
            _ => FailureKind::Other,
        },
        message: failure.message,
        resets_at: None,
    }
}
