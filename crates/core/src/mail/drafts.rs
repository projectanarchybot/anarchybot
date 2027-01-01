//! Drafts of our own, which the person sees and changes, and what is handed to the server: a
//! draft, as it is, after their yes and the moment in which they may still stop it.

use std::{sync::Arc, time::Duration};

use anarchy_store::{
    AgentId, ConversationId, MailAccount, MailAwaited, MailDraft, MailDraftId, PersonId, StoreError,
};
use anarchy_tools::{Criterion, Envelope, Imap, MailError, keeps_sent, submit};
use jiff::Timestamp;
use serde::Deserialize;
use tokio::time::sleep;

use super::{
    compose::{Letter, Mailbox, mailbox},
    endpoint,
    reading::{Contact, Place, Reference, name_of_place},
    refused,
};
use crate::{Core, CoreError, Event, Inner, log, now};

const MOST_RECIPIENTS: usize = 50;
const MOST_DRAFTS: usize = 100;
const LONGEST_SUBJECT: usize = 500;
/// Characters of the text: the whole of it is shown before it goes.
const LONGEST_TEXT: usize = 20_000;
pub(super) const MOST_DAYS: u32 = 365;
const DAY: i64 = 24 * 60 * 60 * 1000;
/// How long a server that keeps what it takes may need to show its copy.
const COPY_SHOWS_IN: Duration = Duration::from_secs(2);

/// What a server took, of which the copy among what was sent may still be owed.
pub(crate) struct SentLetter {
    pub(crate) message_id: String,
    message: String,
}

/// A draft as it is written: what is left out stays as it was.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct DraftInput {
    /// Of one there is.
    pub id: Option<MailDraftId>,
    /// The id or name of who sends it. Needed when there are several.
    pub account: Option<String>,
    pub to: Option<Vec<String>>,
    pub cc: Option<Vec<String>>,
    pub bcc: Option<Vec<String>>,
    pub subject: Option<String>,
    pub text: Option<String>,
    /// The id of the message it answers.
    pub reply_to: Option<String>,
    /// The `message_id` of one sent that nobody answered, which this one chases.
    pub follows: Option<String>,
    /// Whether the signature of the account goes at the end.
    pub signed: Option<bool>,
}

fn mailboxes(typed: &[String]) -> Result<Vec<Mailbox>, CoreError> {
    typed.iter().map(|one| mailbox(one)).collect()
}

/// The draft as it is kept, or why it cannot be.
fn checked(draft: MailDraft) -> Result<MailDraft, CoreError> {
    let all = [&draft.to, &draft.cc, &draft.bcc];
    if all.iter().map(|one| one.len()).sum::<usize>() > MOST_RECIPIENTS {
        return Err(CoreError::Invalid("too many people to send to"));
    }
    for typed in all {
        mailboxes(typed)?;
    }
    if draft.subject.chars().count() > LONGEST_SUBJECT || draft.subject.contains(char::is_control) {
        return Err(CoreError::Invalid("this subject cannot be used"));
    }
    if draft.text.chars().count() > LONGEST_TEXT {
        return Err(CoreError::Invalid("the text is too long"));
    }
    Ok(draft)
}

/// The message a draft is, from the account that sends it.
pub(super) fn letter(account: &MailAccount, draft: &MailDraft) -> Result<Letter, CoreError> {
    let text = match account.signature.as_str() {
        "" => draft.text.clone(),
        _ if !draft.signed => draft.text.clone(),
        signature => format!("{}\n\n{signature}", draft.text.trim_end()),
    };
    Ok(Letter {
        from: Mailbox {
            name: String::new(),
            address: account.sends_as().to_owned(),
        },
        to: mailboxes(&draft.to)?,
        cc: mailboxes(&draft.cc)?,
        bcc: mailboxes(&draft.bcc)?,
        subject: draft.subject.clone(),
        text,
        in_reply_to: draft.in_reply_to.clone(),
        references: draft.references.clone(),
        files: draft
            .files
            .iter()
            .map(|file| (file.name.clone(), file.bytes))
            .collect(),
        calendar: None,
    })
}

