//! The e-mail about a request that waits for long, for whom turned it on: from their own account
//! to themselves, with the bot and the sort of thing asked and nothing of what it is.

use std::sync::Arc;

use anarchy_store::{Asked, Language, PersonId};

use super::{waiting::sort_of, words};
use crate::{
    CoreError, Inner, log,
    mail::{Letter, Mailbox},
    now,
};

impl Inner {
    /// Sends the e-mails whose time came. One that cannot be sent is not tried again.
    pub(crate) async fn mail_long_waits(self: &Arc<Self>) {
        let due = match self.store.take_request_mails(now()).await {
            Ok(due) => due,
            Err(error) => return log("could not look for requests that wait long", &error),
        };
        for (person, asked) in due {
            let inner = Arc::clone(self);
            // A mail server may be slow: the clock of the turns does not wait for it.
            self.tasks.spawn(async move {
                if let Err(error) = inner.mail_one_wait(person, &asked).await {
                    log("could not tell by e-mail of a request that waits", &error);
                }
            });
        }
    }

    async fn mail_one_wait(
        self: &Arc<Self>,
        person: PersonId,
        asked: &Asked,
    ) -> Result<(), CoreError> {
        let accounts = self.store.mail_accounts(Some(person.clone())).await?;
        let Some(account) = accounts.into_iter().next() else {
            return Ok(());
        };
        let words = words::of(self.language_of(person).await.unwrap_or(Language::Pt));
        let [subject, waits, open] = words.long_wait;
        let who = self.agent_name(&asked.agent_id).await?;
        let sort = words.sorts[sort_of(asked)][0];
        let themselves = Mailbox {
            name: String::new(),
            address: account.sends_as().to_owned(),
        };
        let letter = Letter {
            from: themselves.clone(),
            to: vec![themselves],
            cc: Vec::new(),
            bcc: Vec::new(),
            subject: subject.to_owned(),
            text: format!("{who} {waits}: {sort}.\n\n{open}"),
            in_reply_to: None,
            references: Vec::new(),
            files: Vec::new(),
            calendar: None,
        };
        let sent = self
            .send_letter(&account, &letter, &[])
            .await
            .map_err(|(_, error)| error)?;
        self.keep_copy(&account, &sent).await;
        Ok(())
    }
}
