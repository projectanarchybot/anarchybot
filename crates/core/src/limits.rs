//! What happens when a usage limit is reached: nothing by itself, unless the person chose to
//! wait for it to come back, or to go on by a key of theirs, which is paid by use. It never goes
//! by itself from one signed-in plan to another: the terms of the companies do not allow it.

use anarchy_engine::{FailureKind as EngineFailure, QuotaWindow};
use anarchy_store::{
    ASK_AFTER_MS, Account, AccountId, AgentId, Choices, ConversationId, Profile, Spare,
    StartedTurn, Via,
};

use crate::{Core, CoreError, Event, Inner, checked, log, now};

/// A window this full is the one that stopped the turn.
pub(crate) const FULL: f64 = 99.5;
/// How long an account is taken to have no room when its tool did not say when the limit ends.
pub(crate) const UNTOLD_LIMIT: i64 = 60 * 60 * 1000;

/// What becomes of a turn that reached a limit.
pub(crate) enum AtLimit {
    /// The person decides.
    Stop,
    /// It goes on by itself when the limit comes back.
    Wait,
    /// It goes on now, by this key.
    Switch(AccountId),
}

/// When the limit that stopped a turn comes back, in milliseconds, when the tool said.
pub(crate) fn reset_of(windows: &[QuotaWindow], now: i64) -> Option<i64> {
    let seconds = windows
        .iter()
        .filter(|window| window.used_percent >= Some(FULL))
        .filter_map(|window| window.resets_at)
        .max()?;
    let at = i64::try_from(seconds).ok()?.checked_mul(1000)?;
    (at > now).then_some(at)
}

pub(crate) fn has_room(account: &Account, now: i64) -> bool {
    account.limited_at.is_none_or(|limited_at| {
        let until = account
            .resets_at
            .filter(|resets_at| *resets_at > limited_at)
            .unwrap_or_else(|| limited_at.saturating_add(UNTOLD_LIMIT));
        until <= now
    })
}

impl Inner {
    /// What to do with what a limit stopped. `alone` is that of nobody at the screen, which waits
    /// by itself; `since` is when it began to wait.
    pub(crate) async fn at_limit(
        &self,
        via: &Via,
        resets_at: Option<i64>,
        alone: bool,
        since: i64,
    ) -> AtLimit {
        let choices = self.store.choices().await.unwrap_or_else(|error| {
            log("could not read what to do at a limit", &error);
            Choices::default()
        });
        if let Via::Account(account) = via {
            let noted = self
                .store
                .limit_reached(account.id.clone(), now(), resets_at);
            if let Err(error) = noted.await {
                log("could not note a limit", &error);
            }
            if choices.auto_switch
                && let Some(key) = self.key_with_room(account).await
            {
                return AtLimit::Switch(key);
            }
        }
        // Past a day of waiting it asks instead.
        let soon = resets_at.is_some_and(|back| back.saturating_sub(since) <= ASK_AFTER_MS);
        if (alone || choices.auto_wait) && soon {
            AtLimit::Wait
        } else {
            AtLimit::Stop
        }
    }

    /// The key of the same tool that can answer now: the one in use before the first of the
    /// person's order. None when the person put another signed-in account in use meanwhile.
    async fn key_with_room(&self, limited: &Account) -> Option<AccountId> {
        let accounts = match self.store.accounts().await {
            Ok(accounts) => accounts,
            Err(error) => {
                log("could not read the accounts", &error);
                return None;
            }
        };
        let off = self.store.turned_off().await.unwrap_or_default();
        let now = now();
        let takes_over = |one: &&Account| {
            one.engine == limited.engine
                && one.id != limited.id
                && one.key.is_some()
                && !one.id.is_included()
                && !off.contains(one.id.as_str())
                && has_room(one, now)
        };
        let in_use = accounts
            .iter()
            .find(|one| one.chosen && one.engine == limited.engine)?;
        if in_use.id != limited.id {
            return Some(in_use).filter(takes_over).map(|one| one.id.clone());
        }
        let key = accounts.iter().find(takes_over)?;
        Some(key.id.clone())
    }

    /// Gives its place back to each account a key went on for, once it has room again.
    pub(crate) async fn go_back_from_keys(&self) {
        let gone_back = async {
            let accounts = self.store.accounts().await?;
            let off = self.store.turned_off().await?;
            let now = now();
            let back = accounts
                .iter()
                .filter(|key| key.chosen)
                .filter_map(|key| key.return_to.as_ref())
                .filter_map(|id| accounts.iter().find(|one| one.id == *id))
                .filter(|one| has_room(one, now) && !off.contains(one.id.as_str()));
            for one in back {
                self.choose(one.id.clone()).await?;
            }
            Ok::<_, CoreError>(())
        };
        if let Err(error) = gone_back.await {
            log("could not go back from a key", &error);
        }
    }

    /// The same turn for the spare engine, when the provider of the first one failed before the
    /// bot did anything. Never for a limit another account of the person takes over.
    pub(crate) async fn spare_for(
        &self,
        turn: &StartedTurn,
        failure: EngineFailure,
    ) -> Option<StartedTurn> {
        match self.try_spare(turn, failure).await {
            Ok(next) => next,
            Err(error) => {
                log("could not go to the spare engine", &error);
                None
            }
        }
    }

