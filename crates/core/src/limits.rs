//! What happens when a usage limit is reached: nothing by itself, unless the person chose to
//! wait for it to come back, or to go to another of their accounts.

use anarchy_engine::QuotaWindow;
use anarchy_store::{Account, AccountId, AgentId, Choices, ConversationId, Via};

use crate::{Core, CoreError, Inner, log, now};

/// A window this full is the one that stopped the turn.
const FULL: f64 = 99.5;
/// How long an account is taken to have no room when its tool did not say when the limit ends.
const UNTOLD_LIMIT: i64 = 60 * 60 * 1000;

/// What becomes of a turn that reached a limit.
pub(crate) enum AtLimit {
    /// The person decides.
    Stop,
    /// It goes on by itself when the limit comes back.
    Wait,
    /// It goes on now, in this account.
    Switch(AccountId),
}

/// When the limit that stopped a turn comes back, in milliseconds, when the tool said.
pub(crate) fn reset_of(windows: &[QuotaWindow], now: i64) -> Option<i64> {
    let seconds = windows
        .iter()
        .filter(|window| window.used_percent >= FULL)
        .filter_map(|window| window.resets_at)
        .max()?;
    let at = i64::try_from(seconds).ok()?.checked_mul(1000)?;
    (at > now).then_some(at)
}

fn has_room(account: &Account, now: i64) -> bool {
    account.limited_at.is_none_or(|limited_at| {
        let until = account
            .resets_at
            .filter(|resets_at| *resets_at > limited_at)
            .unwrap_or_else(|| limited_at.saturating_add(UNTOLD_LIMIT));
        until <= now
    })
}

impl Inner {
    pub(crate) async fn at_limit(&self, via: &Via, resets_at: Option<i64>) -> AtLimit {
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
                && let Some(other) = self.account_with_room(account).await
            {
                return AtLimit::Switch(other);
            }
        }
        if choices.auto_wait && resets_at.is_some() {
            AtLimit::Wait
        } else {
            AtLimit::Stop
        }
    }

    /// Another account of the same tool that can answer now, the one in use before any other.
    async fn account_with_room(&self, limited: &Account) -> Option<AccountId> {
        let mut accounts = match self.store.accounts().await {
            Ok(accounts) => accounts,
            Err(error) => {
                log("could not read the accounts", &error);
                return None;
            }
        };
        accounts.retain(|one| one.engine == limited.engine && one.id != limited.id);
        accounts.sort_by_key(|one| !one.chosen);
        let now = now();
        for account in accounts.into_iter().filter(|one| has_room(one, now)) {
            if account.key.is_some() || self.probe_account(&account).await.signed_in {
                return Some(account.id);
            }
        }
        None
    }

    /// Puts an account in use and takes up again what the limit stopped.
    pub(crate) async fn go_on_with(
        &self,
        account: AccountId,
        conversation_id: &ConversationId,
        agent_id: &AgentId,
    ) {
        let gone_on = async {
            self.choose(account).await?;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(used_percent: f64, resets_at: u64) -> QuotaWindow {
        QuotaWindow {
            minutes: None,
            used_percent,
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
