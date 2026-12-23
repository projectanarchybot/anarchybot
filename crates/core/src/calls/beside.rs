//! What a call leaves to be done beside the talk, followed to its end: the call says one
//! sentence of it at the next silence, and a call that ended meanwhile gives way to a notice.

use std::sync::Arc;

use anarchy_store::{AgentId, ConversationId, Outcome, TurnId};

use super::Order;
use crate::{CoreError, Inner, log, notices::Happened};

/// A request left to be done beside a call.
pub(crate) struct Beside {
    pub(crate) turn: TurnId,
    pub(crate) conversation_id: ConversationId,
    /// The bot of the call.
    pub(crate) asker: AgentId,
    pub(crate) doer: AgentId,
    /// The name of who does it. Absent when it is the bot of the call itself.
    pub(crate) name: Option<String>,
}

/// How what is done beside a call goes, as told to the call.
pub(crate) enum Aside {
    Began,
    /// Done or not, to be said at the next silence. `name` is of a teammate that did it.
    Ended {
        name: Option<String>,
        failed: bool,
    },
    /// Stopped by the person, or gone: nothing to say.
    Dropped,
}

impl Inner {
    pub(crate) fn follow_beside(self: &Arc<Self>, beside: Beside) {
        let inner = Arc::clone(self);
        self.spawn(async move {
            if let Err(error) = inner.see_through(beside).await {
                log("could not follow what was left beside a call", &error);
            }
        });
    }

    async fn see_through(&self, beside: Beside) -> Result<(), CoreError> {
        let Beside {
            mut turn,
            conversation_id,
            asker,
            doer,
            name,
        } = beside;
        // Before looking, so that no end is missed.
        let mut ended = self.ended.subscribe();
        self.tell_call(&conversation_id, &asker, Aside::Began).await;
        let outcome = loop {
            // What waited for the person goes on in another turn once they answer.
            if let Some(again) = self.store.taken_up(turn).await? {
                turn = again;
                continue;
            }
            match self.store.outcome(turn).await? {
                None | Some(Outcome::Waiting) => {}
                Some(outcome) => break outcome,
            }
            // The sender lives as long as the team.
            let _ = ended.changed().await;
        };
        let (failed, text) = match outcome {
            Outcome::Done(answer) => (false, answer),
            Outcome::OverLimit | Outcome::Failed(_) => (true, String::new()),
            Outcome::Stopped | Outcome::Gone | Outcome::Waiting => {
                self.tell_call(&conversation_id, &asker, Aside::Dropped)
                    .await;
                return Ok(());
            }
        };
        let told = self
            .tell_call(&conversation_id, &asker, Aside::Ended { name, failed })
            .await;
        if !told {
            self.notices.happened(Happened::Ended {
                conversation_id,
                agent_id: doer,
                failed,
                routine: false,
                text,
                made: Vec::new(),
            });
        }
        Ok(())
    }

    /// Tells the live call of a bot, when it still is one.
    async fn tell_call(
        &self,
        conversation_id: &ConversationId,
        agent_id: &AgentId,
        aside: Aside,
    ) -> bool {
        match self.calls.with_bot(conversation_id, agent_id) {
            Some(orders) => orders.send(Order::Beside(aside)).await.is_ok(),
            None => false,
        }
    }
}