    async fn try_spare(
        &self,
        turn: &StartedTurn,
        failure: EngineFailure,
    ) -> Result<Option<StartedTurn>, CoreError> {
        let at_limit = match failure {
            EngineFailure::QuotaExceeded => true,
            EngineFailure::Overloaded => false,
            _ => return Ok(None),
        };
        let Some(spare) = self.store.limit_choices().await?.spare else {
            return Ok(None);
        };
        if at_limit
            && self.store.choices().await?.auto_switch
            && let Via::Account(account) = &turn.via
            && self.key_with_room(account).await.is_some()
        {
            return Ok(None);
        }
        let via = self.store.via_of(spare.engine, spare.model.clone()).await?;
        // Another model of the same account helps an overload, and never a limit.
        if via.id() == turn.via.id() && (at_limit || spare.model == turn.agent.profile.model) {
            return Ok(None);
        }
        if !self.can_answer(&via).await {
            return Ok(None);
        }
        let mut next = turn.clone();
        next.agent.profile.engine = spare.engine;
        next.agent.profile.model = spare.model;
        next.via = via;
        next.session = None;
        (next.news, next.recalled) = self.store.whole_story(turn.id).await?;
        Ok(Some(next))
    }

    /// Whether what a model is worked with can answer now.
    pub(crate) async fn can_answer(&self, via: &Via) -> bool {
        match via {
            Via::Account(account) => {
                has_room(account, now())
                    && (account.key.is_some() || self.probe_account(account).await.signed_in)
            }
            Via::Provider(_) => true,
            Via::Tool(tool) => tool.signed_in,
            Via::Gone | Via::Off(_) => false,
        }
    }

    /// Takes up again what stopped because an account was signed out, now that it is in.
    pub(crate) async fn signed_in_again(&self, account: AccountId) {
        match self.store.signed_in_again(account, now()).await {
            Ok(changed) => {
                self.taken_up(changed).await;
            }
            Err(error) => log("could not go on after signing in", &error),
        }
    }

    /// Has what was put back in line run, and tells it.
    pub(crate) async fn taken_up(&self, changed: Vec<ConversationId>) {
        if !changed.is_empty() {
            self.wake.notify_one();
        }
        for conversation_id in changed {
            self.tell_activities(&conversation_id, None).await;
        }
    }

    /// Puts a key in use in the place of `limited` and takes up again what the limit stopped.
    pub(crate) async fn go_on_with(
        &self,
        limited: AccountId,
        key: AccountId,
        conversation_id: &ConversationId,
        agent_id: &AgentId,
    ) {
        let gone_on = async {
            self.choose_key(limited, key).await?;
            let again = self
                .store
                .take_up_again(conversation_id.clone(), agent_id.clone());
            if again.await? {
                self.wake.notify_one();
            }
            Ok::<_, CoreError>(())
        };
        if let Err(error) = gone_on.await {
            log("could not go on with another account", &error);
        }
    }
}

impl Core {
    /// Has the turn a limit stopped go on by itself when the limit comes back. Stopping it
    /// cancels this.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn wait_reset(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let waits = inner
            .store
            .wait_for_reset(conversation_id.clone(), agent_id, now())
            .await?;
        if waits {
            inner.wake.notify_one();
            inner.tell_activities(&conversation_id, None).await;
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn choices(&self) -> Result<Choices, CoreError> {
        Ok(self.inner.store.choices().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_choices(&self, choices: Choices) -> Result<(), CoreError> {
        Ok(self.inner.store.set_choices(choices).await?)
    }

    /// Sets what answers when the provider of the first one fails, or nothing.
    ///
    /// # Errors
    ///
    /// Fails when the model cannot be used, or it cannot be saved.
    pub async fn set_spare(&self, spare: Option<Spare>) -> Result<(), CoreError> {
        if let Some(spare) = &spare {
            checked(Profile::new("Spare", spare.engine, &spare.model)).await?;
        }
        self.inner.store.set_spare(spare).await?;
        self.inner.weigh_limits().await;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// Sets the part of a limit left from which the spare one answers: 0, only at the end.
    ///
    /// # Errors
    ///
    /// Fails when it is no such part, or it cannot be saved.
    pub async fn set_spare_at(&self, percent: u8) -> Result<(), CoreError> {
        if ![0, 5, 10, 20].contains(&percent) {
            return Err(CoreError::Invalid("choose 5, 10 or 20 percent"));
        }
        self.inner.store.set_spare_at(percent).await?;
        self.inner.weigh_limits().await;
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(used_percent: f64, resets_at: u64) -> QuotaWindow {
        QuotaWindow {
            name: None,
            minutes: None,
            used_percent: Some(used_percent),
            resets_at: Some(resets_at),
        }
    }

    #[test]
    fn the_latest_of_the_full_windows_says_when() {
        let windows = [window(100.0, 20), window(100.0, 30), window(40.0, 90)];

        assert_eq!(reset_of(&windows, 0), Some(30_000));
        assert_eq!(reset_of(&windows, 30_000), None);
        assert_eq!(reset_of(&[window(40.0, 90)], 0), None);
    }
}
