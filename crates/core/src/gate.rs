//! A turn as it happens: what the engine says goes to the answer, and what it wants to do is
//! allowed, refused or put to the person, who is waited for with the process alive.

use std::{
    collections::{HashMap, VecDeque},
    future::{pending, ready},
    mem::take,
    pin::pin,
    sync::{Arc, MutexGuard, OnceLock, PoisonError, atomic::Ordering},
    time::Duration,
};

use anarchy_engine::{
    Action, Bill, Conversation, Decision, Deed, EngineError, EngineEvent, Needs, SiteAsk, SiteDeed,
    TokenUsage, ToolCall, ToolReply, TurnOutcome, TurnStatus,
};
use anarchy_store::{
    Answer, Approval, ApprovalId, Ask, Autonomy, Cause, Exact, Guard, Language, PersonId, Rule,
    SitePasswordId, StepKind, StepStatus, StoreError, Tools, Trust, Via, Weight,
};
use serde_json::{Value, json};
use tokio::{
    sync::oneshot,
    task::JoinSet,
    time::{Instant, sleep_until, timeout_at},
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{
    Inner, Patience,
    apart_answers::{SAY_NO_MORE, TELL_ONLY},
    log,
    notices::money,
    now,
    pay_alone::what_is_bought,
    policy::{
        self, Doing, Ground, NEVER, TOOL_OFF, Verdict, is_never, judge, kept_to, may_stand_in,
        trusted_by_all, weigh, within_seen,
    },
    prompt,
    proofs::asks_a_proof,
    reports::CEILING,
    rounds::Round,
    sites::entering::PersonCall,
    steps::{command_of, cut, kind_of, target_of},
    together::APART,
    toolbox::{NOT_WITH_GUESTS, Toolbox, Use, WAITS, in_a_meeting_of_guests},
    turn::Draft,
};

/// How long an engine has to stop by itself. After that, it is dropped.
const STOP_GRACE: Duration = Duration::from_secs(5);
/// How long a call for the person to sign in on a site can be answered.
const CALL_LASTS: Duration = Duration::from_secs(7 * 24 * 60 * 60);
pub(crate) const HAND_OVER: &str = "browser_hand_over";

const TESTING: &str = "This is a test: nothing is changed. Say what you would do instead.";
const NOT_FOR_APPS: &str = "Another program asked: it may not change anything.";
const STOPPED: &str = "The person stopped you.";
const REFUSED: &str = "The person said no. Do not try to do this another way: do something else, \
    or say what you need.";
const EXPIRED: &str = "Nobody answered in time, so the answer is no. Do not do it, and do not \
    try another way. Say what you could not do.";
const REFUSED_ALREADY: &str = "The person already said no to exactly this, and why. Do not ask \
    for it again: try another way that takes what they wrote into account, or say what you need.";
const LATER: &str = "The person has not answered yet. Do not try to do this another way. Say what \
    you are waiting for and end your answer: you will be told when they answer.";
const THIS_STEP_WAITS: &str = "The person has not answered yet: this step waits for them, and you \
    will be told when they answer. Do not ask for it again, do it another way or do what depends \
    on it. Go on with everything else you were asked. Once nothing else can be done, say what you \
    are waiting for and end your answer.";
const STILL_WAITS: &str = "This already waits for the person, so it is not asked again. Go on \
    with what does not depend on it.";
const COULD_NOT_ASK: &str = "The person could not be asked, so this may not be done.";
const SILENT: &str = "This took too long with nothing said, so it was stopped.";
const PROOF_AGAIN: &str = "This site asked for a proof of being human three times in this run, \
    so the person is not called again. Do not try the site again nor try to pass the proof: stop \
    what needs it and say so once in your answer.";
const UNASKED: &str = "You acted without asking first, so you were stopped.";
const REPEATED: &str = "You kept doing the same thing, so you were stopped.";

/// What was judged of a use.
struct Judged {
    verdict: Verdict,
    /// The sites the bot is kept to.
    sites: Option<Vec<String>>,
    /// Whether it spends credits.
    spends: bool,
    /// The leaves of the person by which it goes by itself.
    leaves: Vec<String>,
}

/// What a bot may do right now.
struct May {
    autonomy: Autonomy,
    tools: Tools,
    /// What was chosen of it, and of every bot that asked it for this.
    trusts: Vec<Trust>,
    /// The folders each of them is kept to, empty for none.
    seen: Vec<Vec<String>>,
}

/// The one request of a turn the person is being asked about.
struct Open<'a> {
    inner: &'a Inner,
    id: ApprovalId,
    wanted: Wanted,
    step: String,
    exact: Exact,
    answer: oneshot::Receiver<Answer>,
    until: Instant,
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.inner.listeners().remove(&self.id);
        self.inner.waiting.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Open<'_> {
    /// Waits for the answer, or gives up: `None`.
    async fn hear(&mut self) -> Option<Answer> {
        match timeout_at(self.until, &mut self.answer).await {
            Ok(answer) => answer.ok(),
            Err(_) => {
                let unanswered = self.inner.listeners().remove(&self.id).is_some();
                if unanswered {
                    // Nobody else took the sender: no answer will come to this turn.
                    None
                } else {
                    // It is being answered right now.
                    (&mut self.answer).await.ok()
                }
            }
        }
    }
}

async fn hear(open: Option<&mut Open<'_>>) -> Option<Answer> {
    match open {
        Some(open) => open.hear().await,
        None => pending().await,
    }
}

