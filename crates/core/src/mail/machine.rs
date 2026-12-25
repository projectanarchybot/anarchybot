//! What a bot may not answer by itself, so that two machines never talk for ever: what a machine
//! sent, and the same person more than a few times an hour. A yes of the person is not by itself.

use std::sync::Arc;

use anarchy_store::{MailDraft, PersonId};

use super::reading::{Headers, Reference};
use crate::{CoreError, Inner, now};

const HOUR: i64 = 60 * 60 * 1000;
const MOST_AN_HOUR: u32 = 3;
/// Who writes these reads no answer.
const NOBODY_READS: [&str; 7] = [
    "noreply",
    "no-reply",
    "no_reply",
    "donotreply",
    "do-not-reply",
    "mailer-daemon",
    "postmaster",
];

fn no_reply(address: &str) -> bool {
    let local = address.split('@').next().unwrap_or_default();
    let local = local.to_ascii_lowercase();
    let local = local.split('+').next().unwrap_or_default();
    NOBODY_READS.iter().any(|one| local.starts_with(one))
}

fn of_a_machine(answered: &Headers) -> bool {
    answered.automatic || answered.newsletter || no_reply(&answered.from.address)
}

impl Inner {
    /// Refuses a draft that a bot may not send without the person, and notes one it may.
    pub(super) async fn may_answer_alone(
        self: &Arc<Self>,
        person: PersonId,
        draft: &MailDraft,
    ) -> Result<(), CoreError> {
        let (account, letter) = self.ready_to_send(draft).await?;
        let recipients = letter.recipients();
        let mut machine = recipients.iter().any(|one| no_reply(one));
        if !machine && let Some(answers) = &draft.answers {
            let reference = Reference::parse(answers)?;
            let (_, answered) = self.mail_headers(person, &reference).await?;
            machine = of_a_machine(&answered);
        }
        if machine {
            return Err(CoreError::Invalid(
                "a machine sent it, so it is never answered without the person",
            ));
        }
        let at = now();
        for recipient in &recipients {
            let sent = self
                .store
                .bot_sends(account.id.clone(), recipient.clone(), at - HOUR);
            if sent.await? >= MOST_AN_HOUR {
                return Err(CoreError::Invalid(
                    "this address was already written to three times this hour without the person",
                ));
            }
        }
        self.store
            .keep_bot_sends(account.id, recipients, at)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{super::reading::headers, *};

    #[test]
    fn what_a_machine_sent_is_told_apart() {
        let person = b"From: Ana <ana@example.com>\r\nAuto-Submitted: no\r\n\r\n";
        assert!(!of_a_machine(&headers(person)));
        for header in [
            "From: NoReply <no-reply@example.com>",
            "From: a@example.com\r\nAuto-Submitted: auto-replied",
            "From: a@example.com\r\nPrecedence: bulk",
            "From: a@example.com\r\nList-Id: <x.example.com>",
            "From: a@example.com\r\nX-Auto-Response-Suppress: All",
            "From: mailer-daemon@example.com",
        ] {
            let message = format!("{header}\r\n\r\n");
            assert!(of_a_machine(&headers(message.as_bytes())), "{header}");
        }
    }
}
