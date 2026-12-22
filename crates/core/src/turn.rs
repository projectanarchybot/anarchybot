use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_engine::{EngineError, FailureKind as EngineFailure, TurnFailure, TurnStatus};
use anarchy_store::{
    ConversationId, Failure, FailureKind, MessageId, StartedTurn, StoreError, TurnEnd, TurnResult,
    Usage,
};
use tokio::{task::JoinSet, time::interval};
use tokio_util::sync::CancellationToken;

use crate::{Activity, ActivityState, Event, Inner, engines::Answer, now, prompt::prompt};

/// How much of an answer a crash may lose.
const SAVE_EVERY: Duration = Duration::from_secs(1);
const TIDY_EVERY: Duration = Duration::from_secs(60);

/// Starts turns as they come and as others end, until told to stop.
pub(crate) async fn schedule(inner: Arc<Inner>, stop: CancellationToken) {
    let mut running = JoinSet::new();
    let mut tidy = interval(TIDY_EVERY);
    loop {
        while running.len() < inner.turns_at_once {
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
        tokio::select! {
            () = stop.cancelled() => break,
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
struct Draft<'a> {
    inner: &'a Inner,
    turn: &'a StartedTurn,
    text: String,
    /// Absent while nothing was saved.
    saved: Option<Instant>,
}

impl Draft<'_> {
    fn add(&mut self, text: String) {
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
        let _order = self.order.lock().await;
        let turn = self.store.next_turn(MessageId::random(), now()).await?;
        if let Some(turn) = &turn {
            self.tell(Event::Message {
                conversation_id: turn.conversation_id.clone(),
                message: turn.answer.clone(),
            });
        }
        Ok(turn)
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
        };
        let answer = self.answer(&turn, &stop, &mut draft).await;
        let text = draft.text;

        let at = now();
        let end = conclude(answer, text, at);
        let done = (end.result == TurnResult::Done).then(|| Activity {
            agent_id: turn.agent.id.clone(),
            state: ActivityState::Done {
                took_ms: at - turn.answer.at,
            },
        });
        let engine = turn.agent.profile.engine;
        // So that the next answer of this conversation is never told before the end of this one.
        let order = self.order.lock().await;
        if let Err(error) = self.store.finish_turn(turn.id, engine, end).await {
            log("could not save the end of a turn", &error);
        }
        self.stops.lock().await.remove(&turn.id);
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
        let news = prompt(&turn.news) + &self.files.told(&turn.conversation_id, &turn.files, false);
        let answer = self
            .engines
            .answer(turn, session, &files, &news, stop, |text| draft.add(text))
            .await;
        if session.is_none() || !lost_session(&answer) || !draft.text.is_empty() {
            return answer;
        }
        // The tool forgot the conversation, but we did not.
        let story = match self.store.whole_story(turn.id).await {
            Ok(story) => {
                prompt(&story) + &self.files.told(&turn.conversation_id, &turn.files, true)
            }
            Err(error) => {
                log("could not read the conversation again", &error);
                return answer;
            }
        };
        self.engines
            .answer(turn, None, &files, &story, stop, |text| draft.add(text))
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

fn conclude(answer: Result<Answer, EngineError>, text: String, at: i64) -> TurnEnd {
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
    let usage = Usage {
        input: count(outcome.usage.input),
        cached_input: count(outcome.usage.cached_input),
        output: count(outcome.usage.output),
        cost_usd: outcome.cost_usd,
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

fn log(what: &str, error: &(dyn std::error::Error + 'static)) {
    tracing::error!(error, "{what}");
}