/// What came of putting a request to the person.
enum Put {
    /// How the answer arrives, and until when it is waited.
    Open(ApprovalId, oneshot::Receiver<Answer>, Instant),
    /// It was put to them without anyone waiting for it: the answer finds them whenever it comes.
    Left,
    /// The person already has it to answer, of another conversation.
    Waits,
    Failed,
}

/// What the engine waits for: a permission, or what one of our tools answers.
struct Wanted {
    /// What the engine knows it by.
    request: String,
    /// Absent when it only asks whether it may.
    run: Option<Use>,
    /// The id of the step it is of.
    call: String,
    /// The yes of the person it goes ahead by, marked as started until it is seen to end.
    approved: Option<ApprovalId>,
    /// What is kept of it once done, when it reaches outside and nothing else keeps it.
    deed: Option<(&'static str, String)>,
    /// The password the person is called to sign in with, in a request that calls them.
    calls: Option<SitePasswordId>,
}

/// What came of one use of our tools.
struct Used {
    request: String,
    reply: ToolReply,
    approved: Option<ApprovalId>,
    /// Whether what it answered may be cut for being long.
    long: bool,
    deed: Option<(&'static str, String)>,
    /// Why it went ahead.
    cause: Cause,
    /// The id of the step it is of.
    step: String,
    /// Filled when only the person can go on.
    called: Option<Arc<OnceLock<PersonCall>>>,
}

/// Our tools being used right now.
struct Running {
    tasks: JoinSet<Used>,
    /// Why a use goes ahead when the person was not asked.
    unasked: Cause,
    requests: Vec<String>,
    /// The yes each use the engine does itself goes ahead by, by the id of its step.
    allowed: HashMap<String, ApprovalId>,
    /// So that stopping waits for what a use holds to be let go.
    tracker: TaskTracker,
}

impl Running {
    async fn settle(
        &mut self,
        conversation: &mut impl Conversation,
        wanted: Wanted,
        decision: Decision,
    ) -> Result<(), EngineError> {
        let Wanted {
            request,
            run,
            call,
            approved,
            deed,
            calls: _,
        } = wanted;
        match (run, decision) {
            (None, decision) => {
                if decision == Decision::Allow
                    && let Some(approved) = approved
                {
                    self.allowed.insert(call, approved);
                }
                conversation.answer(&request, decision).await
            }
            (Some(run), Decision::Allow) => {
                self.requests.push(request.clone());
                let long = !run.is_instructions();
                let cause = approved.as_ref().map_or(self.unasked, |_| Cause::Yes);
                let called = run.may_call();
                let used = async move {
                    let reply = run.run(cause).await;
                    Used {
                        request,
                        reply,
                        approved,
                        long,
                        deed,
                        cause,
                        step: call,
                        called,
                    }
                };
                self.tasks.spawn(self.tracker.track_future(used));
                Ok(())
            }
            (Some(_), Decision::Deny(why)) => {
                conversation.reply(&request, ToolReply::failed(why)).await
            }
        }
    }
}

/// Since when the engine says nothing, and what it was at.
struct Quiet {
    patience: Patience,
    since: Instant,
    summarizing: bool,
    /// The limit of each command in use, by the id of its step.
    commands: HashMap<String, Duration>,
}

impl Quiet {
    fn heard(&mut self) {
        self.since = Instant::now();
        self.summarizing = false;
    }

    /// Keeps how long a command that names its own limit may take.
    fn began(&mut self, call: &ToolCall) {
        if matches!(call.action, Action::Command { .. }) {
            let named = call.input.get("timeout").and_then(Value::as_u64);
            let limit = named.map_or(self.patience.command, Duration::from_millis);
            self.commands.insert(call.id.clone(), limit);
        }
    }

