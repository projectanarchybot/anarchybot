//! A turn as it happens: what the engine says goes to the answer, and what it wants to do is
//! allowed, refused or put to the person, who is waited for with the process alive.

use std::{
    collections::{HashMap, VecDeque},
    future::pending,
    mem::take,
    pin::pin,
    sync::{MutexGuard, PoisonError, atomic::Ordering},
    time::Duration,
};

use anarchy_engine::{
    Action, Conversation, Decision, EngineError, EngineEvent, SiteAsk, TokenUsage, ToolCall,
    ToolReply, TurnOutcome, TurnStatus,
};
use anarchy_store::{
    Answer, Approval, ApprovalId, Ask, Autonomy, Exact, Guard, StepKind, StepStatus, Tools, Via,
};
use serde_json::Value;
use tokio::{
    sync::oneshot,
    task::JoinSet,
    time::{Instant, sleep_until, timeout_at},
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{
    Inner, Patience, log, now,
    policy::{self, TOOL_OFF, Verdict, judge},
    reports::CEILING,
    steps::{command_of, cut, kind_of, target_of},
    together::APART,
    toolbox::{self, Use},
    turn::Draft,
};

/// How long an engine has to stop by itself. After that, it is dropped.
const STOP_GRACE: Duration = Duration::from_secs(5);

const TESTING: &str = "This is a test: nothing is changed. Say what you would do instead.";
const STOPPED: &str = "The person stopped you.";
const REFUSED: &str = "The person said no. Do not try to do this another way: do something else, \
    or say what you need.";
const LATER: &str = "The person has not answered yet. Do not try to do this another way. Say what \
    you are waiting for and end your answer: you will be told when they answer.";
const COULD_NOT_ASK: &str = "The person could not be asked, so this may not be done.";
const SILENT: &str = "This took too long with nothing said, so it was stopped.";
const UNASKED: &str = "You acted without asking first, so you were stopped.";

/// The one request of a turn the person is being asked about.
struct Open<'a> {
    inner: &'a Inner,
    id: ApprovalId,
    wanted: Wanted,
    step: String,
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
}

