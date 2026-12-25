//! Other programs that ask the bots with a key: what they may do is in `turn.rs` and `gate.rs`.

use anarchy_store::{
    Agent, AgentId, AppAnswer, AppAsk, AppKey, Conversation, ConversationId, MessageId,
    RestorePoint, StoreError,
};
use tokio::sync::watch;

use crate::{Core, CoreError, Event, Request, accepted, notices::Happened, title};

/// What was asked, and in which conversation it is being answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedForApp {
    pub number: i64,
    pub conversation_id: ConversationId,
}

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn app_keys(&self) -> Result<Vec<AppKey>, CoreError> {
        Ok(self.inner.store.app_keys().await?)
    }

    /// # Errors
    ///
    /// Fails when the key names no bot, or it cannot be written.
    pub async fn add_app_key(&self, mut key: AppKey, hash: Vec<u8>) -> Result<(), CoreError> {
        let agents = self.inner.store.agents().await?;
        key.bots
            .retain(|id| agents.iter().any(|bot| bot.id == *id && !bot.removed));
        key.name = key.name.trim().chars().take(crate::LONGEST_TITLE).collect();
        if key.name.is_empty() || key.bots.is_empty() {
            return Err(CoreError::Invalid("give it a name and choose a bot"));
        }
        Ok(self.inner.store.add_app_key(key, hash).await?)
    }

    /// The key with this hash, while it is good.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn app_key(&self, hash: Vec<u8>) -> Result<Option<AppKey>, CoreError> {
        Ok(self.inner.store.app_key(hash, crate::now()).await?)
    }

    /// The bots a key may ask: those it was given that its person still uses.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn app_bots(&self, key: &AppKey) -> Result<Vec<Agent>, CoreError> {
        let store = &self.inner.store;
        let unused = store.bot_limits(Some(key.person.clone())).await?.unused;
        let mut bots = store.agents().await?;
        bots.retain(|bot| !bot.removed && key.bots.contains(&bot.id) && !unused.contains(&bot.id));
        Ok(bots)
    }

    /// Takes a key away. What bots were answering for it stops, and goes with the key.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_app_key(&self, id: String) -> Result<(), CoreError> {
        for conversation in self.inner.store.remove_app_key(id).await? {
            self.inner.remove_conversation(conversation).await?;
        }
        Ok(())
    }

    /// Asks `bot` in the name of the app of `key`, in a conversation of its own. A bot the key
    /// does not reach, or one that is not there, is noted as refused.
    ///
    /// # Errors
    ///
    /// Fails when the key does not reach the bot or the text is not valid.
    pub async fn ask_for_app(
        &self,
        key: AppKey,
        bot: Option<AgentId>,
        text: String,
    ) -> Result<AskedForApp, CoreError> {
        let by = (!key.person.is_owner()).then(|| key.person.clone());
        let message = accepted(Request {
            id: MessageId::random(),
            text,
            by,
            quotes: Vec::new(),
            uses: Vec::new(),
        })?;
        let reached = self.app_bots(&key).await?;
        let store = &self.inner.store;
        let Some(bot) = bot.filter(|bot| reached.iter().any(|one| one.id == *bot)) else {
            store.app_refused(key.id, message.at, message.text).await?;
            return Err(CoreError::Invalid("this key may not ask that bot"));
        };
        let project = store.projects().await?.into_iter().next();
        let project = project.ok_or(StoreError::NotFound("project"))?;
        let conversation = Conversation {
            id: ConversationId::random(),
            project_id: project.id,
            title: title(&message.text),
            agent_ids: vec![bot.clone()],
        };
        let conversation_id = conversation.id.clone();
        let number = store.app_ask(key, conversation, message, bot).await?;
        self.inner.tell(Event::Workspace);
        self.inner.wake.notify_one();
        Ok(AskedForApp {
            number,
            conversation_id,
        })
    }

    /// Where the answer to what the key `key` asked stands.
    ///
    /// # Errors
    ///
    /// Fails when the key asked nothing with this number.
    pub async fn app_answer(&self, key: String, number: i64) -> Result<AppAnswer, CoreError> {
        Ok(self.inner.store.app_answer(key, number).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn app_asks(&self, key: String) -> Result<Vec<AppAsk>, CoreError> {
        Ok(self.inner.store.app_asks(key).await?)
    }

    /// Marked each time a turn ends, for who waits for an answer.
    #[must_use]
    pub fn turns_ending(&self) -> watch::Receiver<()> {
        self.inner.ended.subscribe()
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read at all.
    pub async fn database_is_whole(&self) -> Result<bool, CoreError> {
        Ok(self.inner.store.is_whole().await?)
    }

    /// Builds the indexes of the database again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn reindex_database(&self) -> Result<(), CoreError> {
        Ok(self.inner.store.reindex().await?)
    }

    /// Tells the person that the disk of the server is nearly full.
    pub fn disk_is_filling(&self) {
        self.inner.notices.happened(Happened::DiskFilling);
    }

    /// Tells the person that a new version has waited night after night for a quiet hour.
    pub fn update_is_waiting(&self) {
        self.inner.notices.happened(Happened::UpdateWaiting);
    }

    /// Keeps what is saved from now on in moments inside `folder`, beginning one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be copied there.
    pub async fn keep_moments(&self, folder: &std::path::Path) -> Result<(), CoreError> {
        Ok(self.inner.store.keep_moments(folder.to_owned()).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn restore_points(&self) -> Result<Vec<RestorePoint>, CoreError> {
        Ok(self.inner.store.restore_points().await?)
    }
}