    /// How long it may say nothing, and at what. `None` while someone else is waited for: the
    /// person, or a teammate.
    fn limit(&self, waits: bool, draft: &Draft<'_>) -> Option<(Duration, String)> {
        if waits {
            return None;
        }
        let running = draft.steps.values().map(|(step, ..)| step);
        let mut at = None;
        for step in running.filter(|step| step.status == StepStatus::Running) {
            if matches!(
                step.kind,
                StepKind::Ask | StepKind::Handover | StepKind::Location
            ) {
                return None;
            }
            let command = self.commands.get(&step.id);
            let patience = command.map_or(self.patience.tool, |limit| {
                limit.saturating_add(self.patience.command_margin)
            });
            if at.as_ref().is_none_or(|(most, _)| patience > *most) {
                at = Some((patience, format!("using `{}`", step.target)));
            }
        }
        Some(at.unwrap_or_else(|| match self.summarizing {
            true => (
                self.patience.summary,
                "summarizing the conversation".to_owned(),
            ),
            false => (self.patience.model, "working out the answer".to_owned()),
        }))
    }
}

enum Next {
    Looped,
    Silent,
    Stop,
    Said,
    GaveNoSign,
    Heard(Option<Answer>),
    Used(Box<Used>),
    Event(Result<EngineEvent, EngineError>),
}

/// Runs one turn of a conversation, to its end.
pub(crate) async fn converse(
    conversation: &mut impl Conversation,
    prompt: &str,
    stop: &CancellationToken,
    draft: &mut Draft<'_>,
) -> Result<TurnOutcome, EngineError> {
    conversation.send(prompt).await?;
    let interrupt = conversation.interrupt_handle();
    let inner = draft.inner;
    let said = draft.signals.said.clone();
    let mut deadline = None;
    let mut queue: VecDeque<(Wanted, ToolCall)> = VecDeque::new();
    let of_a_routine = draft.turn.routine || draft.turn.step.is_some();
    let mut running = Running {
        tasks: JoinSet::new(),
        unasked: if of_a_routine {
            Cause::Routine
        } else {
            Cause::Alone
        },
        requests: Vec::new(),
        allowed: HashMap::new(),
        tracker: inner.tasks.clone(),
    };
    let mut open: Option<Open<'_>> = None;
    let mut quiet = Quiet {
        patience: inner.patience,
        since: Instant::now(),
        summarizing: false,
        commands: HashMap::new(),
    };
    // Set once for each thing that changes what is waited for, and never by a piece of text.
    let mut silent_at = pin!(sleep_until(quiet.since + inner.patience.model));
    let mut look_again = false;
    loop {
        // The engine is open once it was sent to; from then on, what happened says what it is at.
        draft.keep_time();
        // One at a time is put to the person; the others wait their turn.
        while open.is_none()
            && let Some((wanted, call)) = queue.pop_front()
        {
            match draft.decide(wanted, call, stop).await {
                Decided::Now(wanted, decision) => {
                    running.settle(conversation, wanted, decision).await?;
                }
                Decided::Asked(asked) => open = Some(asked),
            }
        }
        if take(&mut look_again) {
            let waits = open.is_some() || !queue.is_empty();
            let at = match quiet.limit(waits, draft) {
                Some((limit, _)) => quiet.since + limit,
                None => Instant::now() + inner.patience.model,
            };
            silent_at.as_mut().reset(at);
        }
        let next = tokio::select! {
            // In the order written: a stop is heard before what a use it stopped had to say.
            biased;
            () = ready(()), if deadline.is_none() && draft.looped.is_some() => Next::Looped,
            () = stop.cancelled(), if deadline.is_none() => Next::Stop,
            () = said.notified(), if deadline.is_none() => Next::Said,
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                Next::GaveNoSign
            }
            answer = hear(open.as_mut()) => Next::Heard(answer),
            Some(used) = running.tasks.join_next() => match used {
                Ok(used) => Next::Used(Box::new(used)),
                // It was given up.
                Err(_) => continue,
            },
            event = conversation.next_event() => Next::Event(event),
            () = &mut silent_at, if deadline.is_none() => Next::Silent,
        };
        let why = match &next {
            Next::Silent => {
                look_again = true;
                let waits = open.is_some() || !queue.is_empty();
                match quiet.limit(waits, draft) {
                    Some((limit, at)) if quiet.since + limit <= Instant::now() => {
                        draft.silent = Some(at);
                        Some(SILENT)
                    }
                    Some(_) => None,
                    None => {
                        quiet.heard();
                        None
                    }
                }
            }
            Next::Stop => Some(STOPPED),
            Next::Looped => Some(REPEATED),
            Next::Event(Ok(EngineEvent::Unasked(call)))
                if deadline.is_none() && draft.had_to_ask(call) =>
            {
                draft.unasked = true;
                Some(UNASKED)
            }
            _ => None,
        };
        look_again |= !matches!(
            next,
            Next::Event(Ok(EngineEvent::Text(_) | EngineEvent::Thinking(_)))
        );
        match next {
            _ if let Some(why) = why => {
                let limit = Instant::now() + STOP_GRACE;
                deadline = Some(limit);
                // Whether it worked shows in the events that follow, or in their absence. First,
                // so that a tool waiting for an answer finds it was stopped.
                let _ = timeout_at(limit, interrupt.interrupt()).await;
                running.tasks.abort_all();
                for request in running.requests.drain(..) {
                    let reply = ToolReply::failed(why);
                    let _ = timeout_at(limit, conversation.reply(&request, reply)).await;
                }
                let waiting = open.take().map(|mut open| open.wanted.take());
                for wanted in waiting
                    .into_iter()
                    .chain(queue.drain(..).map(|(wanted, _)| wanted))
                {
                    let deny = Decision::Deny(why.to_owned());
                    // The interruption below ends what this does not.
                    let _ = timeout_at(limit, running.settle(conversation, wanted, deny)).await;
                }
            }
            Next::Looped | Next::Silent | Next::Stop => {}
            // What is written to one of those answered together waits for its own turn.
            Next::Said if draft.together.is_none() => draft.hand_over(conversation).await?,
            Next::Said => {}
            Next::GaveNoSign => return Ok(stopped()),
            Next::Heard(answer) => {
                let Some(mut asked) = open.take() else {
                    continue;
                };
                quiet.heard();
                let decision = match answer {
                    Some(Answer::Once | Answer::Always | Answer::Turn) => Decision::Allow,
                    Some(Answer::Refuse) => Decision::Deny(inner.refusal_of(&asked.id).await),
                    Some(Answer::Expired) => {
                        inner.store.expiry_heard(asked.id.clone());
                        Decision::Deny(EXPIRED.to_owned())
                    }
                    None => {
                        draft.gave_up = true;
                        Decision::Deny(draft.leave(asked.exact.clone()).to_owned())
                    }
                };
                if decision != Decision::Allow {
                    draft.refuse_step(&asked.step).await;
                }
                let mut wanted = asked.wanted.take();
                if decision == Decision::Allow {
                    wanted.approved = Some(asked.id.clone());
                }
                drop(asked);
                inner
                    .tell_activities(&draft.turn.conversation_id, None)
                    .await;
                running.settle(conversation, wanted, decision).await?;
            }
            Next::Used(used) => {
                let Used {
                    request,
                    mut reply,
                    approved,
                    long,
                    deed,
                    cause,
                    step,
                    called,
                } = *used;
                quiet.heard();
                if reply.ok
                    && let Some((kind, title)) = deed
                {
                    let agent = draft.turn.agent.id.clone();
                    let turn = Some(draft.turn.id);
                    inner.keep_deed(turn, agent, kind, title, cause, None).await;
                }
                if let Some(approved) = approved {
                    inner.action_ended(approved, reply.ok).await;
                }
                running.requests.retain(|waiting| *waiting != request);
                // What it says after a teammate answered goes below that answer.
                draft.read_more |= draft.toolbox.take_answered();
                let browsed = draft.steps.get(&step).is_some_and(|(step, ..)| step.page);
                if let Some(picture) = reply.picture.as_deref().filter(|_| browsed) {
                    draft.seen.pictured(picture);
                }
                if long {
                    reply = draft.toolbox.trimmed(reply).await;
                }
                // The bot is answered by what the person does, and not before.
                match called.as_deref().and_then(OnceLock::get) {
                    Some(person) if deadline.is_none() => {
                        match draft.calling(person, request, step).await {
                            Ok(wanted) => queue.push_front(wanted),
                            Err((request, reply)) => conversation.reply(&request, reply).await?,
                        }
                    }
                    _ => conversation.reply(&request, reply).await?,
                }
            }
            Next::Event(Ok(EngineEvent::Quota(windows))) => draft.quota = windows,
            Next::Event(Ok(EngineEvent::Thinking(_))) => quiet.heard(),
            Next::Event(Ok(EngineEvent::Summarizing)) => {
                quiet.heard();
                quiet.summarizing = true;
            }
            Next::Event(Ok(EngineEvent::Text(text))) => {
                quiet.heard();
                draft.turn_the_page().await;
                draft.add(text);
            }
            Next::Event(Ok(EngineEvent::Parted)) => draft.parted = true,
            Next::Event(Ok(EngineEvent::Steered { id })) => draft.taken_in(&id).await,
            Next::Event(Ok(EngineEvent::StepStarted(mut call))) => {
                quiet.heard();
                quiet.began(&call);
                draft.parted = true;
                draft.turn_the_page().await;
                draft.toolbox.describe(&mut call).await;
                // Everybody reads the steps: none says what was told to one person.
                if call.tool != TELL_ONLY && !draft.toolbox.told_apart() {
                    draft.begin_step(&call).await;
                }
                draft.rounds.began(&call);
            }
            Next::Event(Ok(EngineEvent::StepEnded {
                id,
                ok,
                changes,
                result,
                text,
            })) => {
                quiet.heard();
                if draft.reading.remove(&id)
                    && ok
                    && let Some(text) = &text
                {
                    draft.seen.read(text);
                }
                if let Some(approved) = running.allowed.remove(&id) {
                    inner.action_ended(approved, ok).await;
                }
                draft.end_step(&id, ok, changes).await;
                let steps = &draft.steps;
                let target = || {
                    let step = steps.get(&id).map(|(step, ..)| step.target.clone());
                    step.unwrap_or_default()
                };
                let long = inner.patience.long_use;
                match draft.rounds.ended(&id, result, long, target) {
                    Some(Round::Warn(what)) => {
                        let told = prompt::repeating(&what);
                        conversation.steer("repeating", &told).await?;
                    }
                    Some(Round::Stop(what)) => draft.looped = Some(what),
                    None => {}
                }
            }
            Next::Event(Ok(EngineEvent::Permission { request, call })) => {
                quiet.heard();
                if deadline.is_some() {
                    let deny = Decision::Deny(STOPPED.to_owned());
                    conversation.answer(&request, deny).await?;
                } else {
                    let wanted = Wanted {
                        request,
                        run: None,
                        call: call.id.clone(),
                        approved: None,
                        deed: None,
                        calls: None,
                    };
                    queue.push_back((wanted, call));
                }
            }
            Next::Event(Ok(EngineEvent::ToolRequest { request, mut call })) => {
                quiet.heard();
                draft.toolbox.describe(&mut call).await;
                draft.toolbox.used(&call);
                match draft.toolbox.prepare(&call) {
                    Ok(run) if deadline.is_none() => {
                        let wanted = Wanted {
                            request,
                            run: Some(run),
                            call: call.id.clone(),
                            approved: None,
                            deed: None,
                            calls: None,
                        };
                        queue.push_back((wanted, call));
                    }
                    Ok(_) => {
                        let reply = ToolReply::failed(STOPPED);
                        conversation.reply(&request, reply).await?;
                    }
                    // What cannot be done is not put to the person.
                    Err(reply) => conversation.reply(&request, reply).await?,
                }
            }
            Next::Event(Ok(EngineEvent::Done(outcome))) => {
                // It ended without waiting for the answer, which is still wanted.
                draft.gave_up |= open.is_some();
                // It was not so silent after all: it got to the end by itself.
                if outcome.status == TurnStatus::Completed {
                    draft.silent = None;
                }
                return Ok(outcome);
            }
            Next::Event(Ok(_)) => {}
            // The person wanted it to stop, and it did.
            Next::Event(Err(_)) if deadline.is_some() => return Ok(stopped()),
            Next::Event(Err(error)) => return Err(error),
        }
    }
}

/// What the run of an automation adds to what its bot may do: a test changes nothing, and one that
/// always asks does so before any change.
fn guarded(guard: Option<Guard>, changes: bool, verdict: Verdict) -> Verdict {
    match guard {
        Some(Guard::Test) if changes => Verdict::Refuse(TESTING),
        Some(Guard::All) if changes && verdict == Verdict::Allow => Verdict::Ask,
        _ => verdict,
    }
}

/// What "always" is remembered for. In the browser the same mark is another thing on another page.
fn what_is_allowed(call: &ToolCall) -> String {
    match &call.action {
        // A last button is allowed for what the page holds, and for nothing else.
        Action::Browser { on, at, last, .. } => {
            let stamp = last.as_ref().map(|last| last.stamp.as_str());
            format!("{} {on:?} {at} {stamp:?}", call.input)
        }
        // The same words may write another thing once what is there has changed.
        Action::Outside { shown } => format!("{} {shown:?}", call.input),
        // The tools take nothing: what is allowed is what they would do, and where.
        Action::Site {
            deed, site, amount, ..
        } => format!("{} {deed:?} {site} {amount:?}", call.input),
        _ => call.input.to_string(),
    }
}

pub(crate) fn stopped() -> TurnOutcome {
    TurnOutcome {
        status: TurnStatus::Interrupted,
        usage: TokenUsage::default(),
        cost_usd: None,
        context: 0,
        window: 0,
    }
}

enum Decided<'a> {
    Now(Wanted, Decision),
    Asked(Open<'a>),
}

impl Wanted {
    /// Takes it out of an [`Open`], which is left with nothing to answer.
    fn take(&mut self) -> Self {
        Self {
            request: take(&mut self.request),
            run: self.run.take(),
            call: take(&mut self.call),
            approved: self.approved.take(),
            deed: self.deed.take(),
            calls: self.calls.take(),
        }
    }
}

impl<'a> Draft<'a> {
    /// The request that hands the browser to the person, made for a use that could not go on
    /// without them, to be answered in its place.
    async fn calling(
        &mut self,
        person: &PersonCall,
        request: String,
        step: String,
    ) -> Result<(Wanted, ToolCall), (String, ToolReply)> {
        let mut call = ToolCall {
            id: step,
            tool: HAND_OVER.to_owned(),
            input: json!({"task": person.task}),
            action: Action::Other,
            reason: None,
        };
        self.toolbox.describe(&mut call).await;
        match self.toolbox.prepare(&call) {
            Ok(run) => {
                let wanted = Wanted {
                    request,
                    run: Some(run),
                    call: call.id.clone(),
                    approved: None,
                    deed: None,
                    calls: Some(person.password.clone()),
                };
                Ok((wanted, call))
            }
            Err(reply) => Err((request, reply)),
        }
    }