/// Who else had a message, to answer everybody: without who the answer is for, without the
/// person by any of their addresses, and each once.
fn others(had: impl Iterator<Item = String>, own: Vec<String>) -> Vec<String> {
    let mut seen: Vec<String> = own.iter().map(|one| one.to_lowercase()).collect();
    had.filter(|written| {
        let Ok(one) = mailbox(written) else {
            return false;
        };
        let address = one.address.to_lowercase();
        let new = !seen.contains(&address);
        if new {
            seen.push(address);
        }
        new
    })
    .collect()
}

/// The subject of what answers or chases a message of this one.
fn again(subject: String) -> String {
    if subject.to_ascii_lowercase().starts_with("re:") {
        subject
    } else {
        format!("Re: {subject}")
    }
}

impl Inner {
    /// Makes or changes a draft. It goes to no server. `by` is the agent who writes it and
    /// where, absent when the person does.
    pub(crate) async fn write_draft(
        self: &Arc<Self>,
        person: PersonId,
        input: DraftInput,
        by: Option<(AgentId, ConversationId)>,
    ) -> Result<MailDraft, CoreError> {
        let reply = input
            .reply_to
            .as_deref()
            .map(Reference::parse)
            .transpose()?;
        let before = match &input.id {
            Some(id) => Some(self.store.mail_draft(person.clone(), id.clone()).await?),
            None => {
                let drafts = self.store.mail_drafts(person.clone()).await?;
                if drafts.len() >= MOST_DRAFTS {
                    return Err(CoreError::Invalid("there are too many drafts"));
                }
                None
            }
        };
        let follows = match &input.follows {
            Some(message_id) => {
                let awaited = self.store.mail_awaited(person.clone()).await?;
                let found = awaited
                    .into_iter()
                    .find(|one| one.message_id == *message_id);
                Some(found.ok_or(StoreError::NotFound("message"))?)
            }
            None => None,
        };
        let account = input
            .account
            .or_else(|| before.as_ref().map(|one| one.account_id.to_string()))
            .or_else(|| reply.as_ref().map(|one| one.account.clone()))
            .or_else(|| follows.as_ref().map(|one| one.account_id.to_string()));
        let mut accounts = self
            .mail_accounts_of(person.clone(), account.as_deref())
            .await?;
        if accounts.len() > 1 {
            return Err(CoreError::Invalid("say which account sends it"));
        }
        let account = accounts.pop().ok_or(StoreError::NotFound("account"))?;
        let mut draft = before.unwrap_or_else(|| MailDraft {
            id: MailDraftId::random(),
            person_id: person.clone(),
            account_id: account.id.clone(),
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            subject: String::new(),
            text: String::new(),
            in_reply_to: None,
            references: Vec::new(),
            answers: None,
            agent_id: None,
            conversation_id: None,
            changed_at: 0,
            signed: true,
            everyone: Vec::new(),
            files: Vec::new(),
        });
        draft.account_id = account.id;
        draft.to = input.to.unwrap_or(draft.to);
        draft.cc = input.cc.unwrap_or(draft.cc);
        draft.bcc = input.bcc.unwrap_or(draft.bcc);
        draft.subject = input.subject.unwrap_or(draft.subject);
        draft.text = input.text.unwrap_or(draft.text);
        draft.signed = input.signed.unwrap_or(draft.signed);
        if let Some((agent_id, conversation_id)) = by {
            draft.agent_id = Some(agent_id);
            draft.conversation_id = Some(conversation_id);
        }
        if let Some(awaited) = follows {
            if draft.to.is_empty() {
                let back = Contact {
                    name: awaited.name,
                    address: awaited.recipient,
                };
                draft.to = vec![back.written()];
            }
            if draft.subject.is_empty() {
                draft.subject = again(awaited.subject);
            }
            draft.references = vec![awaited.message_id.clone()];
            draft.in_reply_to = Some(awaited.message_id);
        }
        if let Some(reply) = &reply {
            let (_, answered) = self.mail_headers(person.clone(), reply).await?;
            let back = answered.reply_to.unwrap_or(answered.from).written();
            let mut own = vec![back.clone()];
            for account in self.store.mail_accounts(Some(person)).await? {
                own.extend([account.address, account.other_address, account.user]);
            }
            let own = own.iter().filter_map(|one| mailbox(one).ok());
            let had = answered.to.into_iter().chain(answered.cc);
            draft.everyone = others(had, own.map(|one| one.address).collect());
            if draft.to.is_empty() {
                draft.to = vec![back];
            }
            if draft.subject.is_empty() {
                draft.subject = again(answered.subject);
            }
            draft.answers = Some(reply.written());
            draft.references = answered.references;
            draft.references.extend(answered.message_id.clone());
            draft.in_reply_to = answered.message_id;
        }
        // Different for every change, so that what was shown is told apart from what is there.
        draft.changed_at = now().max(draft.changed_at + 1);
        let draft = checked(draft)?;
        self.store.put_mail_draft(draft.clone()).await?;
        self.tell(Event::Mail);
        Ok(draft)
    }

