//! Who else sees a file, the marks of a person, the common folder of a project, and the link to
//! a file or a folder for who has no account.

use std::{path::PathBuf, sync::LazyLock};

use anarchy_store::{
    AttachmentId, FileId, FileSharing, FolderId, KeptLink, Mark, NewLink, PersonId, ProjectId,
    Shared, Sight, StoreError, Thing,
};
use ring::{hmac, rand::SystemRandom};
use serde_json::{Value, json};

use crate::{
    Core, CoreError, Event, Visit,
    link_password::{self, Typed},
    live_pages::{DAY_MS, LASTS},
    now,
    vault::{Secret, digest, from_hex, hex},
};

/// How long what a link opened can be fetched.
const TICKET_MS: i64 = 60 * 60 * 1000;

/// Signs what opening a link gives. It is of this run alone: nothing keeps it.
static TICKETS: LazyLock<Option<hmac::Key>> =
    LazyLock::new(|| hmac::Key::generate(hmac::HMAC_SHA256, &SystemRandom::new()).ok());

/// A link as who made it is told of it.
#[derive(Debug)]
pub struct ShownLink {
    /// To be put after the address of the server.
    pub token: Secret,
    /// Absent for one that does not end.
    pub until: Option<i64>,
    pub password: bool,
    pub opened: u32,
    pub opened_at: Option<i64>,
}

fn gone() -> CoreError {
    StoreError::NotFound("link").into()
}

fn sealed_as(id: &str) -> String {
    format!("shelf_link:{id}")
}

/// A ticket is when it ends and a signature over it, the link and its password.
fn signed(hash: &str, salt: &str, until: i64) -> Result<(&'static hmac::Key, String), CoreError> {
    let key = TICKETS.as_ref().ok_or(CoreError::Crypto)?;
    Ok((key, format!("{hash}.{salt}.{until}")))
}

fn ticket(hash: &str, salt: &str, until: i64) -> Result<String, CoreError> {
    let (key, said) = signed(hash, salt, until)?;
    let tag = hmac::sign(key, said.as_bytes());
    Ok(format!("{until}.{}", hex(tag.as_ref())))
}

/// Whether a ticket is one of this link, given under the password it has now, and not ended.
fn good(ticket: &str, hash: &str, salt: &str, now: i64) -> bool {
    let Some((until, tag)) = ticket.split_once('.') else {
        return false;
    };
    let (Ok(until), Some(tag)) = (until.parse::<i64>(), from_hex(tag)) else {
        return false;
    };
    until > now
        && signed(hash, salt, until)
            .is_ok_and(|(key, said)| hmac::verify(key, said.as_bytes(), &tag).is_ok())
}

impl Core {
    /// Who sees and who changes a file or a folder.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such thing.
    pub async fn file_sharing(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
    ) -> Result<FileSharing, CoreError> {
        Ok(self.inner.store.file_sharing(person, sight, thing).await?)
    }

    /// Says who else sees and changes a file or a folder.
    ///
    /// # Errors
    ///
    /// Fails when it is not the person's to share.
    pub async fn share_file(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
        with: Vec<Shared>,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.share_file(person, sight, thing, with).await?;
        self.inner.tell(Event::Files);
        Ok(())
    }

    /// Keeps that a thing is a favourite of the person, or no longer, or that they opened it.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such thing.
    pub async fn mark_file(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
        kept: Mark,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.mark_file(person, sight, thing, kept, now()).await?;
        // Opening a file tells no screen: the list is asked again when it is shown.
        if kept != Mark::Opened {
            self.inner.tell(Event::Files);
        }
        Ok(())
    }

