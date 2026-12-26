//! What a person sets about what is asked of them: the leaves they gave and may take back, how
//! long a request waits, the e-mail about a long wait and the codes for a chat.

use anarchy_store::{ApprovalId, PersonId, RequestWaits, Standing};
use serde::Serialize;

use crate::{Core, CoreError, Event, now};

const HOUR: i64 = 60 * 60 * 1000;
/// How long a request may be chosen to wait: an hour to a week.
const WAITS: [i64; 5] = [HOUR, 6 * HOUR, 24 * HOUR, 3 * 24 * HOUR, 7 * 24 * HOUR];

/// How what is asked of a person waits, as their page shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    /// In milliseconds, as it stands for them.
    pub lasts: i64,
    pub mail: bool,
    /// Whether they have an account an e-mail can go from.
    pub mail_account: bool,
}

/// A code to type in a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCode {
    pub code: String,
    pub expires_at: i64,
}

impl Core {
    /// What goes without asking among what the person sees and may change.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn standing(&self, person: PersonId) -> Result<Vec<Standing>, CoreError> {
        Ok(self.inner.store.standing(person).await?)
    }

    /// Takes back one leave, or every one the person is shown.
    ///
    /// # Errors
    ///
    /// Fails when there is no such leave, or it cannot be saved.
    pub async fn take_back_leave(
        &self,
        person: PersonId,
        key: Option<String>,
    ) -> Result<(), CoreError> {
        self.inner.store.take_back_leave(person, key).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting_of_person(&self, person: PersonId) -> Result<Waiting, CoreError> {
        let chosen = self.inner.store.request_waits(person.clone()).await?;
        let accounts = self.inner.store.mail_accounts(Some(person)).await?;
        Ok(Waiting {
            lasts: chosen.lasts.unwrap_or_else(|| self.usual_wait()),
            mail: chosen.mail,
            mail_account: !accounts.is_empty(),
        })
    }

    /// Sets how long what is asked from now on waits, and whether an e-mail tells of a long wait.
    ///
    /// # Errors
    ///
    /// Fails when the time is not one of those offered, or cannot be saved.
    pub async fn set_waiting(
        &self,
        person: PersonId,
        lasts: i64,
        mail: bool,
    ) -> Result<(), CoreError> {
        // The server's own time, which the page shows as it is, is one of them.
        if !WAITS.contains(&lasts) && lasts != self.usual_wait() {
            return Err(CoreError::Invalid("choose one of the times offered"));
        }
        let waits = RequestWaits {
            lasts: Some(lasts),
            mail,
        };
        self.inner.store.set_request_waits(person, waits).await?;
        // The next e-mail may be due now.
        self.inner.wake.notify_one();
        Ok(())
    }

    fn usual_wait(&self) -> i64 {
        i64::try_from(self.inner.approval_lifetime.as_millis()).unwrap_or(i64::MAX)
    }

    /// The code by which the person says yes to a serious request from their chat. None when they
    /// have no chat, or typed too many wrong ones.
    ///
    /// # Errors
    ///
    /// Fails when the request does not wait for one, or a code cannot be made.
    pub async fn chat_code(
        &self,
        person: PersonId,
        id: ApprovalId,
    ) -> Result<Option<ShownCode>, CoreError> {
        let mut bytes = [0; 4];
        getrandom::fill(&mut bytes).map_err(|_| CoreError::Crypto)?;
        let fresh = format!("{:06}", u32::from_le_bytes(bytes) % 1_000_000);
        let found = self.inner.store.chat_code(id, person, fresh, now()).await?;
        Ok(found.map(|(code, expires_at)| ShownCode { code, expires_at }))
    }
}
