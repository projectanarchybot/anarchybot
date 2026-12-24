//! What arrives in the inboxes of a person from a moment on, for the code a site sends. Nothing is
//! marked as read, and nothing of a message is followed.

use std::sync::Arc;

use anarchy_store::{MailAccount, PersonId};
use anarchy_tools::Criterion;

use super::{
    reading::{INBOX, MOST_BYTES, headers, subject_and_text},
    refused,
};
use crate::{CoreError, Inner, log};

/// The latest messages looked at of what arrived in one inbox.
const MOST_ARRIVED: usize = 20;

/// Where an inbox ended at some moment.
#[derive(Debug, Clone)]
pub(crate) struct InboxEnd {
    account: MailAccount,
    uid_validity: u32,
    last: u32,
}

/// The words of a message that arrived.
pub(crate) struct Arrived {
    pub(crate) subject: String,
    pub(crate) text: String,
}

impl Inner {
    /// Where every inbox of a person ends now. One that does not answer is left out.
    pub(crate) async fn inbox_ends(
        self: &Arc<Self>,
        person: PersonId,
    ) -> Result<Vec<InboxEnd>, CoreError> {
        let mut ends = Vec::new();
        for account in self.store.mail_accounts(Some(person)).await? {
            match self.inbox_end(account).await {
                Ok(end) => ends.push(end),
                Err(error) => log("could not read an e-mail account", &error),
            }
        }
        Ok(ends)
    }

    async fn inbox_end(self: &Arc<Self>, account: MailAccount) -> Result<InboxEnd, CoreError> {
        let mut session = self.session(&account).await?;
        let selected = session.select(INBOX, false).await.map_err(refused)?;
        session.done(self);
        Ok(InboxEnd {
            account,
            uid_validity: selected.uid_validity,
            last: selected.uid_next.saturating_sub(1),
        })
    }

    /// The messages that arrived after `end` from a sender that `of` takes.
    pub(crate) async fn arrived_after(
        self: &Arc<Self>,
        end: &InboxEnd,
        of: impl Fn(&str) -> bool,
    ) -> Result<Vec<Arrived>, CoreError> {
        let mut session = self.session(&end.account).await?;
        let selected = session.select(INBOX, false).await.map_err(refused)?;
        let mut arrived = Vec::new();
        // Numbered anew, what was there before could not be told from what came.
        if selected.uid_validity == end.uid_validity {
            let after = [Criterion::After(end.last)];
            let uids = session.search(&after).await.map_err(refused)?;
            let newest = &uids[uids.len().saturating_sub(MOST_ARRIVED)..];
            let found = session.headers(newest).await.map_err(refused)?;
            for head in found {
                if !of(&headers(&head.bytes).from.address) {
                    continue;
                }
                let whole = session.message(head.uid, MOST_BYTES).await;
                let whole = whole.map_err(refused)?;
                if let Some((subject, text)) =
                    whole.and_then(|whole| subject_and_text(&whole.bytes))
                {
                    arrived.push(Arrived { subject, text });
                }
            }
        }
        session.done(self);
        Ok(arrived)
    }
}