    /// Makes the common folder of a project, where every bot of it may put and take.
    ///
    /// # Errors
    ///
    /// Fails when there is no such project.
    pub async fn make_common_folder(
        &self,
        person: PersonId,
        project: ProjectId,
    ) -> Result<(), CoreError> {
        let id = FolderId::random();
        let store = &self.inner.store;
        store.make_common_folder(person, project, id, now()).await?;
        self.inner.tell(Event::Files);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_from_common(
        &self,
        person: PersonId,
        file_id: FileId,
        folder: FolderId,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.take_from_common(person, file_id, folder).await?;
        self.inner.tell(Event::Files);
        Ok(())
    }

    /// The link of a file or a folder, when the person made one.
    ///
    /// # Errors
    ///
    /// Fails when it is not the person's to send.
    pub async fn file_link(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
    ) -> Result<Option<ShownLink>, CoreError> {
        let kept = self.inner.store.file_link(person, sight, thing).await?;
        kept.map(|kept| self.shown_link(kept)).transpose()
    }

    /// Makes the link of a file or a folder, or changes the one there is. `days` of zero is one
    /// that does not end, and absent leaves what there was: a new one lasts 7. A `password`
    /// absent leaves what there was too, and empty takes it away.
    ///
    /// # Errors
    ///
    /// Fails when it is not the person's to send, or the password or the days are not allowed.
    pub async fn link_file(
        &self,
        person: PersonId,
        sight: Sight,
        thing: Thing,
        days: Option<u32>,
        password: Option<Secret>,
    ) -> Result<ShownLink, CoreError> {
        if days.is_some_and(|days| days != 0 && !LASTS.contains(&days)) {
            return Err(CoreError::Invalid(
                "a link lasts 1, 7 or 30 days, or does not end",
            ));
        }
        let password = match password {
            Some(password) => Some(link_password::sealed(password).await?),
            None => None,
        };
        let id = AttachmentId::random().as_str().to_owned();
        let token = Secret::random()?;
        let link = NewLink {
            hash: digest(token.expose()),
            token: self.inner.accounts.vault()?.seal(&sealed_as(&id), &token)?,
            id,
            days_changed: days.is_some(),
            until: match days.unwrap_or(7) {
                0 => None,
                days => Some(now() + i64::from(days) * DAY_MS),
            },
            password,
        };
        let store = &self.inner.store;
        let kept = store.put_file_link(person, sight, thing, link).await?;
        self.shown_link(kept)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn unlink_file(&self, person: PersonId, thing: Thing) -> Result<(), CoreError> {
        Ok(self.inner.store.remove_file_link(person, thing).await?)
    }

    fn shown_link(&self, kept: KeptLink) -> Result<ShownLink, CoreError> {
        let vault = self.inner.accounts.vault()?;
        Ok(ShownLink {
            token: vault.unseal(&sealed_as(&kept.id), &kept.token)?,
            until: kept.until,
            password: kept.password,
            opened: kept.opened,
            opened_at: kept.opened_at,
        })
    }

    /// What the link of files kept by `hash` shows, with the password that was typed.
    pub(crate) async fn visit_files(
        &self,
        hash: String,
        password: Option<Secret>,
    ) -> Result<Visit, CoreError> {
        let linked = self.inner.store.linked(hash.clone(), now()).await?;
        match link_password::typed(password, &linked.salt, linked.password.as_deref()).await? {
            Typed::Missing => return Ok(Visit::Asks),
            Typed::Wrong => return Ok(Visit::Wrong),
            Typed::Right => {}
        }
        let ticket = ticket(&hash, &linked.salt, now() + TICKET_MS)?;
        self.inner.store.count_opening(hash, now());
        let files: Vec<Value> = linked
            .files
            .iter()
            .map(|file| json!({"id": file.id, "name": file.name, "bytes": file.bytes}))
            .collect();
        let shown = json!({"title": linked.title, "files": files, "ticket": ticket});
        Ok(Visit::Opened(shown.to_string()))
    }

    /// The name and the place of a file a link gives, for who was given `ticket` on opening it.
    ///
    /// # Errors
    ///
    /// Fails as for a link that never was when it ended, the ticket is not one of it, or the
    /// file is not of what it gives.
    pub async fn linked_file(
        &self,
        token: &str,
        ticket: &str,
        id: &FileId,
    ) -> Result<(String, PathBuf), CoreError> {
        let hash = digest(token);
        let linked = self.inner.store.linked(hash.clone(), now()).await?;
        if !good(ticket, &hash, &linked.salt, now()) {
            return Err(gone());
        }
        let file = linked
            .files
            .into_iter()
            .find(|file| &file.id == id)
            .ok_or_else(gone)?;
        let conversation = file.conversation_id.as_ref();
        let path = self
            .inner
            .kept_path(&file.id, &file.extension, conversation)?;
        Ok((file.name, path))
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    /// A ticket that still held after its time, or for another link or password, would give the
    /// files to who was not given them.
    #[test]
    fn a_ticket_is_of_one_link_one_password_and_one_hour() -> Result<()> {
        let ticket = ticket("link", "salt", 100)?;

        assert!(good(&ticket, "link", "salt", 99));
        assert!(!good(&ticket, "link", "salt", 100));
        assert!(!good(&ticket, "other", "salt", 99));
        assert!(!good(&ticket, "link", "new", 99));
        let longer = ticket.replacen("100", "999", 1);
        assert!(!good(&longer, "link", "salt", 99));
        Ok(())
    }
}