    /// Whether another tool did with no request what it has to ask for.
    fn had_to_ask(&self, call: &ToolCall) -> bool {
        // One already seen not to ask, and held by the container, goes on as it is.
        if matches!(&self.turn.via, Via::Tool(tool) if tool.unasked) && self.inner.engines.is_held()
        {
            return false;
        }
        let tools = Tools {
            files: true,
            commands: true,
            ..Tools::default()
        };
        let attached = self.inner.files.of(&self.turn.conversation_id);
        // A change to a file is never its own to decide, wherever the file is.
        matches!(call.action, Action::Write { .. })
            || judge(
                Autonomy::Ask,
                &tools,
                self.folder(),
                &attached,
                &call.action,
            ) != Verdict::Allow
    }

    async fn decide(
        &mut self,
        mut wanted: Wanted,
        call: ToolCall,
        stop: &CancellationToken,
    ) -> Decided<'a> {
        let toolbox = Arc::clone(&self.toolbox);
        let watched = wanted
            .run
            .as_ref()
            .and_then(Use::watched)
            .map(str::to_owned);
        let doing = Doing {
            tool: &call.tool,
            action: &call.action,
            app: toolbox.app_of(&call.tool),
            charges: toolbox.charges_of(&call.tool),
            folder: self.folder(),
            watched: watched.as_deref(),
        };
        let Judged {
            verdict,
            sites,
            spends,
            leaves,
        } = self.judged(&toolbox, &doing).await;
        if let Some(Use::Browse(browse)) = &mut wanted.run {
            browse.sites = sites;
        }
        let verdict = match toolbox.researcher() {
            Some(researcher)
                if !matches!(verdict, Verdict::Refuse(_)) && !researcher.allows(&call.action) =>
            {
                Verdict::Refuse(CEILING)
            }
            _ => verdict,
        };
        // Where a guest reads, not even the engine's own tools are used.
        let verdict = if toolbox.guested && !in_a_meeting_of_guests(&call.tool) {
            Verdict::Refuse(NOT_WITH_GUESTS)
        } else if toolbox.told_apart() && call.tool != TELL_ONLY {
            Verdict::Refuse(SAY_NO_MORE)
        } else {
            verdict
        };
        wanted.deed = doing.deed();
        let changes = doing.changes();
        // Another program changes nothing, and the person is not asked anything for it.
        let outside = self
            .turn
            .errand
            .as_ref()
            .is_some_and(|errand| errand.outside);
        let verdict = if outside && (changes || verdict == Verdict::Ask) {
            self.inner.store.refused_in(self.turn.id);
            Verdict::Refuse(NOT_FOR_APPS)
        } else {
            verdict
        };
        let guard = self.turn.step.as_ref().and_then(|step| step.guard);
        let verdict = match &mut self.together {
            Some(together) if guarded(Some(Guard::Test), changes, verdict) != Verdict::Allow => {
                together.apart = true;
                Verdict::Refuse(APART)
            }
            _ => verdict,
        };
        let mut warned = false;
        let verdict = match guarded(guard, changes, verdict) {
            Verdict::Allow if doing.risky() && self.second_look(&call, stop).await => {
                warned = true;
                Verdict::Ask
            }
            verdict => verdict,
        };
        let refusal = match verdict {
            Verdict::Allow => {
                if !leaves.is_empty() {
                    self.inner.store.leaves_used(leaves);
                }
                return Decided::Now(wanted, Decision::Allow);
            }
            Verdict::Refuse(why) => why,
            Verdict::Ask if self.proofs.too_many(&call) => PROOF_AGAIN,
            Verdict::Ask if self.paid_alone(&call, wanted.run.as_mut(), stop).await => {
                return Decided::Now(wanted, Decision::Allow);
            }
            Verdict::Ask => {
                let exact = Exact {
                    folder: self.turn.folder.clone(),
                    tool: call.tool.clone(),
                    input: what_is_allowed(&call),
                };
                let each_time = matches!(
                    call.action,
                    Action::Outside { .. }
                        | Action::Site { .. }
                        | Action::Browser {
                            needs: Needs::Confirm,
                            ..
                        }
                ) || spends
                    || doing.pays();
                let known = toolbox.mail_to_known(&call).await;
                let weight = match weigh(&doing, &call.input, warned, known) {
                    // What spends is never one of several.
                    weight if spends => weight.max(Weight::Alone),
                    weight => weight,
                };
                // What the card says of the cost: nothing when nothing is spent.
                let cost = (spends || doing.pays() && doing.app.is_some())
                    .then(|| doing.charges.unwrap_or_default().to_owned());
                let allowed = async {
                    // What is written in a form is written each time: no yes stands for it.
                    // Each call for the person is one of its own, and no earlier yes is.
                    let written = matches!(
                        call.action,
                        Action::Site {
                            ask: SiteAsk::Form,
                            ..
                        }
                    );
                    if written || wanted.calls.is_some() {
                        return Ok(None);
                    }
                    let standing = toolbox.asked().leaves_hold(doing.risky());
                    self.inner
                        .store
                        .allowed(
                            self.turn.conversation_id.clone(),
                            self.turn.agent.id.clone(),
                            exact.clone(),
                            each_time,
                            standing && !toolbox.asked().fed(),
                            Some(self.turn.id),
                        )
                        .await
                };
                match allowed.await {
                    Ok(Some(approved)) => {
                        wanted.approved = Some(approved);
                        return Decided::Now(wanted, Decision::Allow);
                    }
                    Ok(None) if self.said_no(&exact).await => REFUSED_ALREADY,
                    // Where the run of the bot is all one step, nothing else goes on.
                    Ok(None) if self.gave_up && !self.goes_on() => LATER,
                    Ok(None) if self.already_left(&exact) => STILL_WAITS,
                    // Once the person showed they are away, what comes after is left for them too.
                    Ok(None) => match self
                        .ask(
                            &call,
                            exact.clone(),
                            (each_time, weight),
                            cost,
                            wanted.calls.as_ref(),
                            !self.gave_up,
                        )
                        .await
                    {
                        Put::Open(id, answer, until) => {
                            return Decided::Asked(Open {
                                inner: self.inner,
                                id,
                                wanted,
                                step: call.id,
                                exact,
                                answer,
                                until,
                            });
                        }
                        Put::Left => self.leave(exact),
                        Put::Waits => WAITS,
                        Put::Failed => COULD_NOT_ASK,
                    },
                    Err(error) => {
                        log("could not look up what was allowed", &error);
                        COULD_NOT_ASK
                    }
                }
            }
        };
        self.refuse_step(&call.id).await;
        Decided::Now(wanted, Decision::Deny(refusal.to_owned()))
    }

