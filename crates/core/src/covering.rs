//! The passwords and keys kept, opened for the one thing of taking them out of what is shown, and
//! what a person may see again of what was taken out.

use anarchy_store::{ConversationId, MessageId, PersonId};

use crate::{Core, CoreError, Inner, log, sites::password_id};

impl Inner {
    /// The values kept by `owner`, or by everybody without one. The secrets of the bots are of
    /// whoever owns the server.
    async fn opened_kept(&self, owner: Option<&PersonId>) -> Result<Vec<String>, CoreError> {
        let mut opened = Vec::new();
        for (person, kept) in self.store.sealed_passwords().await? {
            if owner.is_none_or(|owner| *owner == person) {
                opened.push(self.unsealed(&password_id(&kept.id), Some(&kept.sealed)));
            }
        }
        if owner.is_none_or(PersonId::is_owner) {
            for (id, sealed) in self.store.sealed_secrets().await? {
                opened.push(self.unsealed(&format!("secret:{id}"), Some(&sealed)));
            }
        }
        // One that does not open leaves the others covered.
        let values = opened
            .iter()
            .flatten()
            .map(|value| value.expose().to_owned());
        Ok(values.collect())
    }

    /// Has what is kept now taken out of all that is shown. Called after anything that keeps one.
    pub(crate) async fn cover_kept(&self) {
        match self.opened_kept(None).await {
            Ok(values) => self.store.cover(values),
            Err(error) => log("could not cover what is kept", &error),
        }
    }
}

impl Core {
    /// What was taken out of one message of a bot, in the order it stands there, as far as this
    /// person may see it: what is made as a key is or said to be a password, and what they keep
    /// themselves. Never a value another keeps that could not be guessed, nor a word somebody
    /// hides.
    ///
    /// # Errors
    ///
    /// Fails when the person does not reach the conversation, or it has no such message of a bot.
    pub async fn uncover(
        &self,
        person: PersonId,
        conversation: ConversationId,
        message: MessageId,
    ) -> Result<Vec<String>, CoreError> {
        self.reach(&person, &conversation).await?;
        let inner = &self.inner;
        let text = inner.store.said_by_a_bot(conversation, message).await?;
        let theirs = inner.opened_kept(Some(&person)).await?;
        let mask = inner.store.mask();
        Ok(mask
            .secrets_in(&text)
            .into_iter()
            .filter(|one| {
                // What another keeps is not given back, even as a part of what was covered.
                let mut within = mask.kept_within(one);
                within.all(|kept| theirs.iter().any(|one| one == kept))
            })
            .filter(|one| !mask.hides_word(one))
            .map(str::to_owned)
            .collect())
    }
}
