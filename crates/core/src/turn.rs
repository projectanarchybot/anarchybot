use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use anarchy_engine::{EngineError, FailureKind as EngineFailure, TurnFailure, TurnStatus};
use anarchy_store::{
    ConversationId, Engine, Failure, FailureKind, MessageId, Next, Profile, StartedTurn, Step,
    StoreError, TurnEnd, TurnResult, Usage,
};
use tokio::{
    task::JoinSet,
    time::{interval, sleep},
};
use tokio_util::sync::CancellationToken;

use crate::{
    Activity, ActivityState, Event, Inner,
    engines::Answer,
    log,
    notices::Happened,
    now, prices,
    prompt::{prompt, with_answers},
    toolbox::Toolbox,
};

/// How much of an answer a crash may lose.
const SAVE_EVERY: Duration = Duration::from_secs(1);
const TIDY_EVERY: Duration = Duration::from_secs(60);
/// So that one that cannot be ended is not tried without rest.
const SOONEST_EXPIRY: Duration = Duration::from_millis(50);

/// Starts turns as they come and as others end, until told to stop.
pub(crate) async fn schedule(inner: Arc<Inner>, stop: CancellationToken) {
    let mut running = JoinSet::new();
    let mut tidy = interval(TIDY_EVERY);
    loop {
        // A turn that waits for the person does not take the place of another.
        while running
            .len()
            .saturating_sub(inner.waiting.load(Ordering::Relaxed))
            < inner.turns_at_once
        {
            match inner.next_turn().await {
                Ok(Some(turn)) => {
                    let inner = Arc::clone(&inner);
                    running.spawn(async move { inner.run(turn).await });
                }
                Ok(None) => break,
                // Tried again at the next sign of life, or in a minute.
                Err(error) => {
                    log("could not take a turn out of the queue", &error);
                    break;
                }
            }
        }
        let expiry = inner.until_expiry().await;
        tokio::select! {
            () = stop.cancelled() => break,
            () = sleep(expiry.unwrap_or_default()), if expiry.is_some() => inner.expire().await,
            () = inner.wake.notified() => {}
            Some(result) = running.join_next() => {
                if let Err(error) = result {
                    log("a turn did not end as it should", &error);
                }
            }
            _ = tidy.tick() => inner.engines.tidy(),
        }
    }
    // The next start sorts out whatever is cut here.
    running.shutdown().await;
}

/// The answer as it arrives: told at once, saved from time to time.
pub(crate) struct Draft<'a> {
    pub(crate) inner: &'a Inner,
    pub(crate) turn: &'a StartedTurn,
    text: String,
    /// Absent while nothing was saved.
    saved: Option<Instant>,
    /// The steps of the answer by id, with when each began.
    pub(crate) steps: HashMap<String, (Step, Instant)>,
    /// The person did not answer in time: the answer ends waiting for them.
    pub(crate) gave_up: bool,
    /// Our own tools this turn offers.
    pub(crate) toolbox: Arc<Toolbox>,
}

impl<'a> Draft<'a> {
    /// Where the agent of this answer works.
    pub(crate) fn folder(&self) -> &'a Path {
        Path::new(&self.turn.folder)
    }

    pub(crate) fn add(&mut self, text: String) {
        self.text.push_str(&text);
        self.inner.tell(Event::Text {
            conversation_id: self.turn.conversation_id.clone(),
            message_id: self.turn.answer.id.clone(),
            text,
        });
        // The first piece at once: what has said something is never run again by itself.
        if self.saved.is_none_or(|saved| saved.elapsed() >= SAVE_EVERY) {
            self.inner
                .store
                .save_draft(self.turn.answer.id.clone(), self.text.clone());
            self.saved = Some(Instant::now());
        }
    }
}

impl Inner {
    async fn next_turn(&self) -> Result<Option<StartedTurn>, StoreError> {
        loop {
            let order = self.order.lock().await;
            match self.store.next_turn(MessageId::random(), now()).await? {
                Some(Next::Started(turn)) => {
                    self.tell(Event::Message {
                        conversation_id: turn.conversation_id.clone(),
                        message: turn.answer.clone(),
                    });
                    return Ok(Some(*turn));
                }
                Some(Next::OverLimit(conversation_id)) => {
                    drop(order);
                    self.tell_activities(&conversation_id, None).await;
                    self.tell(Event::Workspace);
                }
                None => return Ok(None),
            }
        }
    }

    /// How long until a request expires, when there is one.
    async fn until_expiry(&self) -> Option<Duration> {
        match self.store.next_expiry().await {
            Ok(at) => {
                let left = u64::try_from(at?.saturating_sub(now())).unwrap_or_default();
                Some(Duration::from_millis(left).max(SOONEST_EXPIRY))
            }
            Err(error) => {
                log("could not read when a request expires", &error);
                None
            }
        }
    }

