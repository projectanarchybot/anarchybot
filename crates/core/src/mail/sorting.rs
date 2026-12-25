//! Filing messages away: into the archive or a folder of the person's, always by moving, which is
//! undone by moving back. Nothing is ever deleted.

use std::sync::Arc;

use anarchy_store::{MailAccountId, MailMove, PersonId, StoreError};
use anarchy_tools::{Criterion, Imap};

use super::{
    reading::{INBOX, Place, Reference, folder_for, headers},
    refused,
};
use crate::{Core, CoreError, Event, Inner, now};

const MOST_AT_ONCE: usize = 100;
const LONGEST_FOLDER: usize = 100;
/// Where to move to, and not the name of a folder.
pub(super) const ARCHIVE: &str = "archive";
/// What a server empties by itself.
const EMPTIED: [&str; 2] = ["\\Trash", "\\Junk"];

/// A folder name that can be typed: not empty, not long, and nothing a server reads as a pattern.
pub(super) fn usable_folder(name: &str) -> bool {
    (1..=LONGEST_FOLDER).contains(&name.chars().count())
        && !name.contains(|one: char| one.is_control() || "*%".contains(one))
}

/// The folder of the archive, or the one the person names, made when there is none.
pub(super) async fn destination(imap: &mut Imap, to: &str) -> Result<String, CoreError> {
    if to.eq_ignore_ascii_case(ARCHIVE) {
        // Some keep everything in one folder, and archiving is leaving the inbox.
        if let Some(found) = folder_for(imap, &["\\Archive", "\\All"]).await? {
            return Ok(found);
        }
        return imap.create("Archive").await.map_err(refused);
    }
    let name = imap.create(to).await.map_err(refused)?;
    let folders = imap.folders().await.map_err(refused)?;
    let emptied = folders.iter().any(|one| {
        one.name.eq_ignore_ascii_case(&name) && EMPTIED.iter().any(|wanted| one.is_for(wanted))
    });
    if emptied {
        return Err(CoreError::Invalid("messages are never moved to the trash"));
    }
    Ok(name)
}

impl Inner {
    /// Moves messages of the inbox, and returns how many were, with where each was to move it
    /// back.
    pub(super) async fn sort_mail(
        self: &Arc<Self>,
        person: PersonId,
        ids: &[String],
        to: &str,
    ) -> Result<(usize, Vec<(MailAccountId, MailMove)>), CoreError> {
        let to = to.trim();
        if !usable_folder(to) || ids.is_empty() || ids.len() > MOST_AT_ONCE {
            return Err(CoreError::Invalid("these cannot be moved there"));
        }
        let mut references: Vec<_> = ids
            .iter()
            .map(|id| Reference::parse(id))
            .collect::<Result<_, _>>()?;
        if references.iter().any(|one| one.place != Place::Inbox) {
            return Err(CoreError::Invalid("only what is in the inbox is moved"));
        }
        // One connection for those of the same account and numbering.
        references.sort_by(|one, other| {
            (&one.account, one.uid_validity).cmp(&(&other.account, other.uid_validity))
        });
        let at = now();
        let mut moved = 0;
        let mut moves = Vec::new();
        for group in references.chunk_by(|one, other| {
            one.account == other.account && one.uid_validity == other.uid_validity
        }) {
            let Some(first) = group.first() else {
                continue;
            };
            let (account, mut session, from) = self.open_at(person.clone(), first, true).await?;
            let uids: Vec<_> = group.iter().map(|one| one.uid).collect();
            // Their ids find them again, to move them back.
            let found = session.headers(&uids).await.map_err(refused)?;
            if found.is_empty() {
                return Err(StoreError::NotFound("message").into());
            }
            let to = destination(&mut session, to).await?;
            let uids: Vec<_> = found.iter().map(|one| one.uid).collect();
            session.move_to(&uids, &to).await.map_err(refused)?;
            session.done(self);
            moved += found.len();
            for one in found {
                let Some(message_id) = headers(&one.bytes).message_id else {
                    continue;
                };
                let kept = MailMove {
                    message_id,
                    from_folder: from.clone(),
                    to_folder: to.clone(),
                };
                moves.push((account.id.clone(), kept.clone()));
                self.store
                    .keep_mail_move(account.id.clone(), kept, at)
                    .await?;
            }
        }
        self.tell(Event::Mail);
        Ok((moved, moves))
    }

    /// Moves back what the last sorting of a person moved, and returns how many were.
    pub(super) async fn undo_sort(self: &Arc<Self>, person: PersonId) -> Result<usize, CoreError> {
        let taken = self.store.take_last_mail_moves(person.clone()).await?;
        if taken.is_empty() {
            return Err(CoreError::Invalid("there is nothing to undo"));
        }
        self.move_back(person, taken).await
    }

    /// Puts messages back where they were, and returns how many were found there.
    pub(crate) async fn move_back(
        self: &Arc<Self>,
        person: PersonId,
        moves: Vec<(MailAccountId, MailMove)>,
    ) -> Result<usize, CoreError> {
        let mut moved = 0;
        for (account_id, one) in moves {
            let account = self.mail_account(person.clone(), &account_id).await?;
            let mut session = self.session(&account).await?;
            session
                .select(&one.to_folder, true)
                .await
                .map_err(refused)?;
            let wanted = [Criterion::MessageId(&one.message_id)];
            let found = session.search(&wanted).await.map_err(refused)?;
            if let Some(uid) = found.last() {
                if one.from_folder.eq_ignore_ascii_case(INBOX) {
                    self.store
                        .expect_mail_back(account_id.clone(), one.message_id.clone())
                        .await?;
                }
                session
                    .move_to(&[*uid], &one.from_folder)
                    .await
                    .map_err(refused)?;
                moved += 1;
            }
            session.done(self);
            self.store
                .forget_mail_move(account_id, one.message_id)
                .await?;
        }
        self.tell(Event::Mail);
        Ok(moved)
    }
}

impl Core {
    /// Moves messages of the inbox to the `archive` or to a folder of the person's.
    ///
    /// # Errors
    ///
    /// Fails when there is no such message, or the account cannot move them.
    pub async fn sort_mail(
        &self,
        person: PersonId,
        ids: &[String],
        to: &str,
    ) -> Result<(), CoreError> {
        self.inner.sort_mail(person, ids, to).await.map(drop)
    }

    /// Moves back what was moved last.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing to undo, or a server does not answer.
    pub async fn undo_mail_sort(&self, person: PersonId) -> Result<(), CoreError> {
        self.inner.undo_sort(person).await.map(drop)
    }
}