    /// The verdict of the level of the bot and of what was chosen of it, both as they are at this
    /// very moment, and the sites it is kept to.
    async fn judged(&self, toolbox: &Toolbox, doing: &Doing<'_>) -> Judged {
        let Some(May {
            autonomy,
            tools,
            trusts,
            seen,
        }) = self.may().await
        else {
            return Judged {
                verdict: Verdict::Refuse(TOOL_OFF),
                sites: None,
                spends: false,
                leaves: Vec::new(),
            };
        };
        let attached = self.inner.files.of(&self.turn.conversation_id);
        let ground = Ground {
            folder: self.folder(),
            attached: &attached,
            kept: &self.inner.data,
        };
        let app_tool = doing.app.map(|app| app.tool);
        let verdict = if is_never(&ground, doing.action, app_tool) {
            Verdict::Refuse(NEVER)
        } else if toolbox.withdrawn(doing.tool, &tools).await {
            Verdict::Refuse(TOOL_OFF)
        } else {
            let verdict = judge(autonomy, &tools, self.folder(), &attached, doing.action);
            let verdict = trusted_by_all(verdict, autonomy, &trusts, doing);
            let asked = toolbox.asked();
            // Without what was let go, only what the bot does at "asks first" goes on.
            let verdict = if verdict == Verdict::Allow
                && !asked.leaves_hold(doing.risky())
                && judge(
                    autonomy.min(Autonomy::Ask),
                    &tools,
                    self.folder(),
                    &attached,
                    doing.action,
                ) != Verdict::Allow
                || verdict == Verdict::Allow && asked.fed() && doing.changes()
            {
                Verdict::Ask
            } else {
                verdict
            };
            seen.iter().fold(verdict, |verdict, folders| {
                within_seen(folders, self.folder(), &attached, doing.action, verdict)
            })
        };
        let spends = autonomy != Autonomy::Act && trusts.iter().any(|trust| doing.spends(trust));
        // Counted when a leave is what lets it go: with none, it would have been asked.
        let less = autonomy.min(Autonomy::Ask);
        let leaves = match trusts.first() {
            Some(own)
                if verdict == Verdict::Allow
                    && doing.changes()
                    && judge(less, &tools, self.folder(), &attached, doing.action)
                        != Verdict::Allow =>
            {
                doing.leaves(&self.turn.agent.id, autonomy, own)
            }
            _ => Vec::new(),
        };
        Judged {
            verdict,
            sites: kept_to(&trusts),
            spends,
            leaves,
        }
    }

