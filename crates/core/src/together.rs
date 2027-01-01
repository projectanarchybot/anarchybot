//! Routines of one agent whose time came together, answered in one request: each answer under a
//! line nothing else could write, and each kept in the conversation of its routine. When they
//! cannot be told apart, or one of them would ask or change something, each runs by itself.

use std::{fmt::Write, iter::once, sync::Arc};

use anarchy_engine::EngineError;
use anarchy_store::{MessageId, StartedTurn, Times, TurnEnd, TurnResult, Usage};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use crate::{
    Activity, ActivityState, Event, Inner, engines::Answer, log, notices::Happened, now, prompt,
    turn::conclude,
};

/// What a routine that only tells news answers when there is none.
const NOTHING: &str = "NOTHING";

/// What the agent is told when it would ask or change something while answering several.
pub(crate) const APART: &str = "Nothing can be changed or asked while several requests are \
    answered together. End your answer now.";

/// The routines a turn answers together.
pub(crate) struct Together {
    /// The line that opens each answer, the turn's own first.
    marks: Vec<String>,
    /// What stops each of the others.
    stops: Vec<CancellationToken>,
    /// Passes a stop of any of them to the request they share. Ended with this.
    _watching: JoinSet<()>,
    /// Something was wanted that only a turn of its own may do.
    pub(crate) apart: bool,
}

impl Together {
    /// What is told of the requests, in the place of one, each with what was `found` for it.
    pub(crate) fn prompt(&self, turn: &StartedTurn, found: &[String]) -> String {
        let mut told = format!(
            "{} requests came due at the same time, none about the others. Answer each by itself, \
             as if it were the only one. Before each answer write, alone on its line, the line \
             shown above its request; write nothing before the first. For one marked (news only) \
             with nothing to tell, write only {NOTHING} under its line. You cannot change anything \
             or ask the person anything now.",
            self.marks.len()
        );
        let all = self.marks.iter().zip(once(turn).chain(&turn.joined));
        for (at, (mark, one)) in all.enumerate() {
            let news_only = if one.only_news { " (news only)" } else { "" };
            let found = found.get(at).map_or("", String::as_str);
            let asked = prompt::prompt(&one.news);
            // Writing to a string never fails.
            let _ = write!(told, "\n\n{mark}{news_only}\n{asked}{found}");
        }
        told
    }

    /// The answer of each, when every line is there once and in order, with something under it.
    fn split<'a>(&self, answer: &'a str) -> Option<Vec<&'a str>> {
        split(&self.marks, answer)
    }
}

fn split<'a>(marks: &[String], answer: &'a str) -> Option<Vec<&'a str>> {
    let mut found = Vec::with_capacity(marks.len());
    for mark in marks {
        let mut places = answer.match_indices(mark.as_str());
        let (at, _) = places.next()?;
        if places.next().is_some() || found.last().is_some_and(|(_, end)| at < *end) {
            return None;
        }
        found.push((at, at + mark.len()));
    }
    let ends = found
        .iter()
        .skip(1)
        .map(|(at, _)| *at)
        .chain([answer.len()]);
    found
        .iter()
        .zip(ends)
        .map(|((_, start), end)| Some(answer[*start..end].trim()).filter(|part| !part.is_empty()))
        .collect()
}

/// The part of what was spent that goes to one of `count`, the first taking what does not divide.
fn share(usage: &Usage, count: usize, index: usize) -> Usage {
    let parts = i64::try_from(count).unwrap_or(1).max(1);
    let of = |all: i64| all / parts + if index == 0 { all % parts } else { 0 };
    Usage {
        input: of(usage.input),
        cached_input: of(usage.cached_input),
        output: of(usage.output),
        cost_usd: usage
            .cost_usd
            .map(|cost| cost / f64::from(u32::try_from(count).unwrap_or(1).max(1))),
        estimated: usage.estimated,
    }
}

impl Inner {
    /// What a turn that answers several is run with. `group` is what stops the request.
    pub(crate) async fn together(
        &self,
        turn: &StartedTurn,
        group: &CancellationToken,
    ) -> Option<Together> {
        if turn.joined.is_empty() {
            return None;
        }
        let mut stops = Vec::with_capacity(turn.joined.len());
        let mut watching = JoinSet::new();
        for one in &turn.joined {
            let stop = self.signals(one.id).await.stop;
            let (group, heard) = (group.clone(), stop.clone());
            watching.spawn(async move {
                heard.cancelled().await;
                group.cancel();
            });
            stops.push(stop);
            self.tell(Event::Message {
                conversation_id: one.conversation_id.clone(),
                message: Box::new(one.answer.clone()),
            });
            self.tell_activities(&one.conversation_id, None).await;
        }
        let marks = once(turn)
            .chain(&turn.joined)
            .map(|_| format!("=== answer {} ===", MessageId::random()))
            .collect();
        Some(Together {
            marks,
            stops,
            _watching: watching,
            apart: false,
        })
    }

