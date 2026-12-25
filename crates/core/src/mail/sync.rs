//! Seeing what is new in each inbox, on the one clock: the automations are told, what was
//! answered is no longer waited for, and what nobody answered in time becomes a reminder.

use std::{
    sync::{Arc, PoisonError},
    time::Duration,
};

use anarchy_store::{
    MailAccount, MailAccountId, MailAwaited, MailLook, MailNews, PersonId, SourceError, Tally,
};
use anarchy_tools::{Criterion, MailBytes};
use jiff::Timestamp;

use super::reading::{INBOX, MOST_BYTES, Place, Reference, headers};
use crate::{
    CoreError, Event, Inner,
    items::{ItemInput, schedule},
    log, now,
    prompt::cut_line,
    triggers::told as fields,
};

/// How long an inbox is left before it is looked at again.
const EVERY: Duration = Duration::from_secs(10 * 60);
/// New messages told of in one look; what came before them is let go.
const MOST_NEW: usize = 100;
/// Messages of each inbox passed through a look at what already happened, the newest.
const MOST_PAST: usize = 500;
/// Characters of the title of a reminder.
const TITLE: usize = 200;

fn in_inbox(account: &MailAccount, uid_validity: u32, uid: u32) -> Reference {
    Reference {
        account: account.id.to_string(),
        place: Place::Inbox,
        uid_validity,
        uid,
    }
}

/// What an automation is told of a message.
fn told(
    account: &MailAccount,
    reference: &Reference,
    message: &MailBytes,
) -> (MailNews, Vec<String>) {
    let read = headers(&message.bytes);
    let data = fields([
        ("from", read.from.written()),
        ("subject", read.subject),
        ("account", account.name.clone()),
        ("message", reference.written()),
    ]);
    let news = MailNews {
        message_id: read.message_id,
        key: reference.written(),
        data,
    };
    (news, read.references)
}

impl Inner {
    /// Passes through a tally the messages of a person that arrived since `from`, as they would
    /// have been told.
    pub(crate) async fn mail_past(
        self: &Arc<Self>,
        person: PersonId,
        from: i64,
        tally: &mut Tally,
    ) -> Result<(), CoreError> {
        let since = Timestamp::from_millisecond(from).map_err(|_| CoreError::Invalid("no time"))?;
        let since = since.strftime("%d-%b-%Y").to_string();
        for account in self.store.mail_accounts(Some(person)).await? {
            let mut session = self.session(&account).await?;
            let selected = session.select(INBOX, false).await.map_err(super::refused)?;
            let uids = session
                .search(&[Criterion::Since(&since)])
                .await
                .map_err(super::refused)?;
            let newest = &uids[uids.len().saturating_sub(MOST_PAST)..];
            let found = session.headers(newest).await.map_err(super::refused)?;
            session.done(self);
            for message in &found {
                let reference = in_inbox(&account, selected.uid_validity, message.uid);
                let (news, _) = told(&account, &reference, message);
                let at = headers(&message.bytes).at;
                // The server looks by days; the moment is looked at here.
                if at >= from {
                    tally.add(at, &news.data);
                }
            }
        }
        Ok(())
    }

    /// What is new in the inbox since the last look. Nothing is news at the first one, nor when
    /// the server numbers the messages again.
    async fn look(self: &Arc<Self>, account: &MailAccount) -> Result<MailLook, CoreError> {
        let rules = self.store.mail_rules(account.person_id.clone()).await?;
        let answered = self.store.invites_any(account.person_id.clone()).await?;
        let mut session = self.session(account).await?;
        let change = !rules.is_empty();
        let selected = session
            .select(INBOX, change)
            .await
            .map_err(super::refused)?;
        let last = account
            .last_uid
            .filter(|_| account.uid_validity == Some(selected.uid_validity));
        let mut look = MailLook {
            uid_validity: selected.uid_validity,
            last_uid: selected.uid_next.saturating_sub(1),
            ..MailLook::default()
        };
        if let Some(last) = last {
            let uids = session
                .search(&[Criterion::After(last)])
                .await
                .map_err(super::refused)?;
            let newest = &uids[uids.len().saturating_sub(MOST_NEW)..];
            let found = session.headers(newest).await.map_err(super::refused)?;
            look.last_uid = uids.last().copied().unwrap_or(last).max(look.last_uid);
            let mut replies = Vec::new();
            if answered {
                for message in &found {
                    if self.may_answer_invite(message) {
                        let whole = session.message(message.uid, MOST_BYTES).await;
                        replies.extend(whole.map_err(super::refused)?);
                    }
                }
            }
            let moved = self.separate(account, &mut session, &rules, last).await;
            for message in &found {
                let reference = moved.get(&message.uid).cloned();
                let reference = reference
                    .unwrap_or_else(|| in_inbox(account, selected.uid_validity, message.uid));
                let (news, answered) = told(account, &reference, message);
                look.unread |= !message.seen;
                look.news.push(news);
                look.answered.extend(answered);
            }
            session.done(self);
            for reply in replies {
                self.take_invite_answer(account.person_id.clone(), &reply.bytes)
                    .await;
            }
            return Ok(look);
        }
        session.done(self);
        Ok(look)
    }

