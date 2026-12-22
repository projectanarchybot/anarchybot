//! A turn as it happens: what the engine says goes to the answer, and what it wants to do is
//! allowed, refused or put to the person, who is waited for with the process alive.

use std::{
    collections::{HashMap, VecDeque},
    future::pending,
    sync::{MutexGuard, PoisonError, atomic::Ordering},
    time::Duration,
};

use anarchy_engine::{
    Action, Conversation, Decision, EngineError, EngineEvent, TokenUsage, ToolCall, ToolReply,
    TurnOutcome, TurnStatus,
};
use anarchy_store::{Answer, Approval, ApprovalId, Ask, Exact, Guard};
use tokio::{
    sync::oneshot,
    task::JoinSet,
    time::{Instant, sleep_until, timeout_at},
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{
    Inner, log, now,
    policy::{Verdict, judge},
    steps::{command_of, cut, kind_of, target_of},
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
}

/// Our tools being used right now.
#[derive(Default)]
struct Running {
    tasks: JoinSet<(String, ToolReply)>,
    requests: Vec<String>,
    /// So that stopping waits for what a use holds to be let go.
    tracker: TaskTracker,
}

impl Running {
    async fn settle(
        &mut self,
        conversation: &mut impl Conversation,
        Wanted { request, run }: Wanted,
        decision: Decision,
    ) -> Result<(), EngineError> {
        match (run, decision) {
            (None, decision) => conversation.answer(&request, decision).await,
            (Some(run), Decision::Allow) => {
                self.requests.push(request.clone());
                let used = async move { (request, run.run().await) };
                self.tasks.spawn(self.tracker.track_future(used));
                Ok(())
            }
            (Some(_), Decision::Deny(why)) => {
                conversation.reply(&request, ToolReply::failed(why)).await
            }
        }
    }
}

enum Next {
    Stop,
    Said,
    GaveNoSign,
    Heard(Option<Answer>),
    Used(String, ToolReply),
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
    loop {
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
                Ok((request, reply)) => Next::Used(request, reply),
                // It was given up.
                Err(_) => continue,
            },
            event = conversation.next_event() => Next::Event(event),
        };
        match next {
            Next::Stop => {
                let limit = Instant::now() + STOP_GRACE;
                deadline = Some(limit);
                // Whether it worked shows in the events that follow, or in their absence. First,
                // so that a tool waiting for an answer finds it was stopped.
                let _ = timeout_at(limit, interrupt.interrupt()).await;
                running.tasks.abort_all();
                for request in running.requests.drain(..) {
                    let reply = ToolReply::failed(STOPPED);
                    let _ = timeout_at(limit, conversation.reply(&request, reply)).await;
                }
                let waiting = open.take().map(|mut open| open.wanted.take());
                for wanted in waiting
                    .into_iter()
                    .chain(queue.drain(..).map(|(wanted, _)| wanted))
                {
                    let deny = Decision::Deny(STOPPED.to_owned());
                    // The interruption below ends what this does not.
                    let _ = timeout_at(limit, running.settle(conversation, wanted, deny)).await;
                }
            }
            Next::Said => draft.hand_over(conversation).await?,
            Next::GaveNoSign => return Ok(stopped()),
            Next::Heard(answer) => {
                let Some(mut asked) = open.take() else {
                    continue;
                };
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
                let wanted = asked.wanted.take();
                drop(asked);
                inner
                    .tell_activities(&draft.turn.conversation_id, None)
                    .await;
                running.settle(conversation, wanted, decision).await?;
            }
            Next::Used(request, reply) => {
                running.requests.retain(|waiting| *waiting != request);
                // What it says after a teammate answered goes below that answer.
                draft.read_more |= draft.toolbox.take_answered();
                conversation.reply(&request, reply).await?;
            }
            Next::Event(Ok(EngineEvent::Quota(windows))) => draft.quota = windows,
            Next::Event(Ok(EngineEvent::Text(text))) => {
                draft.turn_the_page().await;
                draft.add(text);
            }
            Next::Event(Ok(EngineEvent::Steered { id })) => draft.taken_in(&id).await,
            Next::Event(Ok(EngineEvent::StepStarted(mut call))) => {
                draft.turn_the_page().await;
                draft.toolbox.describe(&mut call).await;
                draft.begin_step(&call).await;
            }
            Next::Event(Ok(EngineEvent::StepEnded { id, ok, changes })) => {
                draft.end_step(&id, ok, changes).await;
            }
            Next::Event(Ok(EngineEvent::Permission { request, call })) => {
                if deadline.is_some() {
                    let deny = Decision::Deny(STOPPED.to_owned());
                    conversation.answer(&request, deny).await?;
                } else {
                    queue.push_back((Wanted { request, run: None }, call));
                }
            }
            Next::Event(Ok(EngineEvent::ToolRequest { request, mut call })) => {
                draft.toolbox.describe(&mut call).await;
                match draft.toolbox.prepare(&call) {
                    Ok(run) if deadline.is_none() => {
                        let wanted = Wanted {
                            request,
                            run: Some(run),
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
        _ => call.input.to_string(),
    }
}

pub(crate) fn stopped() -> TurnOutcome {
    TurnOutcome {
        status: TurnStatus::Interrupted,
        usage: TokenUsage::default(),
        cost_usd: None,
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
            request: std::mem::take(&mut self.request),
            run: self.run.take(),
        }
    }
}

impl<'a> Draft<'a> {
    async fn decide(&mut self, wanted: Wanted, call: ToolCall) -> Decided<'a> {
        let profile = &self.turn.agent.profile;
        let attached = self.inner.files.of(&self.turn.conversation_id);
        let verdict = judge(
            profile.autonomy,
            &profile.tools,
            self.folder(),
            &attached,
            &call.action,
        );
        let guard = self.turn.step.as_ref().and_then(|step| step.guard);
        let refusal = match guarded(guard, &call, verdict) {
            Verdict::Allow => return Decided::Now(wanted, Decision::Allow),
            Verdict::Refuse(why) => why,
            Verdict::Ask => {
                let exact = Exact {
                    folder: self.turn.folder.clone(),
                    tool: call.tool.clone(),
                    input: what_is_allowed(&call),
                };
                let allowed = self.inner.store.allowed(
                    self.turn.conversation_id.clone(),
                    self.turn.agent.id.clone(),
                    exact.clone(),
                    matches!(call.action, Action::Outside { .. }),
                );
                match allowed.await {
                    Ok(true) => return Decided::Now(wanted, Decision::Allow),
                    Ok(false) if self.gave_up => LATER,
                    Ok(false) => match self.ask(&call, exact).await {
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
            kind: kind_of(&call.action),
            target: target_of(call, self.folder()),
            command: command_of(call, self.folder()),
            reason: call.reason.as_deref().map(cut),
            expires_at: at.saturating_add(lifetime),
            answer: None,
            by: None,
        };
        let id = approval.id.clone();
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
