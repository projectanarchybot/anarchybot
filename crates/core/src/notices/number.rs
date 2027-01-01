//! Sets a number of WhatsApp up at its service: where it is to call and the ready messages it
//! approves. Done when the number is connected, when the server starts and when its address
//! changes, and asked again without doing twice what is done.

use std::{sync::Arc, time::Duration};

use anarchy_tools::{Review, SetupError};
use tokio::time::sleep;

use super::words;
use crate::{Core, Inner, log};

/// How long until the review, or a service that did not answer, is asked again.
const FIRST_AGAIN: Duration = Duration::from_secs(1);
const LONGEST_AGAIN: Duration = Duration::from_secs(15 * 60);

/// How the setting up of the number stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NumberState {
    #[default]
    Configuring,
    Ready,
    Failed(NumberProblem),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberProblem {
    /// Nothing on the internet reaches the server.
    NoAddress,
    Key,
    Account,
    /// The key does not allow what is named.
    Permission(&'static str),
    /// The review turned a ready message down.
    Rejected,
    Unreachable,
    Failed,
}

impl From<SetupError> for NumberProblem {
    fn from(error: SetupError) -> Self {
        match error {
            SetupError::Unreachable => Self::Unreachable,
            SetupError::Key => Self::Key,
            SetupError::Permission(name) => Self::Permission(name),
            SetupError::Account => Self::Account,
            SetupError::Failed => Self::Failed,
        }
    }
}

/// What is known of the latest setting up. Whoever begins one leaves the one before without a say.
#[derive(Debug, Default)]
pub(super) struct Setting {
    turn: u64,
    pub(super) state: NumberState,
}

impl Inner {
    /// Sets the connected number up in the background.
    pub(crate) fn set_up_number(self: &Arc<Self>) {
        let turn = {
            let mut setting = self.notices.setting();
            setting.turn += 1;
            setting.state = NumberState::Configuring;
            setting.turn
        };
        let inner = Arc::clone(self);
        self.spawn(async move { inner.follow_number(turn).await });
    }

    /// Goes on until the number is set up or cannot be, or another setting up began.
    async fn follow_number(&self, turn: u64) {
        let mut wait = FIRST_AGAIN;
        let mut called = None;
        loop {
            let state = match self.number_step(&mut called).await {
                Ok(None) => return,
                Ok(Some(Review::Approved)) => NumberState::Ready,
                Ok(Some(Review::Pending)) => NumberState::Configuring,
                Ok(Some(Review::Rejected)) => NumberState::Failed(NumberProblem::Rejected),
                Err(problem) => NumberState::Failed(problem),
            };
            let goes_on = matches!(
                state,
                NumberState::Configuring | NumberState::Failed(NumberProblem::Unreachable)
            );
            {
                let mut setting = self.notices.setting();
                if setting.turn != turn {
                    return;
                }
                setting.state = state;
            }
            if !goes_on {
                return;
            }
            sleep(wait).await;
            wait = (wait * 2).min(LONGEST_AGAIN);
        }
    }

    /// Has the service call the server, once, and asks how the ready messages stand. `None` when
    /// no number is connected.
    async fn number_step(
        &self,
        called: &mut Option<anarchy_tools::NumberAccount>,
    ) -> Result<Option<Review>, NumberProblem> {
        let connected = self.whatsapp_number().await.map_err(|error| {
            log("could not read the number of WhatsApp", &error);
            NumberProblem::Key
        })?;
        let Some((cloud, number, keys)) = connected else {
            return Ok(None);
        };
        let address = self.notices.address();
        let address = address.filter(|address| address.starts_with("https://"));
        let address = address.ok_or(NumberProblem::NoAddress)?;
        // One at a time, so that nothing is made twice.
        let _one = self.notices.registering.lock().await;
        let account = match called {
            Some(account) => account,
            None => {
                let account = cloud.account().await?;
                let address = format!("{address}/whatsapp");
                cloud
                    .call_at(&account, &keys.secret, &address, &keys.check)
                    .await?;
                called.insert(account)
            }
        };
        let language = words::of(number.language);
        let review = cloud
            .ready_messages(account, language.template_language, &language.templates)
            .await?;
        Ok(Some(review))
    }
}

impl Core {
    /// Sets the number up again, after what was refused was put right.
    /// How it goes is told with the settings.
    pub fn retry_whatsapp(&self) {
        self.inner.set_up_number();
    }
}
