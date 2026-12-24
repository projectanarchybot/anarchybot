//! What waits for the person, their answers and what they let the team spend.

use std::sync::Arc;

use anarchy_store::{Answer, ApprovalId, Asked, PersonId, Sight, Spending, StepKind, StoreError};
use base64::{Engine as _, engine::general_purpose::STANDARD};

use crate::{Core, CoreError, Event, Inner, amount, log, notices::Happened, now};

/// Answered requests the person can look back at.
const SHOWN_ANSWERED: u32 = 20;

impl Core {
    /// Answers a request. The first answer counts, and one whose time has passed stands as
    /// expired: either way the event tells what stands.
    ///
    /// # Errors
    ///
    /// Fails when there is no such request.
    pub async fn answer(&self, id: ApprovalId, answer: Answer) -> Result<(), CoreError> {
        self.inner.answer_request(id, answer, None).await
    }

    /// [`Core::answer`] given by one of the people, when it is not the owner.
    ///
    /// # Errors
    ///
    /// Fails when there is no such request.
    pub async fn answer_by(
        &self,
        id: ApprovalId,
        answer: Answer,
        by: Option<PersonId>,
    ) -> Result<(), CoreError> {
        self.inner.answer_request(id, answer, by).await
    }

    /// The page a waiting request was made about, as JPEG.
    ///
    /// # Errors
    ///
    /// Fails when the request has no picture any more, or the person does not reach it.
    pub async fn picture_of(
        &self,
        person: &PersonId,
        id: ApprovalId,
    ) -> Result<Vec<u8>, CoreError> {
        let missing = || CoreError::from(StoreError::NotFound("picture"));
        let found = self.inner.store.approval_picture(id).await?;
        let (conversation_id, picture) = found.ok_or_else(missing)?;
        self.reach(person, &conversation_id).await?;
        STANDARD.decode(picture).map_err(|_| missing())
    }

    /// Every request waiting for the person, in all projects, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn requests(&self, sight: Sight) -> Result<Vec<Asked>, CoreError> {
        Ok(self.inner.store.seen_requests(sight).await?)
    }

    /// The latest requests answered or expired, the newest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn answered(&self, sight: Sight) -> Result<Vec<Asked>, CoreError> {
        Ok(self
            .inner
            .store
            .settled_requests(SHOWN_ANSWERED, sight)
            .await?)
    }

    /// What was spent this month, and the limit of the whole workspace.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn spending(&self, sight: Sight) -> Result<Spending, CoreError> {
        Ok(self.inner.store.spending(now(), sight).await?)
    }

    /// Sets what the whole workspace may spend in a month.
    ///
    /// # Errors
    ///
    /// Fails when it is not an amount, or cannot be saved.
    pub async fn set_limit(&self, limit_usd: Option<f64>) -> Result<(), CoreError> {
        amount(limit_usd)?;
        self.inner.store.set_limit(limit_usd).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// Sets what the whole workspace may spend in a day.
    ///
    /// # Errors
    ///
    /// Fails when it is not an amount, or cannot be saved.
    pub async fn set_day_limit(&self, limit_usd: Option<f64>) -> Result<(), CoreError> {
        amount(limit_usd)?;
        self.inner.store.set_day_limit(limit_usd).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}

impl Inner {
    pub(crate) async fn answer_request(
        &self,
        id: ApprovalId,
        answer: Answer,
        by: Option<PersonId>,
    ) -> Result<(), CoreError> {
        if answer == Answer::Expired {
            return Err(CoreError::Invalid("this is not an answer"));
        }
        self.may_answer(&id, answer, by.as_ref()).await?;
        self.settle_request(id, answer, by).await
    }

    /// Takes an answer as it is, having been judged who may give it.
    pub(crate) async fn settle_request(
        &self,
        id: ApprovalId,
        answer: Answer,
        by: Option<PersonId>,
    ) -> Result<(), CoreError> {
        // Whoever takes the listener is the one who tells the turn.
        let listener = self.listeners().remove(&id);
        let settled = self
            .store
            .answer(id, answer, by, listener.is_some(), now())
            .await?;
        let stands = settled.asked.approval.answer;
        if stands.is_some() {
            self.calls.answered(&settled.asked.approval.id);
        }
        self.tell_approval(settled.asked.clone()).await;
        if let Some((listener, stands)) = listener.zip(stands) {
            // Failing means the turn is over.
            let _ = listener.send(stands);
        }
        // The agent may be back in the queue.
        self.wake.notify_one();
        // The answer to a step of the person takes the flow on, which may ask them again.
        if settled.asked.approval.kind == StepKind::Step {
            let conversation_id = &settled.asked.conversation_id;
            self.after_step(conversation_id).await;
            self.tell_activities(conversation_id, None).await;
            self.tell(Event::Workspace);
        }
        Ok(())
    }

    /// Tells how a request stands, and what that changes.
    pub(crate) async fn tell_approval(&self, asked: Asked) {
        // One that waits may set an automation off, once it waited long enough.
        self.rescheduled.notify_one();
        self.notices
            .happened(Happened::Asked(Box::new(asked.clone())));
        self.tell(Event::Approval {
            conversation_id: asked.conversation_id.clone(),
            message_id: asked.message_id,
            approval: asked.approval,
        });
        self.tell_activities(&asked.conversation_id, None).await;
        self.tell(Event::Workspace);
    }

    /// Ends the requests nobody answered in time.
    pub(crate) async fn expire(self: &Arc<Self>) {
        match self.store.expire(now()).await {
            Ok(expired) => {
                for asked in expired {
                    if let Some(listener) = self.listeners().remove(&asked.approval.id) {
                        // Failing means the turn is over.
                        let _ = listener.send(Answer::Expired);
                    }
                    self.tell_approval(asked).await;
                }
            }
            Err(error) => log("could not end the requests that expired", &error),
        }
    }
}