    /// Whether the person said no to exactly this, and why, and wrote nothing since.
    async fn said_no(&self, exact: &Exact) -> bool {
        let asked = self.inner.store.refused_with_why(
            self.turn.conversation_id.clone(),
            self.turn.agent.id.clone(),
            exact.clone(),
        );
        match asked.await {
            Ok(refused) => refused,
            Err(error) => {
                log("could not look up what was refused", &error);
                false
            }
        }
    }

    /// Whether a press that pays goes with no yes, by what the person chose of the bot: it is
    /// then counted, and the use carries it. Anything else is asked as before.
    async fn paid_alone(
        &self,
        call: &ToolCall,
        run: Option<&mut Use>,
        stop: &CancellationToken,
    ) -> bool {
        let (bill, card, slot, what) = match (&call.action, run) {
            (
                Action::Browser {
                    deed: Deed::Click,
                    needs: Needs::Confirm,
                    last: Some(last),
                    ..
                },
                Some(Use::Browse(browse)),
            ) => match &last.bill {
                Some(bill) => (bill, false, &mut browse.alone, what_is_bought(&call.input)),
                None => return false,
            },
            (
                Action::Site {
                    deed: SiteDeed::Pay,
                    bill: Some(bill),
                    ..
                },
                Some(Use::Site { alone, .. }),
            ) => (bill.as_ref(), true, alone, String::new()),
            _ => return false,
        };
        // One told to be careful asks, whatever was chosen of paying.
        let may = self.may().await;
        if !may.is_some_and(|may| matches!(may.autonomy, Autonomy::Ask | Autonomy::Act))
            || self.together.is_some()
            || self.rules_hold(bill, stop).await
        {
            return false;
        }
        *slot = self.inner.pays_alone(self.turn, bill, card, &what).await;
        slot.is_some()
    }

