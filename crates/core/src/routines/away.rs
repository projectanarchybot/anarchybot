//! When nobody has come for long, the person is asked once whether to keep the routines on.

use std::sync::Arc;

use anarchy_store::{Away, Conversation, ConversationId, Language, MessageId, PersonId, ProjectId};

use crate::{
    Core, CoreError, Event, Inner,
    notices::{Happened, away_words},
    now,
};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// How long without coming until one is asked, and how long the question waits for an answer.
pub(crate) const AWAY_FOR: i64 = 14 * DAY;
pub(crate) const PATIENCE: i64 = 7 * DAY;

impl Core {
    /// What the person answered: keep the routines on, or pause them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn keep_routines(&self, by: PersonId, keep: bool) -> Result<(), CoreError> {
        self.inner.answer_away(by, keep).await
    }
}

impl Inner {
    /// The question, while the person has not answered it and something is still on.
    pub(crate) async fn away_of(&self, person: PersonId) -> Result<Option<Away>, CoreError> {
        let unanswered = self.store.unanswered(person).await?;
        Ok(unanswered.map(|(asked_at, routines)| Away {
            days: AWAY_FOR / DAY,
            routines,
            pauses_at: asked_at + PATIENCE,
        }))
    }

    pub(crate) async fn run_away(self: &Arc<Self>, at: i64) -> Result<(), CoreError> {
        for (person, project) in self.store.absent(at, AWAY_FOR).await? {
            self.ask_away(person, project, at).await?;
        }
        if self.store.rest_unanswered(at, PATIENCE).await? {
            self.tell(Event::Routines);
        }
        Ok(())
    }

    /// The main bot asks in a conversation of its own, with words no engine wrote, so that the
    /// question costs nothing and the answer can be given there.
    async fn ask_away(
        &self,
        person: PersonId,
        project_id: ProjectId,
        at: i64,
    ) -> Result<(), CoreError> {
        let modes = self.store.modes().await?;
        let assistant = modes
            .into_iter()
            .find(|mode| mode.person_id == person)
            .and_then(|mode| mode.assistant_id);
        let conversation_id = match assistant {
            Some(agent_id) => {
                let subscriptions = self.store.subscriptions(0, Some(person.clone())).await?;
                let language = subscriptions
                    .first()
                    .map_or(Language::Pt, |(_, one)| one.language);
                let (title, question) = away_words(language);
                let conversation = Conversation {
                    id: ConversationId::random(),
                    project_id,
                    title: title.to_owned(),
                    agent_ids: vec![agent_id],
                };
                let id = conversation.id.clone();
                let message = MessageId::random();
                self.store
                    .open_with_greeting(conversation, message, question.to_owned(), at)
                    .await?;
                Some(id)
            }
            None => None,
        };
        self.store
            .asked_away(person, conversation_id.clone(), at)
            .await?;
        self.notices.happened(Happened::Away { conversation_id });
        self.tell(Event::Workspace);
        Ok(())
    }

    pub(crate) async fn answer_away(&self, person: PersonId, keep: bool) -> Result<(), CoreError> {
        let at = now();
        for id in self.store.answer_away(person, keep, at).await? {
            let routine = self.store.routine(id.clone()).await?;
            let next = self.next_of(&routine.plan, at);
            self.store.set_next_run(id, next).await?;
        }
        self.rescheduled.notify_one();
        self.tell(Event::Routines);
        Ok(())
    }
}
