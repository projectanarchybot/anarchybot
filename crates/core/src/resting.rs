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
use anarchy_store::{
    ConversationId, Engine, LONGEST_SUMMARY, Notes, PersonId, Resting, Room, StartedTurn,
    StoreError, Summary, TurnResult, Via,
};
use tokio::time::timeout;

use crate::{Core, CoreError, Event, Inner, log, notices::Happened, now, turn::usage_of};

const ASK: &str = "This conversation has gone quiet. Write the notes you would need to take it up \
    again later, for yourself: what is being worked on, what was found out, what is still open, and \
    the names, numbers and dates that matter. Write them in the \
    language the person writes in, as they will read and may correct them. What you did and what the person answered are kept \
    apart, so do not retell them at length. Use no tool. At most 600 words. Then write a line \
    with only === FOR THE PERSON ===, and after it, for the person to read on coming back, at \
    most two short sentences in the language they write in, plain and without formatting: what \
    was settled and what is still open.";

/// What separates the notes from what the person reads of them.
const FOR_THE_PERSON: &str = "=== FOR THE PERSON ===";
/// Longer than two short lines is not what was asked for.
const RECAP_CHARS: usize = 240;

fn millis(time: Duration) -> i64 {
    i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
}

impl Core {
    /// How much of what a bot reads at once a conversation takes; `None` when no engine told it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn room(&self, conversation_id: ConversationId) -> Result<Option<Room>, CoreError> {
        Ok(self.inner.store.room(conversation_id).await?)
    }

    /// What stands for the older part of a conversation for this person, when there is something.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn summary(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
    ) -> Result<Option<Summary>, CoreError> {
        Ok(self.inner.store.summary(conversation_id, person).await?)
    }

    /// Keeps the summary as the person wrote it, which no later one takes away.
    ///
    /// # Errors
    ///
    /// Fails when it is empty or too long, or there is no summary to correct.
    pub async fn correct_summary(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        text: String,
    ) -> Result<(), CoreError> {
        let text = text.trim();
        if text.is_empty() || text.len() > LONGEST_SUMMARY {
            return Err(CoreError::Invalid("the summary is empty or too long"));
        }
        let store = &self.inner.store;
        Ok(store
            .correct_summary(conversation_id, person, text.to_owned())
            .await?)
    }

    /// Has the older part of a conversation summarized, once nobody works in it.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing of it that can be summarized.
    pub async fn summarize_now(&self, conversation_id: ConversationId) -> Result<(), CoreError> {
        if !self.inner.store.ask_summary(conversation_id).await? {
            return Err(CoreError::Invalid("there is nothing to summarize"));
        }
        self.inner.wake.notify_one();
        Ok(())
    }
}

impl Inner {
    /// When a turn that ended leaves its conversation to be summarized, if it stays quiet.
    pub(crate) fn summarize_at(
        &self,
        turn: &StartedTurn,
        result: &TurnResult,
        (context, window): (u64, u64),
        at: i64,
    ) -> Option<i64> {
        let subscription = matches!(&turn.via, Via::Account(account)
            if account.key.is_none() && !account.id.is_included());
        let pays = subscription
            && turn.agent.profile.engine == Engine::Claude
            && !self.unkept.has(&turn.conversation_id)
            && turn.errand.is_none()
            && turn.step.is_none()
            && *result == TurnResult::Done
            && context >= self.summaries.least_tokens;
        // Four fifths full, it is due: better while it rests than when the person comes back.
        let due = window > 0 && context.saturating_mul(5) >= window.saturating_mul(4);
        let after = if due {
            self.summaries.due_after
        } else {
            self.summaries.after
        };
        pays.then(|| at.saturating_add(millis(after)))
    }

    /// When the next one is due. Not while one is being written: its end wakes the clock.
    pub(crate) async fn next_resting(&self) -> Result<Option<i64>, StoreError> {
        if self.pause.on() || self.summarizing.load(Ordering::Acquire) {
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
        let usage = usage_of(Engine::Claude, model, &resting.via, &outcome, None);
        self.store
            .keep_summary(
                resting.conversation_id,
                resting.agent.id,
                resting.used_at,
                notes,
                usage,
            )
            .await?;
        self.spent(usage.cost_usd);
        Ok(())
    }

    /// Tells the notices and the screens what something outside of a turn cost.
    pub(crate) fn spent(&self, cost_usd: Option<f64>) {
        if let Some(cost) = cost_usd.filter(|cost| *cost > 0.0) {
            self.notices.happened(Happened::Spent(cost));
            self.tell(Event::Workspace);
        }
    }

    /// Asks a copy of the session for its notes, with no tool allowed. `None` when the account
    /// is gone.
    async fn write_notes(
        self: &Arc<Self>,
        resting: &Resting,
    ) -> Result<Option<(Option<Notes>, TurnOutcome)>, EngineError> {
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
                    return Ok(Some((whole.then(|| apart(&notes)), outcome)));
                }
                _ => {}
            }
        }
    }
}

fn apart(written: &str) -> Notes {
    let (own, rest) = written.split_once(FOR_THE_PERSON).unwrap_or((written, ""));
    let lines: Vec<&str> = rest
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(2)
        .collect();
    let recap: String = lines.join(" ").chars().take(RECAP_CHARS).collect();
    Notes {
        own: own.trim_end().to_owned(),
        recap: Some(recap).filter(|recap| !recap.is_empty()),
    }
}
