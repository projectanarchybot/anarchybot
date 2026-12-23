//! The summary of a conversation that went quiet, written on a copy of its session while the
//! service still keeps the beginning, which it then reads at a tenth of its price. Coming back to
//! it costs the notes and the latest messages instead of the whole of it, written anew.
//!
//! A copy that reads `C` tokens and writes notes costs about `0.1C + 10k` in tokens of input, and
//! saves `2(C - 8k)` on the return, which writes what the service forgot. With one return in four
//! it pays past 35k. With Codex, and with a key, the service forgets within minutes, so nothing is
//! left to read cheaply, and nothing is summarized.

use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use anarchy_engine::{
    Conversation, Decision, EngineError, EngineEvent, ToolReply, TurnOutcome, TurnStatus,
};
use anarchy_store::{Engine, Resting, StartedTurn, StoreError, TurnResult, Via};
use tokio::time::timeout;

use crate::{Event, Inner, log, notices::Happened, now, turn::usage_of};

const ASK: &str = "This conversation has gone quiet. Write the notes you would need to take it up \
    again later, for yourself: what is being worked on, what was found out, what is still open, and \
    the names, numbers and dates that matter. What you did and what the person answered are kept \
    apart, so do not retell them at length. Use no tool. At most 600 words.";

fn millis(time: Duration) -> i64 {
    i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
}

impl Inner {
    /// When a turn that ended leaves its conversation to be summarized, if it stays quiet.
    pub(crate) fn summarize_at(
        &self,
        turn: &StartedTurn,
        result: &TurnResult,
        context: u64,
        at: i64,
    ) -> Option<i64> {
        let subscription = matches!(&turn.via, Via::Account(account) if account.key.is_none());
        let pays = subscription
            && turn.agent.profile.engine == Engine::Claude
            && !self.unkept.has(&turn.conversation_id)
            && turn.errand.is_none()
            && turn.step.is_none()
            && *result == TurnResult::Done
            && context >= self.summaries.least_tokens;
        pays.then(|| at.saturating_add(millis(self.summaries.after)))
    }

    /// When the next one is due. Not while one is being written: its end wakes the clock.
    pub(crate) async fn next_resting(&self) -> Result<Option<i64>, StoreError> {
        if self.summarizing.load(Ordering::Acquire) {
            return Ok(None);
        }
        self.store.next_resting().await
    }

    /// Writes the summary that is due, one at a time in the whole server.
    pub(crate) fn rest(self: &Arc<Self>) {
        if self.summarizing.swap(true, Ordering::AcqRel) {
            return;
        }
        let inner = Arc::clone(self);
        self.spawn(async move {
            if let Err(error) = inner.summarize().await {
                log("could not keep a summary", &error);
            }
            inner.summarizing.store(false, Ordering::Release);
            inner.wake.notify_one();
        });
    }

    async fn summarize(self: &Arc<Self>) -> Result<(), StoreError> {
        let late = millis(self.summaries.too_late);
        let Some(resting) = self.store.take_resting(now(), late).await? else {
            return Ok(());
        };
        let written = timeout(self.patience.summary, self.write_notes(&resting)).await;
        let (notes, outcome) = match written {
            Ok(Ok(Some(written))) => written,
            Ok(Ok(None)) => return Ok(()),
            // Without a summary the conversation goes on as it always did.
            Ok(Err(error)) => {
                log("could not summarize a conversation", &error);
                return Ok(());
            }
            Err(error) => {
                log("could not summarize a conversation", &error);
                return Ok(());
            }
        };
        let model = &resting.agent.profile.model;
        let usage = usage_of(Engine::Claude, model, &resting.via, &outcome);
        self.store
            .keep_summary(
                resting.conversation_id,
                resting.agent.id,
                resting.used_at,
                notes,
                usage,
            )
            .await?;
        if let Some(cost) = usage.cost_usd.filter(|cost| *cost > 0.0) {
            self.notices.happened(Happened::Spent(cost));
            self.tell(Event::Workspace);
        }
        Ok(())
    }

    /// Asks a copy of the session for its notes, with no tool allowed. `None` when the account
    /// is gone.
    async fn write_notes(
        self: &Arc<Self>,
        resting: &Resting,
    ) -> Result<Option<(Option<String>, TurnOutcome)>, EngineError> {
        let Some(access) = self.access_of(&resting.via) else {
            return Ok(None);
        };
        // The same tools as a turn, or the service would read the beginning anew.
        let toolbox = self
            .toolbox(&resting.agent, &resting.conversation_id, true, None, None)
            .await;
        let files = self.files.of(&resting.conversation_id);
        let mut conversation = self
            .engines
            .copy_of(&access, resting, &files, toolbox.offered())?;
        conversation.send(ASK).await?;
        let mut notes = String::new();
        loop {
            match conversation.next_event().await? {
                EngineEvent::Text(text) => notes.push_str(&text),
                EngineEvent::ToolRequest { request, .. } => {
                    let reply = ToolReply::failed("No tool is used here.");
                    conversation.reply(&request, reply).await?;
                }
                EngineEvent::Permission { request, .. } => {
                    let deny = Decision::Deny("No tool is used here.".to_owned());
                    conversation.answer(&request, deny).await?;
                }
                EngineEvent::Done(outcome) => {
                    let whole = outcome.status == TurnStatus::Completed && !notes.trim().is_empty();
                    return Ok(Some((whole.then_some(notes), outcome)));
                }
                _ => {}
            }
        }
    }
}
