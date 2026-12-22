//! The people who may use this server: who they are, what they may do and how one more comes in.

use std::sync::{Arc, PoisonError};

use anarchy_store::{
    Browser, BrowserId, Invitation, InvitationId, Person, PersonId, PersonName, Role,
};

use crate::{Core, CoreError, Event, IDLE_END, Inner, LONGEST_TITLE, forges, named, now, trimmed};

/// How long the link of an invitation is good.
const INVITED_FOR: i64 = 7 * 24 * 60 * 60 * 1000;

impl Core {
    /// What to call each one who ever entered, while there is more than the owner: kept in
    /// memory, so that showing it costs no read.
    #[must_use]
    pub fn person_names(&self) -> Arc<[PersonName]> {
        let names = self.inner.people.read();
        Arc::clone(&names.unwrap_or_else(PoisonError::into_inner))
    }

    /// Who is in, and the invitations that wait.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn people(&self) -> Result<(Vec<Person>, Vec<Invitation>), CoreError> {
        Ok(self.inner.store.people(now()).await?)
    }

    /// Makes an invitation that the holder of the token with this hash can use once.
    ///
    /// # Errors
    ///
    /// Fails when the label or the role cannot be used, or too many invitations wait.
    pub async fn invite(
        &self,
        label: &str,
        role: Role,
        token_hash: [u8; 32],
    ) -> Result<(), CoreError> {
        let label = trimmed(label, LONGEST_TITLE)?;
        let at = now();
        let invitation = Invitation {
            id: InvitationId::random(),
            label,
            role: given(role)?,
            ends_at: at + INVITED_FOR,
        };
        Ok(self
            .inner
            .store
            .add_invitation(invitation, token_hash, at)
            .await?)
    }

    /// Ends the link of an invitation and gives it another, good for as long as a new one.
    ///
    /// # Errors
    ///
    /// Fails when there is no such invitation.
    pub async fn renew_invitation(
        &self,
        id: InvitationId,
        token_hash: [u8; 32],
    ) -> Result<(), CoreError> {
        let at = now();
        Ok(self
            .inner
            .store
            .renew_invitation(id, token_hash, at + INVITED_FOR, at)
            .await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_invitation(&self, id: InvitationId) -> Result<(), CoreError> {
        Ok(self.inner.store.remove_invitation(id).await?)
    }

    /// Spends the invitation with the hash `invited` on a person of this name, with a browser that
    /// holds the token with the hash `token_hash`. `false` when the invitation is not good.
    ///
    /// # Errors
    ///
    /// Fails, spending nothing, when the name cannot be used.
    pub async fn accept_invitation(
        &self,
        invited: [u8; 32],
        name: &str,
        token_hash: [u8; 32],
        browser_name: String,
    ) -> Result<bool, CoreError> {
        let name = person_name(name)?;
        let browser = Browser {
            id: BrowserId::random(),
            name: browser_name,
            seen_at: now(),
            person_id: PersonId::random(),
        };
        let accepted = self
            .inner
            .store
            .accept_invitation(invited, name, token_hash, browser, now() - IDLE_END)
            .await?;
        if accepted {
            self.inner.read_people().await?;
        }
        Ok(accepted)
    }

    /// Returns the browsers of the person, which have to start again.
    ///
    /// # Errors
    ///
    /// Fails when the role cannot be given, or there is no such person besides the owner.
    pub async fn set_role(&self, id: PersonId, role: Role) -> Result<Vec<BrowserId>, CoreError> {
        Ok(self.inner.store.set_role(id, given(role)?).await?)
    }

    /// Returns the browsers that ended with the person.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person besides the owner.
    pub async fn remove_person(&self, id: PersonId) -> Result<Vec<BrowserId>, CoreError> {
        Ok(self.inner.store.remove_person(id, now()).await?)
    }

    /// # Errors
    ///
    /// Fails when the name cannot be used.
    pub async fn rename_person(&self, id: PersonId, name: &str) -> Result<(), CoreError> {
        self.inner
            .store
            .rename_person(id, person_name(name)?)
            .await?;
        self.inner.read_people().await
    }
}

impl Inner {
    /// Reads the names again after one was added or changed, and has the screens told.
    pub(crate) async fn read_people(&self) -> Result<(), CoreError> {
        let names = self.store.person_names().await?.into();
        *self.people.write().unwrap_or_else(PoisonError::into_inner) = names;
        self.tell(Event::Workspace);
        Ok(())
    }
}

/// A role that can be given to whoever is not the owner.
fn given(role: Role) -> Result<Role, CoreError> {
    match role {
        Role::Viewer | Role::Member => Ok(role),
        Role::Owner => Err(CoreError::Invalid("there is only one owner")),
    }
}

/// A name an agent is told a person by, so it cannot look like anything else.
fn person_name(name: &str) -> Result<String, CoreError> {
    let name = named(name)?;
    if name.contains(forges) {
        return Err(CoreError::Invalid("this name cannot be used"));
    }
    Ok(name)
}