    /// Looks at an inbox, and chases what was not answered in time. An account that does not
    /// answer is told of with it; only the errors of this server come out.
    pub(super) async fn look_at_mail(
        self: &Arc<Self>,
        account: MailAccount,
    ) -> Result<(), CoreError> {
        let at = now();
        self.looked_at_mail(account.id.clone(), at);
        let look = match self.look(&account).await {
            Ok(look) => look,
            Err(CoreError::Store(error)) => return Err(error.into()),
            Err(error) => {
                let kept = match error {
                    CoreError::Offline => SourceError::Offline,
                    CoreError::Invalid(_) => SourceError::Refused,
                    _ => SourceError::Unreadable,
                };
                if self.store.fail_mail_account(&account, kept, now()).await? {
                    self.tell(Event::Mail);
                }
                return Ok(());
            }
        };
        let arrived = !look.news.is_empty();
        if self.store.save_mail_look(&account, look, at).await? {
            self.tell(Event::Mail);
        }
        if arrived {
            self.rescheduled.notify_one();
        }
        // Only after the look, so that an answer that is there counts.
        for awaited in self.store.claim_mail_chases(account.id.clone(), at).await? {
            if let Err(error) = self.chase(&account, &awaited).await {
                // Kept, to be tried at the next look.
                self.store.await_mail(awaited).await?;
                return Err(error);
            }
        }
        Ok(())
    }

    /// The reminder that nobody answered.
    async fn chase(
        self: &Arc<Self>,
        account: &MailAccount,
        awaited: &MailAwaited,
    ) -> Result<(), CoreError> {
        let person = account.person_id.clone();
        let (zone, _) = self.zone_of(Some(person.clone())).await?;
        let date =
            schedule::local(&zone, now()).map(|now| now.strftime("%Y-%m-%dT%H:%M").to_string());
        let who = [&awaited.name, &awaited.recipient];
        let who = who.into_iter().find(|one| !one.is_empty());
        let title = format!("{}: {}", who.map_or("", String::as_str), awaited.subject);
        let reminder = ItemInput {
            kind: Some("reminder".to_owned()),
            title: Some(cut_line(&title, TITLE)),
            date,
            ..ItemInput::default()
        };
        let writing = self.writing_of(person).await?;
        self.put_items(writing, vec![reminder]).await?;
        self.tell(Event::Mail);
        Ok(())
    }

    fn looked_at_mail(&self, id: MailAccountId, at: i64) {
        let checked = self.mail.checked.lock();
        // Nothing done under this lock can panic.
        checked
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, at);
    }

    /// The accounts to look at, each with when it is due.
    async fn mail_due(&self) -> Result<Vec<(i64, MailAccount)>, CoreError> {
        let accounts = self.store.mail_accounts(None).await?;
        let checked = self.mail.checked.lock();
        // Nothing done under this lock can panic.
        let checked = checked.unwrap_or_else(PoisonError::into_inner);
        let every = i64::try_from(EVERY.as_millis()).unwrap_or(i64::MAX);
        Ok(accounts
            .into_iter()
            .map(|account| {
                let due = checked.get(&account.id).map_or(0, |at| at + every);
                (due, account)
            })
            .collect())
    }

    pub(crate) async fn next_mail_at(&self) -> Result<Option<i64>, CoreError> {
        let due = self.mail_due().await?;
        Ok(due.into_iter().map(|(at, _)| at).min())
    }

    /// Starts a look at each account that is due, without holding the clock for any.
    pub(crate) async fn check_due_mail(self: &Arc<Self>, at: i64) -> Result<(), CoreError> {
        for (due, account) in self.mail_due().await? {
            if due > at {
                continue;
            }
            self.looked_at_mail(account.id.clone(), at);
            let inner = Arc::clone(self);
            self.spawn(async move {
                if let Err(error) = inner.look_at_mail(account).await {
                    log("could not look at an e-mail account", &error);
                }
            });
        }
        Ok(())
    }
}