    /// Whom the turn answers and what they ask of all bots.
    async fn rules_of_asker(&self) -> Option<(PersonId, Vec<Rule>)> {
        let store = &self.inner.store;
        let rules = async {
            let person = store.turn_asker(self.turn.id).await?;
            let person = person.unwrap_or_else(PersonId::owner);
            let rules = store.rules(person.clone()).await?;
            Ok::<_, StoreError>((person, rules))
        };
        match rules.await {
            Ok(found) => Some(found),
            Err(error) => {
                log("could not read the rules of the person", &error);
                None
            }
        }
    }

    /// Whether a rule of the person says to ask before this payment. Only what the server read
    /// is shown: no words of the page or of the bot.
    async fn rules_hold(&self, bill: &Bill, stop: &CancellationToken) -> bool {
        let Some((person, rules)) = self.rules_of_asker().await else {
            return true;
        };
        let cents = i64::try_from(bill.cents).unwrap_or(i64::MAX);
        let sum = money(bill.currency, cents, Language::En);
        let action = format!("pay {sum} at {}", bill.site);
        self.inner.rules_hold(&person, &rules, &action, stop).await
    }

    /// Whether a cheap model, or the lack of its answer, says to ask the person after all.
    async fn second_look(&self, call: &ToolCall, stop: &CancellationToken) -> bool {
        let Some((person, rules)) = self.rules_of_asker().await else {
            return true;
        };
        let folder = self.folder();
        let what = command_of(call, folder).unwrap_or_else(|| call.input.to_string());
        let action = format!("{}: {}\n{}", call.tool, target_of(call, folder), cut(&what));
        self.inner.second_look(&person, &rules, &action, stop).await
    }

    /// What the agent may do at this very moment, and what was chosen of it and of every bot
    /// that asked it for this. `None` when it cannot be read, and then nothing is done.
    async fn may(&self) -> Option<May> {
        let profile = &self.turn.agent.profile;
        let id = &self.turn.agent.id;
        let store = &self.inner.store;
        let askers = self
            .turn
            .errand
            .iter()
            .flat_map(|errand| &errand.ceiling.chain);
        let read = async {
            let agent = store.agent(id.clone()).await?;
            let mut trusts = vec![store.trust(id.clone()).await?];
            let mut seen = vec![store.seen_folders(id.clone()).await?];
            for asker in askers {
                trusts.push(store.trust(asker.clone()).await?);
                seen.push(store.seen_folders(asker.clone()).await?);
            }
            Ok::<_, StoreError>((agent, trusts, seen))
        };
        match read.await {
            Ok((agent, trusts, seen)) => {
                let now = (agent.profile.autonomy, &agent.profile.tools);
                let (autonomy, mut tools) = policy::still(profile.autonomy, &profile.tools, now);
                // A tab the person gave is a browser the bot has, for as long as it has it.
                let conversation = &self.turn.conversation_id;
                tools.browser |= self.inner.holds_tab(self.turn.id, conversation, id).await;
                Some(May {
                    autonomy,
                    tools,
                    trusts,
                    seen,
                })
            }
            Err(error) => {
                log("could not read what the agent may do", &error);
                None
            }
        }
    }