/// Our tools being used right now.
#[derive(Default)]
struct Running {
    /// With each, whether what it answered may be cut for being long.
    tasks: JoinSet<(String, ToolReply, Option<ApprovalId>, bool)>,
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
                let used = async move { (request, run.run().await, approved, long) };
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
            if matches!(step.kind, StepKind::Ask | StepKind::Handover) {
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
    Silent,
    Stop,
    Said,
    GaveNoSign,
    Heard(Option<Answer>),
    Used(String, ToolReply, Option<ApprovalId>, bool),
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
    let mut running = Running {
        tracker: inner.tasks.clone(),
        ..Running::default()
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
            match draft.decide(wanted, call).await {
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
            () = stop.cancelled(), if deadline.is_none() => Next::Stop,
            () = said.notified(), if deadline.is_none() => Next::Said,
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                Next::GaveNoSign
            }
            answer = hear(open.as_mut()) => Next::Heard(answer),
            Some(used) = running.tasks.join_next() => match used {
                Ok((request, reply, approved, long)) => Next::Used(request, reply, approved, long),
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
            Next::Silent | Next::Stop => {}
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
                    Some(Answer::Once | Answer::Always) => Decision::Allow,
                    Some(Answer::Refuse) => Decision::Deny(REFUSED.to_owned()),
                    Some(Answer::Expired) | None => {
                        draft.gave_up = true;
                        Decision::Deny(LATER.to_owned())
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
            Next::Used(request, mut reply, approved, long) => {
                quiet.heard();
                if let Some(approved) = approved {
                    inner.store.action_ended(approved);
                }
                running.requests.retain(|waiting| *waiting != request);
                // What it says after a teammate answered goes below that answer.
                draft.read_more |= draft.toolbox.take_answered();
                if long {
                    reply = draft.toolbox.trimmed(reply).await;
                }
                conversation.reply(&request, reply).await?;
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
            Next::Event(Ok(EngineEvent::Steered { id })) => draft.taken_in(&id).await,
            Next::Event(Ok(EngineEvent::StepStarted(mut call))) => {
                quiet.heard();
                quiet.began(&call);
                draft.turn_the_page().await;
                draft.toolbox.describe(&mut call).await;
                draft.begin_step(&call).await;
            }
            Next::Event(Ok(EngineEvent::StepEnded { id, ok, changes })) => {
                quiet.heard();
                if let Some(approved) = running.allowed.remove(&id) {
                    inner.store.action_ended(approved);
                }
                draft.end_step(&id, ok, changes).await;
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
                    };
                    queue.push_back((wanted, call));
                }
            }
            Next::Event(Ok(EngineEvent::ToolRequest { request, mut call })) => {
                quiet.heard();
                draft.toolbox.describe(&mut call).await;
                match draft.toolbox.prepare(&call) {
                    Ok(run) if deadline.is_none() => {
                        let wanted = Wanted {
                            request,
                            run: Some(run),
                            call: call.id.clone(),
                            approved: None,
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
fn guarded(guard: Option<Guard>, call: &ToolCall, verdict: Verdict) -> Verdict {
    let changes = match &call.action {
        Action::Read { .. } | Action::Search { .. } | Action::WebSearch { .. } => false,
        Action::Own { .. } => !toolbox::only_reads(&call.tool),
        Action::Browser { deed, .. } => deed.changes(),
        _ => true,
    };
    match guard {
        Some(Guard::Test) if changes => Verdict::Refuse(TESTING),
        Some(Guard::All) if changes && verdict == Verdict::Allow => Verdict::Ask,
        _ => verdict,
    }
}

/// What "always" is remembered for. In the browser the same mark is another thing on another page.
fn what_is_allowed(call: &ToolCall) -> String {
    match &call.action {
        Action::Browser { on, at, .. } => format!("{} {on:?} {at}", call.input),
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
        }
    }
}

impl<'a> Draft<'a> {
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

    async fn decide(&mut self, mut wanted: Wanted, call: ToolCall) -> Decided<'a> {
        let attached = self.inner.files.of(&self.turn.conversation_id);
        let verdict = match self.may().await {
            None => Verdict::Refuse(TOOL_OFF),
            Some((autonomy, tools)) => {
                if self.toolbox.withdrawn(&call.tool, &tools).await {
                    Verdict::Refuse(TOOL_OFF)
                } else {
                    judge(autonomy, &tools, self.folder(), &attached, &call.action)
                }
            }
        };
        let verdict = match self.toolbox.researcher() {
            Some(researcher)
                if !matches!(verdict, Verdict::Refuse(_)) && !researcher.allows(&call.action) =>
            {
                Verdict::Refuse(CEILING)
            }
            _ => verdict,
        };
        let guard = self.turn.step.as_ref().and_then(|step| step.guard);
        let verdict = match &mut self.together {
            Some(together) if guarded(Some(Guard::Test), &call, verdict) != Verdict::Allow => {
                together.apart = true;
                Verdict::Refuse(APART)
            }
            _ => verdict,
        };
        let refusal = match guarded(guard, &call, verdict) {
            Verdict::Allow => return Decided::Now(wanted, Decision::Allow),
            Verdict::Refuse(why) => why,
            Verdict::Ask => {
                let exact = Exact {
                    folder: self.turn.folder.clone(),
                    tool: call.tool.clone(),
                    input: what_is_allowed(&call),
                };
                let allowed = async {
                    // What is written in a form is written each time: no yes stands for it.
                    if matches!(
                        call.action,
                        Action::Site {
                            ask: SiteAsk::Form,
                            ..
                        }
                    ) {
                        return Ok(None);
                    }
                    self.inner
                        .store
                        .allowed(
                            self.turn.conversation_id.clone(),
                            self.turn.agent.id.clone(),
                            exact.clone(),
                            matches!(call.action, Action::Outside { .. } | Action::Site { .. }),
                        )
                        .await
                };
                match allowed.await {
                    Ok(Some(approved)) => {
                        wanted.approved = Some(approved);
                        return Decided::Now(wanted, Decision::Allow);
                    }
                    Ok(None) if self.gave_up => LATER,
                    Ok(None) => match self.ask(&call, exact).await {
                        Some((id, answer, until)) => {
                            return Decided::Asked(Open {
                                inner: self.inner,
                                id,
                                wanted,
                                step: call.id,
                                answer,
                                until,
                            });
                        }
                        None => COULD_NOT_ASK,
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

    /// What the agent may do at this very moment. `None` when it cannot be read, and then
    /// nothing is done.
    async fn may(&self) -> Option<(Autonomy, Tools)> {
        let profile = &self.turn.agent.profile;
        match self.inner.store.agent(self.turn.agent.id.clone()).await {
            Ok(agent) => {
                let now = (agent.profile.autonomy, &agent.profile.tools);
                Some(policy::still(profile.autonomy, &profile.tools, now))
            }
            Err(error) => {
                log("could not read what the agent may do", &error);
                None
            }
        }
    }

    /// Puts a request to the person. Returns how the answer arrives, and until when it is waited.
    async fn ask(
        &mut self,
        call: &ToolCall,
        exact: Exact,
    ) -> Option<(ApprovalId, oneshot::Receiver<Answer>, Instant)> {
        let inner = self.inner;
        let at = now();
        let lifetime = i64::try_from(inner.approval_lifetime.as_millis()).unwrap_or(i64::MAX);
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
        };
        let id = approval.id.clone();
        inner.calls.weigh(&self.turn.conversation_id, &id, call);
        // Listening before it can be seen, so that no answer is lost.
        let (sender, answer) = oneshot::channel();
        inner.listeners().insert(id.clone(), sender);
        let asked = inner.store.ask(Ask {
            message_id: self.answer_id.clone(),
            conversation_id: self.turn.conversation_id.clone(),
            agent_id: self.turn.agent.id.clone(),
            turn: self.turn.id,
            exact,
            approval,
            at,
        });
        let asked = match asked.await {
            Ok(asked) => asked,
            Err(error) => {
                log("could not keep a request", &error);
                inner.listeners().remove(&id);
                return None;
            }
        };
        // It no longer holds a place among the turns that run.
        inner.waiting.fetch_add(1, Ordering::Relaxed);
        inner.wake.notify_one();
        inner.tell_approval(asked).await;
        let wait = inner.approval_wait.min(inner.approval_lifetime);
        Some((id, answer, Instant::now() + wait))
    }
}

impl Inner {
    /// Who listens for each request still open in a running turn.
    pub(crate) fn listeners(&self) -> MutexGuard<'_, HashMap<ApprovalId, oneshot::Sender<Answer>>> {
        // Nothing done under this lock can panic.
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