    async fn run(self: &Arc<Self>, turn: StartedTurn) {
        let watch = self.watch_changes(&turn);
        let conversation_id = &turn.conversation_id;
        self.tell_activities(conversation_id, None).await;

        let stop = self.stop_signal(turn.id).await;
        let mut draft = Draft {
            inner: self,
            turn: &turn,
            text: String::new(),
            saved: None,
            steps: HashMap::new(),
            gave_up: false,
            toolbox: self.toolbox(&turn.agent, true).await,
        };
        let answer = self.answer(&turn, &stop, &mut draft).await;
        let (text, gave_up) = (draft.text, draft.gave_up);

        let at = now();
        let mut end = conclude(&turn.agent.profile, answer, text, at);
        if gave_up && end.result == TurnResult::Done {
            end.result = TurnResult::Waiting;
        }
        let done = (end.result == TurnResult::Done).then(|| Activity {
            agent_id: turn.agent.id.clone(),
            state: ActivityState::Done {
                took_ms: at - turn.answer.at,
            },
        });
        // One the person stopped, or that waits for them, is not worth a notice of its own.
        let ended = matches!(end.result, TurnResult::Done | TurnResult::Failed(_)).then(|| {
            Happened::Ended {
                conversation_id: conversation_id.clone(),
                agent_id: turn.agent.id.clone(),
                failed: end.result != TurnResult::Done,
                routine: turn.routine,
                text: end.text.clone(),
            }
        });
        let engine = turn.agent.profile.engine;
        let session = end.session.clone();
        // So that the next answer of this conversation is never told before the end of this one.
        let order = self.order.lock().await;
        let finished = self.store.finish_turn(turn.id, engine, end).await;
        self.stops.lock().await.remove(&turn.id);
        if let Ok(true) = finished {
            // Deleted while it ran: the process given back for the next turn has none to wait for.
            drop(order);
            self.engines.forget(conversation_id, session.as_slice());
            self.end_watch(watch);
            return;
        }
        if let Err(error) = finished {
            log("could not save the end of a turn", &error);
        } else if let Some(ended) = ended {
            self.notices.happened(ended);
        }
        self.tell(Event::Closed {
            conversation_id: conversation_id.clone(),
            message_id: turn.answer.id.clone(),
        });
        drop(order);
        self.end_watch(watch);
        self.tell_activities(conversation_id, done).await;
        self.tell(Event::Workspace);
    }

    async fn answer(
        &self,
        turn: &StartedTurn,
        stop: &CancellationToken,
        draft: &mut Draft<'_>,
    ) -> Result<Answer, EngineError> {
        let session = turn.session.as_deref();
        let files = self.files.of(&turn.conversation_id);
        let news = with_answers(prompt(&turn.news), &turn.answered)
            + &self.files.told(&turn.conversation_id, &turn.files, false);
        let answer = self
            .engines
            .answer(turn, session, &files, &news, stop, draft)
            .await;
        let did_something = !draft.text.is_empty() || !draft.steps.is_empty();
        if session.is_none() || !lost_session(&answer) || did_something {
            return answer;
        }
        // The tool forgot the conversation, but we did not.
        let story = match self.store.whole_story(turn.id).await {
            Ok(story) => {
                with_answers(prompt(&story), &turn.answered)
                    + &self.files.told(&turn.conversation_id, &turn.files, true)
            }
            Err(error) => {
                log("could not read the conversation again", &error);
                return answer;
            }
        };
        self.engines
            .answer(turn, None, &files, &story, stop, draft)
            .await
    }

    /// Tells what everyone in a conversation is doing, and who has just finished.
    pub(crate) async fn tell_activities(
        &self,
        conversation_id: &ConversationId,
        done: Option<Activity>,
    ) {
        let _order = self.order.lock().await;
        match self.activities(conversation_id).await {
            Ok(mut activities) => {
                if let Some(done) = done
                    // Unless it already has something else to do.
                    && activities.iter().all(|one| one.agent_id != done.agent_id)
                {
                    activities.push(done);
                }
                self.tell(Event::Activities {
                    conversation_id: conversation_id.clone(),
                    activities,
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
            EngineError::Refused {
                method: "thread/resume",
                ..
            }
        ),
    }
}

fn conclude(
    profile: &Profile,
    answer: Result<Answer, EngineError>,
    text: String,
    at: i64,
) -> TurnEnd {
    let Answer { outcome, session } = match answer {
        Ok(answer) => answer,
        Err(error) => {
            let failure = Failure {
                kind: FailureKind::Other,
                message: error.to_string(),
            };
            return TurnEnd {
                at,
                text,
                result: TurnResult::Failed(failure),
                session: None,
                usage: Usage::default(),
            };
        }
    };
    let count = |tokens: u64| i64::try_from(tokens).unwrap_or(i64::MAX);
    let estimated = outcome.cost_usd.is_none() && profile.engine == Engine::Codex;
    let usage = Usage {
        input: count(outcome.usage.input),
        cached_input: count(outcome.usage.cached_input),
        output: count(outcome.usage.output),
        cost_usd: outcome
            .cost_usd
            .or_else(|| estimated.then(|| prices::estimate(&profile.model, outcome.usage))),
        estimated,
    };
    let (result, session) = match outcome.status {
        TurnStatus::Completed => (TurnResult::Done, session),
        TurnStatus::Interrupted => (TurnResult::Stopped, session),
        // The request may not have entered the session, so it goes again next time.
        TurnStatus::Failed(failure) => (TurnResult::Failed(translate(failure)), None),
    };
    TurnEnd {
        at,
        text,
        result,
        session,
        usage,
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
    }
}
