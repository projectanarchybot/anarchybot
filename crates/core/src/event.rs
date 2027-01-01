use anarchy_store::{
    Adjustment, AgentId, AgentTurn, AnswerTimes, ApartAnswer, Approval, Arrangement, Attachment,
    Background, BrowserId, Call, Card, Chosen, ConversationId, Failure, FailureKind, Meeting,
    Message, MessageId, ModelChange, PersonId, Reaction, Scheduled, ServiceOffer, Step, StepKind,
    Trip, TurnState, Unseen, VoteId,
};

use crate::{AlarmAsked, Changes, Offer, Phone};

/// Something that happened, for whoever is watching.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The projects, the agents or the list of conversations changed.
    Workspace,
    /// A person looked at a conversation, by one of their tabs.
    Looked {
        person: PersonId,
        conversation_id: ConversationId,
        viewer: u64,
    },
    /// A routine was made, changed, removed or run.
    Routines,
    /// A flow was made, changed or removed.
    Flows,
    /// An automation was made, changed, removed, run or tested.
    Automations,
    /// A page, a note or a proposal was made, changed or removed.
    Memory,
    /// A thing of the assistant was made, changed or removed.
    Items,
    /// The files of the app of files, their folders or the content of one changed.
    Files,
    /// A page was made, changed, shared or removed.
    Pages,
    /// A calendar was linked or removed, or what it holds changed.
    Calendar,
    /// An e-mail account, a draft or what waits for an answer changed, or mail arrived.
    Mail,
    /// A skill, its users or a suggestion was made, changed, read or removed.
    Skills,
    /// What a connector says of itself changed.
    Connectors,
    Message {
        conversation_id: ConversationId,
        /// Boxed: it is much larger than what any other event carries.
        message: Box<Message>,
    },
    /// A piece of an open message.
    Text {
        conversation_id: ConversationId,
        message_id: MessageId,
        text: String,
    },
    /// A step of an open message began or ended.
    Step {
        conversation_id: ConversationId,
        message_id: MessageId,
        step: Step,
    },
    /// Something was asked of the person, or a request stands otherwise now.
    Approval {
        conversation_id: ConversationId,
        message_id: MessageId,
        approval: Approval,
    },
    /// How a message of the person stands otherwise now.
    Marked {
        conversation_id: ConversationId,
        message_id: MessageId,
        answered: Option<Chosen>,
        read_by: Option<AgentId>,
    },
    /// A message was offered to be taken apart, or no longer waits for that.
    Offer {
        conversation_id: ConversationId,
        message_id: MessageId,
        offer: Offer,
    },
    /// The services offered to a person to link, as they wait in a conversation now.
    ServiceOffers {
        conversation_id: ConversationId,
        person_id: PersonId,
        offers: Vec<ServiceOffer>,
    },
    /// The conversation has another name.
    Title {
        conversation_id: ConversationId,
        title: String,
    },
    /// The conversation was deleted, with everything in it.
    Removed { conversation_id: ConversationId },
    /// What the conversation holds was changed above its end: it is to be read anew.
    Rewritten { conversation_id: ConversationId },
    /// The meetings of a conversation, when one of them changed.
    Meetings {
        conversation_id: ConversationId,
        meetings: Vec<Meeting>,
    },
    /// The message is whole. One that ended without text, steps or requests no longer exists.
    Closed {
        conversation_id: ConversationId,
        message_id: MessageId,
        /// What the answer suggests the person ask next.
        next: Option<String>,
        /// Where its time went.
        spent: Option<AnswerTimes>,
        /// How long the bot took, when it answered.
        took_ms: Option<i64>,
    },
    /// Every message pinned in the conversation.
    Pins {
        conversation_id: ConversationId,
        message_ids: Vec<MessageId>,
    },
    /// A table of a bot was made, changed or removed.
    Tables,
    /// The signs a message has now.
    Reacted {
        conversation_id: ConversationId,
        message_id: MessageId,
        reactions: Vec<Reaction>,
    },
    /// Every change of model told in the conversation.
    ModelChanges {
        conversation_id: ConversationId,
        model_changes: Vec<ModelChange>,
    },
    /// Every line of what left the conversation and came back.
    Trips {
        conversation_id: ConversationId,
        trips: Vec<Trip>,
    },
    /// A message was taken away: its run found nothing to tell.
    Gone {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// The agents that are now in the conversation.
    Team {
        conversation_id: ConversationId,
        agent_ids: Vec<AgentId>,
    },
    /// What the agents of the conversation are doing now. An agent left out is doing nothing.
    Activities {
        conversation_id: ConversationId,
        activities: Vec<Activity>,
        /// The messages that wait behind them, in the order they will be read.
        waiting: Vec<MessageId>,
    },
    /// A message that waited says something else now.
    Reworded {
        conversation_id: ConversationId,
        message_id: MessageId,
        text: String,
    },
    /// A vote was answered: whoever shows it asks how it stands for them.
    Voted {
        conversation_id: ConversationId,
        vote_id: VoteId,
    },
    /// A bot added to the notes of the subject of a conversation.
    Noted { conversation_id: ConversationId },
    /// A bot put a card under the answer it is writing.
    Carded {
        conversation_id: ConversationId,
        message_id: MessageId,
        card: Box<Card>,
    },
    /// The favourites of a person in a conversation, for their tabs alone.
    Favourites {
        person: PersonId,
        conversation_id: ConversationId,
        message_ids: Vec<MessageId>,
    },
    /// What was told only to a person in a conversation, for their tabs alone.
    Apart {
        person: PersonId,
        conversation_id: ConversationId,
        answers: Vec<ApartAnswer>,
    },
    /// A person is back to a group where much was said, for their tabs alone.
    Missed {
        person: PersonId,
        conversation_id: ConversationId,
        missed: Unseen,
    },
    /// How a person stands with being away, or answering for who is, changed.
    Away { person: PersonId },
    /// What a person keeps for later in a conversation, for their tabs alone.
    Scheduled {
        person: PersonId,
        conversation_id: ConversationId,
        scheduled: Vec<Scheduled>,
    },
    /// Every ended call of the conversation.
    Calls {
        conversation_id: ConversationId,
        calls: Vec<Call>,
    },
    /// Every file attached to the conversation.
    Attachments {
        conversation_id: ConversationId,
        attachments: Vec<Attachment>,
    },
    /// A person has another order of bots, groups or apps, for their tabs alone.
    Arranged {
        person: PersonId,
        arrangement: Arrangement,
    },
    /// A person chose another background for their menu, or another photo: for their tabs alone.
    Background {
        person: PersonId,
        background: Background,
    },
    /// How the calls of a person stand, for their tabs alone.
    Phone { person: PersonId, phone: Phone },
    /// A bot changed a setting, opened a place or gave examples under a message, or a change was
    /// undone.
    Adjusted {
        conversation_id: ConversationId,
        message_id: MessageId,
        adjustment: Adjustment,
    },
    /// What is of one browser is to look otherwise there, and nowhere else.
    Appearance {
        browser: BrowserId,
        /// `theme`, `language` or `letters`.
        setting: &'static str,
        value: String,
    },
    /// A phone is asked about its alarms.
    AlarmAsked {
        browser: BrowserId,
        asked: AlarmAsked,
    },
    /// An answer read something of somebody, which each asks for with their own eyes.
    Sourced {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// What the conversation changed in the files. Absent when nothing differs.
    Changes {
        conversation_id: ConversationId,
        changes: Option<Changes>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    pub agent_id: AgentId,
    pub state: ActivityState,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActivityState {
    Working {
        since: i64,
        step: Option<(StepKind, String)>,
    },
    /// For the person to allow something.
    Waiting {
        since: i64,
        message_id: MessageId,
        kind: StepKind,
        target: String,
    },
    /// The person paused the bot: it goes on at that hour.
    Held {
        until: i64,
    },
    /// What may be spent in the month was spent.
    Limit {
        used_usd: f64,
        limit_usd: f64,
        /// The limit of the whole workspace, not of the agent.
        of_all: bool,
        /// Part of what was used is an estimate.
        estimated: bool,
        /// The limit of a day, not of the month.
        of_day: bool,
        /// The limit of the person who asked.
        of_person: bool,
    },
    Queued {
        /// 1 is whoever works now, or the next one when nobody does.
        position: usize,
        after: Option<AgentId>,
    },
    /// Only told once, when it happens.
    Done {
        took_ms: i64,
    },
    Stopped,
    /// Waiting for a usage limit or a service to come back, to go on by itself.
    Paused {
        until: i64,
        /// It is the service that is down.
        down: bool,
        /// It did not start: what is left of the limit is kept for the person.
        kept: bool,
    },
    Failed(Failure),
}

/// Expects the turns as the store gives them: who works first, then the queue in order.
pub(crate) fn activities(turns: Vec<AgentTurn>) -> Vec<Activity> {
    let mut before = None;
    let mut activities = Vec::with_capacity(turns.len());
    for (index, turn) in turns.into_iter().enumerate() {
        let waiting =
            turn.waiting
                .map(|(message_id, since, kind, target)| ActivityState::Waiting {
                    since,
                    message_id,
                    kind,
                    target,
                });
        let state = match turn.state {
            TurnState::Running => waiting.unwrap_or_else(|| ActivityState::Working {
                since: turn.started_at.unwrap_or_default(),
                step: turn.step,
            }),
            TurnState::Waiting => match waiting {
                Some(waiting) => waiting,
                None => continue,
            },
            TurnState::Limit => match turn.over {
                Some(over) => ActivityState::Limit {
                    used_usd: over.used_usd,
                    limit_usd: over.limit_usd,
                    of_all: over.of_all,
                    estimated: over.estimated,
                    of_day: over.of_day,
                    of_person: over.of_person,
                },
                // Raised meanwhile: it may be taken up again.
                None => ActivityState::Stopped,
            },
            TurnState::Queued if turn.held_until.is_some() => ActivityState::Held {
                until: turn.held_until.unwrap_or_default(),
            },
            TurnState::Queued => ActivityState::Queued {
                position: index + 1,
                after: before,
            },
            TurnState::Stopped => ActivityState::Stopped,
            TurnState::Paused => match turn.failure {
                Some(Failure {
                    resets_at: Some(until),
                    kind,
                    ..
                }) => ActivityState::Paused {
                    until,
                    down: kind == FailureKind::Overloaded,
                    kept: kind == FailureKind::Kept,
                },
                _ => continue,
            },
            TurnState::Failed => match turn.failure {
                Some(failure) => ActivityState::Failed(failure),
                None => continue,
            },
            TurnState::Done => continue,
        };
        before = Some(turn.agent_id.clone());
        activities.push(Activity {
            agent_id: turn.agent_id,
            state,
        });
    }
    activities
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_each_agent_in_line_whom_it_waits_for() {
        let [ivo, nina, dora, tobias] = [(); 4].map(|()| AgentId::random());
        let turn = |agent_id: &AgentId, state| AgentTurn {
            agent_id: agent_id.clone(),
            state,
            started_at: Some(7),
            failure: None,
            waiting: None,
            step: None,
            over: None,
            held_until: None,
        };
        let failure = Failure {
            kind: FailureKind::Overloaded,
            message: String::new(),
            resets_at: None,
        };

        let told = activities(vec![
            turn(&ivo, TurnState::Running),
            turn(&nina, TurnState::Queued),
            turn(&dora, TurnState::Done),
            AgentTurn {
                failure: Some(failure.clone()),
                ..turn(&tobias, TurnState::Failed)
            },
        ]);

        let states: Vec<_> = told.into_iter().map(|one| one.state).collect();
        assert_eq!(
            states,
            [
                ActivityState::Working {
                    since: 7,
                    step: None
                },
                ActivityState::Queued {
                    position: 2,
                    after: Some(ivo)
                },
                ActivityState::Failed(failure),
            ]
        );
    }
}