    /// Gives each its answer, or puts them back in line to answer one by one.
    /// `stopped` is whether the person stopped the one of the turn itself.
    pub(crate) async fn end_together(
        self: &Arc<Self>,
        lead: &StartedTurn,
        together: Together,
        stopped: bool,
        answer: Result<Answer, EngineError>,
        text: String,
        spent: Times,
    ) {
        let at = now();
        let listed = self.engines.catalog.of_service(&lead.agent.profile.model);
        let end = conclude(lead, answer, text, at, listed.as_ref());
        // The session holds every one of them, so none goes on from it.
        self.engines
            .forget(&lead.conversation_id, end.session.as_slice());
        let turns: Vec<&StartedTurn> = once(lead).chain(&lead.joined).collect();
        let answers = (end.result == TurnResult::Done && !together.apart)
            .then(|| together.split(&end.text))
            .flatten();
        let Some(answers) = answers else {
            let stopped = once(stopped).chain(together.stops.iter().map(|one| one.is_cancelled()));
            self.part_ways(&turns, stopped.collect(), end.usage, at)
                .await;
            return;
        };
        let count = turns.len();
        for (index, (turn, text)) in turns.into_iter().zip(answers).enumerate() {
            let end = TurnEnd {
                // One request for several conversations says nothing of the room of each.
                context: 0,
                window: 0,
                at,
                text: text.to_owned(),
                result: TurnResult::Done,
                session: None,
                briefing: None,
                summarize_at: None,
                usage: share(&end.usage, count, index),
                retried: false,
                down: None,
                spent,
            };
            self.end_part(turn, end).await;
        }
    }

    async fn end_part(self: &Arc<Self>, turn: &StartedTurn, mut end: TurnEnd) {
        let conversation_id = &turn.conversation_id;
        let mut quiet = None;
        if turn.only_news && end.text == NOTHING {
            match self.store.go_quiet(turn.id).await {
                Ok(task) => {
                    quiet = Some(task);
                    end.text.clear();
                }
                Err(error) => log("could not note a run with nothing to tell", &error),
            }
        }
        let text = end.text.clone();
        let (cost, at) = (end.usage.cost_usd.unwrap_or_default(), end.at);
        let order = self.order.lock().await;
        let finished = self
            .store
            .finish_turn(turn.id, turn.agent.profile.engine, end)
            .await;
        self.signals.lock().await.remove(&turn.id);
        self.ended.send_replace(());
        match finished {
            // Deleted while it ran.
            Ok(true) => return,
            Err(error) => log("could not save the end of a turn", &error),
            Ok(false) => {
                let ended = match self.gave_up_routine(turn, true).await {
                    Some(gave_up) => Some(gave_up),
                    None => quiet.is_none().then(|| Happened::Ended {
                        conversation_id: conversation_id.clone(),
                        agent_id: turn.agent.id.clone(),
                        failed: false,
                        routine: true,
                        text: text.clone(),
                        made: Vec::new(),
                    }),
                };
                let spent = (cost > 0.0).then_some(Happened::Spent(cost));
                for happened in ended.into_iter().chain(spent) {
                    self.notices.happened(happened);
                }
            }
        }
        // Nothing of it was told while it was written.
        if !text.is_empty() {
            self.tell(Event::Text {
                conversation_id: conversation_id.clone(),
                message_id: turn.answer.id.clone(),
                text,
            });
        }
        self.tell(Event::Closed {
            conversation_id: conversation_id.clone(),
            message_id: turn.answer.id.clone(),
            next: None,
            spent: None,
            took_ms: None,
        });
        drop(order);
        if let Some(task) = quiet {
            self.take_away(conversation_id, vec![task, turn.answer.id.clone()])
                .await;
        }
        self.rescheduled.notify_one();
        let done = Activity {
            agent_id: turn.agent.id.clone(),
            state: ActivityState::Done {
                took_ms: at - turn.answer.at,
            },
        };
        self.tell_activities(conversation_id, Some(done)).await;
        self.tell(Event::Workspace);
    }

    async fn part_ways(&self, turns: &[&StartedTurn], stopped: Vec<bool>, spent: Usage, at: i64) {
        let ids = turns.iter().map(|turn| turn.id).zip(stopped).collect();
        if let Err(error) = self.store.part_ways(ids, spent, at).await {
            // The next start of the server sorts them out.
            log("could not put back turns answered together", &error);
        }
        for turn in turns {
            self.signals.lock().await.remove(&turn.id);
            self.tell(Event::Gone {
                conversation_id: turn.conversation_id.clone(),
                message_id: turn.answer.id.clone(),
            });
            self.tell_activities(&turn.conversation_id, None).await;
        }
        self.ended.send_replace(());
        self.wake.notify_one();
        self.tell(Event::Workspace);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_told_apart_only_when_every_line_is_there_once() {
        let marks = vec!["== a ==".to_owned(), "== b ==".to_owned()];

        let parts = split(&marks, "Sure.\n== a ==\nPaid.\n== b ==\nDue friday.\n");

        assert_eq!(parts, Some(vec!["Paid.", "Due friday."]));
        for tangled in [
            "== a ==\nPaid.",
            "== b ==\nDue.\n== a ==\nPaid.",
            "== a ==\nPaid.\n== a ==\nAgain.\n== b ==\nDue.",
            "== a ==\n== b ==\nDue.",
        ] {
            assert_eq!(split(&marks, tangled), None, "{tangled}");
        }
    }
}
