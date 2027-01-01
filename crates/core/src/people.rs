//! The people who may use this server: who they are, what they may do and how one more comes in.

use std::sync::{Arc, PoisonError};

use anarchy_store::{
    AgentId, Audience, BotUsers, Browser, BrowserId, ConversationId, EntryKind, Invitation,
    InvitationId, JoinAsked, JoinRequest, NamedRole, NewEntry, Person, PersonId, PersonName, Role,
    RoleId, Share, UsesBot,
};

use crate::{
    Core, CoreError, Event, IDLE_END, Inner, LONGEST_TITLE, forges, named, notices::Happened, now,
    trimmed,
};

/// How long the link of an invitation is good.
const INVITED_FOR: i64 = 7 * 24 * 60 * 60 * 1000;
/// The latest end of a link for several, from now.
const LATEST_END: i64 = 90 * 24 * 60 * 60 * 1000;
/// The most one link lets in.
const MOST_PLACES: u32 = 50;

/// What opening the link of an invitation did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    In,
    /// Somebody of the house has to say yes.
    Waiting,
    /// Somebody already waits at this link.
    Taken,
    /// The link ended, was used or never was.
    Refused,
}

/// What makes a link one for several.
#[derive(Debug, Clone, Copy)]
pub struct Several {
    pub places: u32,
    pub ends_at: i64,
}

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

    /// Makes an invitation that the holder of the token with this hash can use: once, or by
    /// as many as `several` says.
    ///
    /// # Errors
    ///
    /// Fails when the label, the role, the places or the end cannot be used, or too many
    /// invitations wait.
    pub async fn invite(
        &self,
        label: &str,
        role: Role,
        several: Option<Several>,
        token_hash: [u8; 32],
    ) -> Result<InvitationId, CoreError> {
        let at = now();
        // A link for several is of no one in particular.
        let label = match several {
            Some(_) if label.trim().is_empty() => String::new(),
            _ => trimmed(label, LONGEST_TITLE)?,
        };
        let role = given(role)?;
        let (places, ends_at) = match several {
            Some(Several { places, ends_at }) => {
                if role == Role::Admin {
                    return Err(CoreError::Invalid(
                        "a link for several gives no administrator",
                    ));
                }
                if !(2..=MOST_PLACES).contains(&places) {
                    return Err(CoreError::Invalid("choose between 2 and 50 people"));
                }
                if ends_at <= at || ends_at > at + LATEST_END {
                    return Err(CoreError::Invalid("choose an end in the next 90 days"));
                }
                (places, ends_at)
            }
            None => (1, at + INVITED_FOR),
        };
        let id = InvitationId::random();
        let invitation = Invitation {
            id: id.clone(),
            label,
            role,
            conversation_id: None,
            ends_at,
            places,
            used: 0,
        };
        let added = self.inner.store.add_invitation(invitation, token_hash, at);
        added.await?;
        Ok(id)
    }

    /// Says who made an invitation, and whether it waits for a yes.
    ///
    /// # Errors
    ///
    /// Fails when there is no such invitation.
    pub async fn mark_invitation(
        &self,
        id: InvitationId,
        made_by: PersonId,
        asks: bool,
    ) -> Result<(), CoreError> {
        let marked = self.inner.store.mark_invitation(id, made_by, asks);
        Ok(marked.await?)
    }

    /// The one group a person is a guest of, when they are one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn guest_of(&self, id: PersonId) -> Result<Option<ConversationId>, CoreError> {
        Ok(self.inner.store.guest_of(id).await?)
    }

    /// Makes an invitation for one person from outside to take part in one group, and nothing
    /// else.
    ///
    /// # Errors
    ///
    /// Fails when the label cannot be used or too many invitations wait.
    pub async fn invite_guest(
        &self,
        label: &str,
        conversation_id: ConversationId,
        token_hash: [u8; 32],
    ) -> Result<InvitationId, CoreError> {
        let at = now();
        let id = InvitationId::random();
        let invitation = Invitation {
            id: id.clone(),
            label: trimmed(label, LONGEST_TITLE)?,
            role: Role::Guest,
            conversation_id: Some(conversation_id),
            ends_at: at + INVITED_FOR,
            places: 1,
            used: 0,
        };
        let added = self.inner.store.add_invitation(invitation, token_hash, at);
        added.await?;
        Ok(id)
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
        let maker = self.inner.store.invitation_maker(invited).await?;
        let browser = Browser {
            id: BrowserId::random(),
            name: browser_name,
            seen_at: now(),
            person_id: PersonId::random(),
            extension: false,
            anywhere: false,
        };
        let accepted = self
            .inner
            .store
            .accept_invitation(invited, name.clone(), token_hash, browser, now() - IDLE_END)
            .await?;
        if accepted {
            self.somebody_came(maker, name).await?;
        }
        Ok(accepted)
    }

    /// Opens a link of an invitation: it lets in, or notes a request where the link waits for a
    /// yes, which is told to who made it.
    ///
    /// # Errors
    ///
    /// Fails, spending nothing, when the name cannot be used.
    pub async fn open_invitation(
        &self,
        invited: [u8; 32],
        name: &str,
        token_hash: [u8; 32],
        browser_name: String,
    ) -> Result<Opened, CoreError> {
        let store = &self.inner.store;
        let asked = store
            .ask_to_join(
                invited,
                InvitationId::random().to_string(),
                person_name(name)?,
                token_hash,
                browser_name.clone(),
                now(),
            )
            .await?;
        Ok(match asked {
            JoinAsked::NotAsking => {
                let accepted = self.accept_invitation(invited, name, token_hash, browser_name);
                match accepted.await? {
                    true => Opened::In,
                    false => Opened::Refused,
                }
            }
            JoinAsked::Waiting { tell } => {
                if let Some(person) = tell {
                    let name = person_name(name)?;
                    let asks = Happened::AsksToJoin { person, name };
                    self.inner.notices.happened(asks);
                    self.inner.tell(Event::Workspace);
                }
                Opened::Waiting
            }
            JoinAsked::Taken => Opened::Taken,
        })
    }

    /// Who waits to be let in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn join_requests(&self) -> Result<Vec<JoinRequest>, CoreError> {
        Ok(self.inner.store.join_requests(now()).await?)
    }

    /// Whether the token with this hash still waits for a yes.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_waiting_to_join(&self, token_hash: [u8; 32]) -> Result<bool, CoreError> {
        let waits = self.inner.store.is_waiting_to_join(token_hash, now());
        Ok(waits.await?)
    }

    /// Lets in who waits, or turns them away.
    ///
    /// # Errors
    ///
    /// Fails when the request was answered or ended.
    pub async fn answer_join(&self, id: String, yes: bool) -> Result<(), CoreError> {
        let answered = self
            .inner
            .store
            .answer_join(id, yes, now(), now() - IDLE_END);
        if let Some(came) = answered.await? {
            // From where they asked is no longer known: only the browser waits.
            let entry = NewEntry {
                device: came.device,
                browser_id: Some(came.browser),
                ..NewEntry::of(came.person, EntryKind::Invited)
            };
            self.note_entry(entry).await;
            self.somebody_came(came.tell, came.name).await?;
        }
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// What follows from one more person in the house, and tells who asked them in, once.
    async fn somebody_came(&self, tell: PersonId, name: String) -> Result<(), CoreError> {
        // What waits ready for a conversation was made before anybody from outside read it.
        self.inner.engines.forget_warm();
        self.inner.read_people().await?;
        let came = Happened::CameIn { person: tell, name };
        self.inner.notices.happened(came);
        Ok(())
    }

    /// Gives a person a level, or a role with a name. Returns the level they are held to and
    /// their browsers, which have to start again.
    ///
    /// # Errors
    ///
    /// Fails when the role cannot be given, or there is no such person besides the owner.
    pub async fn set_role(
        &self,
        id: PersonId,
        role: Role,
        named: Option<RoleId>,
    ) -> Result<(Role, Vec<BrowserId>), CoreError> {
        let ended = self.inner.store.set_role(id, given(role)?, named).await?;
        self.inner.stop_barred().await?;
        Ok(ended)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn named_roles(&self) -> Result<Vec<NamedRole>, CoreError> {
        Ok(self.inner.store.named_roles().await?)
    }

    /// Makes or changes a role with a name. Returns who has it, each with their browsers, which
    /// have to start again.
    ///
    /// # Errors
    ///
    /// Fails when the name or the level cannot be used, or too many roles are kept.
    pub async fn put_named_role(
        &self,
        role: NamedRole,
    ) -> Result<Vec<(PersonId, Vec<BrowserId>)>, CoreError> {
        let role = NamedRole {
            name: person_name(&role.name)?,
            role: given(role.role)?,
            ..role
        };
        let ended = self.inner.store.put_named_role(role, now()).await?;
        self.inner.stop_barred().await?;
        Ok(ended)
    }

    /// # Errors
    ///
    /// Fails when somebody has the role.
    pub async fn remove_named_role(&self, id: RoleId) -> Result<(), CoreError> {
        Ok(self.inner.store.remove_named_role(id).await?)
    }

    /// # Errors
    ///
    /// Fails when there is no such bot.
    pub async fn bot_users(&self, id: AgentId, by: PersonId) -> Result<BotUsers, CoreError> {
        Ok(self.inner.store.bot_users(id, by).await?)
    }

    /// Says who uses a bot. Whoever stops may not even finish what they had it doing.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot, or `by` does not say who uses it.
    pub async fn set_bot_users(
        &self,
        id: AgentId,
        by: PersonId,
        audience: Audience,
        people: Vec<UsesBot>,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.set_bot_users(id, by, audience, people).await?;
        self.inner.stop_barred().await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// What a person divides with the house.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn shares(&self, person: PersonId) -> Result<Vec<Share>, CoreError> {
        Ok(self.inner.store.shares(person).await?)
    }

    /// # Errors
    ///
    /// Fails when there is no such person.
    pub async fn set_share(
        &self,
        person: PersonId,
        share: Share,
        on: bool,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.set_share(person, share, on, now()).await?;
        self.inner.items_changed();
        Ok(())
    }

    /// Returns the browsers that ended with the person.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person besides the owner.
    pub async fn remove_person(&self, id: PersonId) -> Result<Vec<BrowserId>, CoreError> {
        // Their own accounts are taken back at each service while the sign-ins are still here.
        if id != PersonId::owner() {
            self.inner.drop_accounts_of(&id).await?;
        }
        let recordings = self.inner.store.recordings_of(id.clone()).await?;
        let ended = self.inner.store.remove_person(id.clone(), now()).await?;
        // What they recorded goes with them.
        for (conversation, recording) in recordings {
            self.inner.files.remove(&conversation, &recording).await?;
        }
        self.inner.stop_barred().await?;
        // What they signed in to goes with them.
        self.inner.sweep_browsers().await?;
        self.forget_heard(&id).await?;
        self.inner.read_people().await?;
        Ok(ended)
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
    /// Stops at once what bots do for who may no longer have them do it: the answers, the
    /// calls and the browsers.
    pub(crate) async fn stop_barred(&self) -> Result<(), CoreError> {
        for turn in self.store.barred_turns().await? {
            self.stop_agent(turn.barred.conversation_id.clone(), turn.agent_id)
                .await?;
            if let Some(run) = turn.run {
                self.store.stop_path(run, now()).await?;
                self.stopped_without_access(turn.barred).await;
            }
        }
        let pairs = self.store.bots_by_person().await?;
        self.hang_up(|person, agent_id| {
            pairs
                .iter()
                .any(|pair| pair.kept_from && pair.person == *person && pair.agent_id == *agent_id)
        })
        .await;
        self.close_browsers(&pairs).await;
        Ok(())
    }

    /// Reads again who is in and how they are drawn, and has the screens told.
    pub(crate) async fn read_people(&self) -> Result<(), CoreError> {
        let names = self.store.person_names().await?.into();
        *self.people.write().unwrap_or_else(PoisonError::into_inner) = names;
        let faces = self.store.faces().await?.into();
        *self.faces.write().unwrap_or_else(PoisonError::into_inner) = faces;
        self.tell(Event::Workspace);
        Ok(())
    }
}

/// A role that can be given to whoever is not the owner.
fn given(role: Role) -> Result<Role, CoreError> {
    match role {
        Role::Viewer | Role::Member | Role::Admin => Ok(role),
        Role::Owner => Err(CoreError::Invalid("there is only one owner")),
        Role::Guest => Err(CoreError::Invalid("a guest is invited to a group")),
        Role::Visitor => Err(CoreError::Invalid("a visit is made on the server")),
    }
}

/// A name an agent is told a person by, so it cannot look like anything else.
pub(crate) fn person_name(name: &str) -> Result<String, CoreError> {
    let name = named(name)?;
    if name.contains(forges) || name.contains(char::is_control) {
        return Err(CoreError::Invalid("this name cannot be used"));
    }
    Ok(name)
}
