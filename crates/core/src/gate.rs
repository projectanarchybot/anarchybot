//! A turn as it happens: what the engine says goes to the answer, and what it wants to do is
//! allowed, refused or put to the person, who is waited for with the process alive.

use std::{
    collections::{HashMap, VecDeque},
    future::pending,
    sync::{MutexGuard, PoisonError, atomic::Ordering},
    time::Duration,
};

use anarchy_engine::{
    Action, Conversation, Decision, EngineError, EngineEvent, TokenUsage, ToolCall, TurnOutcome,
    TurnStatus,
};
use anarchy_store::{Answer, Approval, ApprovalId, Ask, Exact};
use tokio::{
    sync::oneshot,
    time::{Instant, sleep_until, timeout_at},
};
use tokio_util::sync::CancellationToken;

use crate::{
    Inner, log, now,
    policy::{Verdict, judge},
    steps::{cut, kind_of, target_of},
    turn::Draft,
};

/// How long an engine has to stop by itself. After that, it is dropped.
const STOP_GRACE: Duration = Duration::from_secs(5);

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
    /// What the engine knows it by.
    request: String,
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

enum Next {
    Stop,
    GaveNoSign,
    Heard(Option<Answer>),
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
    let mut deadline = None;
    let mut queue = VecDeque::new();
    let mut open: Option<Open<'_>> = None;
    loop {
        // One at a time is put to the person; the others wait their turn.
        while open.is_none()
            && let Some((request, call)) = queue.pop_front()
        {
            match draft.decide(request, call).await {
                Decided::Now(request, decision) => {
                    conversation.answer(&request, decision).await?;
                }
                Decided::Asked(asked) => open = Some(asked),
            }
        }
        let next = tokio::select! {
            () = stop.cancelled(), if deadline.is_none() => Next::Stop,
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                Next::GaveNoSign
            }
            answer = hear(open.as_mut()) => Next::Heard(answer),
            event = conversation.next_event() => Next::Event(event),
        };
        match next {
            Next::Stop => {
                let limit = Instant::now() + STOP_GRACE;
                deadline = Some(limit);
                // Whether it worked shows in the events that follow, or in their absence. First,
                // so that a tool waiting for an answer finds it was stopped.
                let _ = timeout_at(limit, interrupt.interrupt()).await;
                let waiting = open.take().map(|open| open.request.clone());
                for request in waiting
                    .into_iter()
                    .chain(queue.drain(..).map(|(request, _)| request))
                {
                    let deny = Decision::Deny(STOPPED.to_owned());
                    // The interruption below ends what this does not.
                    let _ = timeout_at(limit, conversation.answer(&request, deny)).await;
                }
            }
            Next::GaveNoSign => return Ok(stopped()),
            Next::Heard(answer) => {
                let Some(asked) = open.take() else {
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
                let request = asked.request.clone();
                drop(asked);
                inner
                    .tell_activities(&draft.turn.conversation_id, None)
                    .await;
                conversation.answer(&request, decision).await?;
            }
            Next::Event(Ok(EngineEvent::Text(text))) => draft.add(text),
            Next::Event(Ok(EngineEvent::StepStarted(call))) => draft.begin_step(&call).await,
            Next::Event(Ok(EngineEvent::StepEnded { id, ok, changes })) => {
                draft.end_step(&id, ok, changes).await;
            }
            Next::Event(Ok(EngineEvent::Permission { request, call })) => {
                if deadline.is_some() {
                    let deny = Decision::Deny(STOPPED.to_owned());
                    conversation.answer(&request, deny).await?;
                } else {
                    queue.push_back((request, call));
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

pub(crate) fn stopped() -> TurnOutcome {
    TurnOutcome {
        status: TurnStatus::Interrupted,
        usage: TokenUsage::default(),
        cost_usd: None,
    }
}

enum Decided<'a> {
    Now(String, Decision),
    Asked(Open<'a>),
}

impl<'a> Draft<'a> {
    async fn decide(&mut self, request: String, call: ToolCall) -> Decided<'a> {
        let profile = &self.turn.agent.profile;
        let attached = self.inner.files.of(&self.turn.conversation_id);
        let verdict = judge(
            profile.autonomy,
            profile.tools,
            self.folder(),
            &attached,
            &call.action,
        );
        let refusal = match verdict {
            Verdict::Allow => return Decided::Now(request, Decision::Allow),
            Verdict::Refuse(why) => why,
            Verdict::Ask => {
                let exact = Exact {
                    folder: self.turn.folder.clone(),
                    tool: call.tool.clone(),
                    input: call.input.to_string(),
                };
                let allowed = self.inner.store.allowed(
                    self.turn.conversation_id.clone(),
                    self.turn.agent.id.clone(),
                    exact.clone(),
                );
                match allowed.await {
                    Ok(true) => return Decided::Now(request, Decision::Allow),
                    Ok(false) if self.gave_up => LATER,
                    Ok(false) => match self.ask(&call, exact).await {
                        Some((id, answer, until)) => {
                            return Decided::Asked(Open {
                                inner: self.inner,
                                id,
                                request,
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
        Decided::Now(request, Decision::Deny(refusal.to_owned()))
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
            command: matches!(call.action, Action::Command { .. })
                .then(|| target_of(call, self.folder())),
            reason: call.reason.as_deref().map(cut),
            expires_at: at.saturating_add(lifetime),
            answer: None,
        };
        let id = approval.id.clone();
        // Listening before it can be seen, so that no answer is lost.
        let (sender, answer) = oneshot::channel();
        inner.listeners().insert(id.clone(), sender);
        let asked = inner.store.ask(Ask {
            message_id: self.turn.answer.id.clone(),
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