    /// Hands a held draft to the server. What failed says whether it may have gone.
    pub(super) async fn deliver(
        self: &Arc<Self>,
        draft: &MailDraft,
        chase_days: Option<u32>,
    ) -> Result<(MailAccount, SentLetter), (&'static str, CoreError)> {
        let refusing = |error: CoreError| ("refused", error);
        let person = draft.person_id.clone();
        let (account, letter) = self.ready_to_send(draft).await.map_err(refusing)?;
        let files = self.store.mail_file_contents(draft.id.clone()).await;
        let files = files.map_err(|error| refusing(error.into()))?;
        let recipients = letter.recipients();
        let sent = self.send_letter(&account, &letter, &files).await?;
        let name = letter.to.first().map(|one| one.name.clone());
        let at = now();
        // What this one chases is waited for through it from now on, or not at all.
        if let Some(chased) = draft.in_reply_to.clone() {
            let chased = self
                .store
                .stop_awaiting_mail(person, account.id.clone(), chased);
            match chased.await {
                Ok(()) | Err(StoreError::NotFound(_)) => {}
                Err(error) => log("could not stop waiting for what was chased", &error),
            }
        }
        if let Some(days) = chase_days {
            let awaited = MailAwaited {
                name: name.unwrap_or_default(),
                account_id: account.id.clone(),
                message_id: sent.message_id.clone(),
                recipient: recipients.first().cloned().unwrap_or_default(),
                subject: draft.subject.clone(),
                sent_at: at,
                chase_at: at + i64::from(days) * DAY,
            };
            if let Err(error) = self.store.await_mail(awaited).await {
                log("could not wait for an answer", &error);
            }
        }
        Ok((account, sent))
    }

    /// Hands a letter to the server of the account, and returns what went: the caller then has its
    /// copy kept. What failed says whether it may have gone.
    pub(crate) async fn send_letter(
        self: &Arc<Self>,
        account: &MailAccount,
        letter: &Letter,
        files: &[(String, Vec<u8>)],
    ) -> Result<SentLetter, (&'static str, CoreError)> {
        let refusing = |error: CoreError| ("refused", error);
        let from = letter.from.address.clone();
        let domain = from.rsplit_once('@').map_or("", |(_, one)| one);
        let message_id = format!("{}@{domain}", uuid::Uuid::new_v4().simple());
        let (zone, _) = self
            .zone_of(Some(account.person_id.clone()))
            .await
            .map_err(|error| refusing(error.into()))?;
        let zoned = Timestamp::from_millisecond(now())
            .unwrap_or_default()
            .to_zoned_datetime(zone);
        let message = letter.message(&message_id, &zoned, files);
        let recipients = letter.recipients();
        let key = self.mail_key(account).await.map_err(refusing)?;
        let envelope = Envelope {
            from: &from,
            to: &recipients,
            message: Some(&message),
        };
        let smtp = endpoint(&account.smtp);
        let sent = submit(&smtp, self.mail.public_only, &key, Some(envelope)).await;
        if let Err(error) = sent {
            let why = match error {
                MailError::Unreachable => "offline",
                MailError::Unsure => "unsure",
                _ => "refused",
            };
            return Err((why, refused(error)));
        }
        Ok(SentLetter {
            message_id,
            message,
        })
    }