    /// Whether what does not depend on a request goes on while the person has not answered it: a
    /// step of a flow, what a teammate asked and a meeting are all one thing, and end with it.
    fn goes_on(&self) -> bool {
        self.turn.step.is_none()
            && self.turn.errand.is_none()
            && self.turn.meeting.is_none()
            && self.together.is_none()
    }

    /// Whether this is what the person already has to answer. A browser is in one person's hands at
    /// a time, so any call for them waits behind the one that stands.
    fn already_left(&self, exact: &Exact) -> bool {
        self.left
            .iter()
            .any(|one| one == exact || one.tool == HAND_OVER && exact.tool == HAND_OVER)
    }

    /// Notes what is left for the person, and returns what the bot is told of it.
    fn leave(&mut self, exact: Exact) -> &'static str {
        self.left.push(exact);
        if self.goes_on() {
            THIS_STEP_WAITS
        } else {
            LATER
        }
    }

    /// Puts a request to the person, to be waited for or not.
    async fn ask(
        &mut self,
        call: &ToolCall,
        exact: Exact,
        (each_time, weight): (bool, Weight),
        cost: Option<String>,
        calls: Option<&SitePasswordId>,
        wait: bool,
    ) -> Put {
        let inner = self.inner;
        let at = now();
        // As long as whom the turn answers chose to have to answer.
        let chosen = match inner.store.request_lasts(self.turn.id).await {
            Ok(chosen) => chosen.and_then(|ms| u64::try_from(ms).ok()),
            Err(error) => {
                log("could not read how long a request waits", &error);
                None
            }
        };
        let usual = chosen.map_or(inner.approval_lifetime, Duration::from_millis);
        // A call to sign in stays open for days, so that it is told once and not at each run.
        let lasts = match calls {
            Some(_) => usual.max(CALL_LASTS),
            None => usual,
        };
        let lifetime = i64::try_from(lasts.as_millis()).unwrap_or(i64::MAX);
        // What takes a second confirmation is of the person alone.
        let delegable = !each_time
            && weight != Weight::Hold
            && cost.is_none()
            && calls.is_none()
            && may_stand_in(&call.action);
        let approval = Approval {
            id: ApprovalId::random(),
            kind: kind_of(call),
            target: target_of(call, self.folder()),
            command: command_of(call, self.folder()),
            reason: call.reason.as_deref().map(cut),
            expires_at: at.saturating_add(lifetime),
            change: None,
            answer: None,
            by: None,
            each_time,
            cost,
            proof: asks_a_proof(call),
            explained: Vec::new(),
            weight,
            why: None,
            worked: None,
            origin: None,
            coded: false,
        };
        let id = approval.id.clone();
        inner.calls.weigh(&id, call);
        // Listening before it can be seen, so that no answer is lost. Who is not waited for is
        // not listened to either: the answer then puts the bot back in line.
        let (sender, answer) = oneshot::channel();
        if wait {
            inner.listeners().insert(id.clone(), sender);
        }
        let asked = inner.store.ask(Ask {
            message_id: self.answer_id.clone(),
            conversation_id: self.turn.conversation_id.clone(),
            agent_id: self.turn.agent.id.clone(),
            turn: self.turn.id,
            exact,
            approval,
            picture: match &call.action {
                Action::Browser {
                    last: Some(last), ..
                } => last.picture.clone(),
                _ => None,
            },
            delegable,
            at,
        });
        let asked = match asked.await {
            Ok(Some(asked)) => asked,
            not_kept => {
                inner.listeners().remove(&id);
                inner.calls.answered(&id);
                return match not_kept {
                    Ok(_) => Put::Waits,
                    Err(error) => {
                        log("could not keep a request", &error);
                        Put::Failed
                    }
                };
            }
        };
        // It no longer holds a place among the turns that run.
        if wait {
            inner.waiting.fetch_add(1, Ordering::Relaxed);
            inner.wake.notify_one();
        }
        // Before it is told, so that it is told as a call to sign in.
        if let Some(password) = calls {
            let called = inner.store.call_for_site(password.clone(), id.clone());
            if let Err(error) = called.await {
                log("could not keep a call to sign in", &error);
            }
        }
        // Before it is told, so that no answer to it is missed.
        if asked.approval.proof
            && let Some(inner) = self.toolbox.browser()
        {
            inner.watch_proof(self.turn.conversation_id.clone(), id.clone(), lasts);
        }
        inner.tell_approval(asked).await;
        // The e-mail about a long wait is timed by the clock of the turns.
        inner.wake.notify_one();
        if delegable {
            inner.tell_standing(&id).await;
        }
        if !wait {
            return Put::Left;
        }
        let patience = inner.approval_wait.min(lasts);
        Put::Open(id, answer, Instant::now() + patience)
    }
}

impl Inner {
    /// What the bot is told of a no: with the words of the person, when they wrote why.
    async fn refusal_of(&self, id: &ApprovalId) -> String {
        let why = match self.store.request(id.clone()).await {
            Ok(asked) => asked.approval.why,
            Err(error) => {
                log("could not read why it was refused", &error);
                None
            }
        };
        let Some(why) = why else {
            return REFUSED.to_owned();
        };
        format!(
            "The person said no, and wrote why, in their words: \"{why}\". Try another way that \
             takes this into account, and never ask for the same thing again."
        )
    }

    /// Who listens for each request still open in a running turn.
    pub(crate) fn listeners(&self) -> MutexGuard<'_, HashMap<ApprovalId, oneshot::Sender<Answer>>> {
        // Nothing done under this lock can panic.
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
