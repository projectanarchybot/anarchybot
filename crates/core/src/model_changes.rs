//! Giving a bot another model from a conversation, which is then told there.

use anarchy_store::{AgentId, ConversationId, Engine, Profile};

use crate::{Core, CoreError, Event, now};

impl Core {
    /// Changes what a bot answers with and how hard it thinks, by the same path as its page. A turn that runs ends as it began. Where the model itself changed, the conversation
    /// it was changed in says so.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot, or it cannot have this model.
    pub async fn set_model(
        &self,
        agent_id: AgentId,
        engine: Engine,
        model: String,
        effort: Option<String>,
        conversation_id: Option<ConversationId>,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        let before = store.agent(agent_id.clone()).await?.profile;
        let switched = (before.engine, &before.model) != (engine, &model);
        let profile = Profile {
            engine,
            model: model.clone(),
            effort,
            ..before
        };
        self.update_agent(agent_id.clone(), profile).await?;
        if let Some(conversation_id) = conversation_id.filter(|_| switched) {
            let model_changes = store
                .add_model_change(conversation_id.clone(), agent_id, model, now())
                .await?;
            self.inner.tell(Event::ModelChanges {
                conversation_id,
                model_changes,
            });
        }
        Ok(())
    }
}