    /// The account a draft goes from and the message it is, when it can be sent at all.
    pub(super) async fn ready_to_send(
        &self,
        draft: &MailDraft,
    ) -> Result<(MailAccount, Letter), CoreError> {
        let person = draft.person_id.clone();
        let account = self.mail_account(person, &draft.account_id).await?;
        let letter = letter(&account, draft)?;
        if letter.recipients().is_empty() {
            return Err(CoreError::Invalid("say who it goes to"));
        }
        self.mail_key(&account).await?;
        Ok((account, letter))
    }

    /// Keeps a copy of what went among what was sent, unless the server has one. Called once it
    /// is on record that it went: a stop while the copy is awaited leaves nothing in doubt.
    pub(crate) async fn keep_copy(self: &Arc<Self>, account: &MailAccount, sent: &SentLetter) {
        if keeps_sent(&account.smtp.host) {
            return;
        }
        sleep(COPY_SHOWS_IN).await;
        if let Err(error) = self.copy_unless_there(account, sent).await {
            // It went all the same.
            log("could not keep a copy of what was sent", &error);
        }
    }

    /// Some servers keep what they take by themselves, whatever their name.
    async fn copy_unless_there(
        self: &Arc<Self>,
        account: &MailAccount,
        sent: &SentLetter,
    ) -> Result<(), CoreError> {
        let mut session = self.session(account).await?;
        let imap: &mut Imap = &mut session;
        let folder = name_of_place(imap, &Place::Sent).await?;
        let found = match imap.select(&folder, false).await {
            Ok(_) => imap.search(&[Criterion::MessageId(&sent.message_id)]).await,
            Err(error) => Err(error),
        };
        // What cannot be looked for is kept: two copies are better than none.
        if !found.is_ok_and(|found| !found.is_empty()) {
            imap.append(&folder, sent.message.as_bytes())
                .await
                .map_err(refused)?;
        }
        session.done(self);
        Ok(())
    }
}

impl Core {
    /// The drafts of a person, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_drafts(&self, person: PersonId) -> Result<Vec<MailDraft>, CoreError> {
        Ok(self.inner.store.mail_drafts(person).await?)
    }

    /// Makes or changes a draft of a person, and returns it as kept.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be written so, or there is no such draft, account or message.
    pub async fn put_mail_draft(
        &self,
        person: PersonId,
        draft: DraftInput,
    ) -> Result<MailDraft, CoreError> {
        self.inner.write_draft(person, draft, None).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such draft.
    pub async fn remove_mail_draft(
        &self,
        person: PersonId,
        id: MailDraftId,
    ) -> Result<(), CoreError> {
        self.inner.store.remove_mail_draft(person, id).await?;
        self.inner.tell(Event::Mail);
        Ok(())
    }

    /// Sends a draft the person pressed to send. `changed_at` is of what they saw: one changed
    /// since is not sent. With `chase_days`, a reminder comes when nobody answers in that time.
    ///
    /// # Errors
    ///
    /// Fails when there is no such draft, it changed, or the server does not take it.
    pub async fn send_mail_draft(
        &self,
        person: PersonId,
        id: MailDraftId,
        changed_at: i64,
        chase_days: Option<u32>,
    ) -> Result<(), CoreError> {
        let draft = self.inner.store.mail_draft(person, id).await?;
        if draft.changed_at != changed_at {
            return Err(StoreError::Changed.into());
        }
        let going = self.inner.hold_draft(&draft, chase_days).await?;
        // With no time to stop it, whoever pressed is told how it went.
        if self.inner.mail.hold.is_zero() {
            going.await.map_err(|_| StoreError::Stopped)??;
        }
        Ok(())
    }

    /// The messages of a person that still wait for an answer.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_awaited(&self, person: PersonId) -> Result<Vec<MailAwaited>, CoreError> {
        Ok(self.inner.store.mail_awaited(person).await?)
    }

    /// # Errors
    ///
    /// Fails when the person waits for no such message.
    pub async fn stop_awaiting_mail(
        &self,
        person: PersonId,
        account: anarchy_store::MailAccountId,
        message_id: String,
    ) -> Result<(), CoreError> {
        self.inner
            .store
            .stop_awaiting_mail(person, account, message_id)
            .await?;
        self.inner.tell(Event::Mail);
        Ok(())
    }
}
