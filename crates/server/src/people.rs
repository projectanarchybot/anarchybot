//! What the owner asks about the people.

use anarchy_core::{CoreError, Several};
use anarchy_store::{BrowserId, PersonId, Role};

use crate::{
    App, access, named,
    session::Session,
    wire::{Command, InvitationInfo, Payload, PeopleReport, PersonInfo},
};

impl Session {
    /// Each of these answers with how the people stand after it, or with a link.
    pub(crate) async fn people(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let app = &self.app;
        let core = &app.core;
        match command {
            Command::Invite {
                label,
                role,
                conversation_id,
                places,
                ends_at,
            } => {
                let several = match (places, ends_at) {
                    (Some(places), Some(ends_at)) => Some(Several { places, ends_at }),
                    (None, None) => None,
                    _ => return Err(CoreError::Invalid("say how many and until when")),
                };
                let (link, token_hash) = access::invitation(app)?;
                match conversation_id {
                    Some(group) => core.invite_guest(&label, group, token_hash).await?,
                    None => core.invite(&label, role, several, token_hash).await?,
                }
                return Ok(Some(Payload::Link(link)));
            }
            Command::InviteLink { id } => {
                let (link, token_hash) = access::invitation(app)?;
                core.renew_invitation(id, token_hash).await?;
                return Ok(Some(Payload::Link(link)));
            }
            Command::RemoveInvite { id } => core.remove_invitation(id).await?,
            Command::SetRole { id, role, role_id } => {
                let (held, browsers) = core.set_role(id.clone(), role, role_id).await?;
                held_anew(app, &id, held, &browsers);
            }
            Command::PutRole { named } => {
                let role = named.role;
                for (person, browsers) in core.put_named_role(named).await? {
                    held_anew(app, &person, role, &browsers);
                }
            }
            Command::RemoveRole { id } => core.remove_named_role(id).await?,
            Command::BotPeople { agent_id } => {
                let users = core.bot_users(agent_id, self.who.person.clone()).await?;
                return Ok(Some(Payload::BotPeople(users)));
            }
            Command::SetBotPeople {
                agent_id,
                audience,
                people,
            } => {
                let by = self.who.person.clone();
                core.set_bot_users(agent_id.clone(), by.clone(), audience, people)
                    .await?;
                return Ok(Some(Payload::BotPeople(
                    core.bot_users(agent_id, by).await?,
                )));
            }
            Command::Shares => {
                let shares = core.shares(self.who.person.clone()).await?;
                return Ok(Some(Payload::Shares(shares)));
            }
            Command::SetShare { share, on } => {
                core.set_share(self.who.person.clone(), share, on).await?;
                let shares = core.shares(self.who.person.clone()).await?;
                return Ok(Some(Payload::Shares(shares)));
            }
            Command::RemovePerson { id } => {
                let browsers = core.remove_person(id).await?;
                taken_out(app, &browsers);
            }
            Command::EraseAccount => {
                // The owner is the server itself: there is no taking them out of it.
                if self.who.person == PersonId::owner() {
                    return Err(CoreError::Invalid(
                        "the owner of the server cannot leave it",
                    ));
                }
                let browsers = core.remove_person(self.who.person.clone()).await?;
                taken_out(app, &browsers);
                return Ok(None);
            }
            Command::Rename { name } => {
                core.rename_person(self.who.person.clone(), &name).await?;
            }
            // `People`, and no other comes here.
            _ => {}
        }
        Ok(Some(Payload::People(self.report().await?)))
    }

    async fn report(&self) -> Result<PeopleReport, CoreError> {
        let core = &self.app.core;
        let (people, invitations) = core.people().await?;
        let unused = core.bot_limits(&self.who.person).await?.unused;
        let mut roles = core.named_roles().await?;
        for bots in roles.iter_mut().filter_map(|role| role.bots.as_mut()) {
            named::out_of_sight(bots, &unused);
        }
        let present = self.app.hub.present();
        let mut listed = Vec::with_capacity(people.len());
        for person in people {
            let here = present.get(&person.id);
            // Where they are is named only to who sees that conversation.
            let at = match here.and_then(Option::as_ref) {
                Some(id) if core.reach(&self.who.person, id).await.is_ok() => {
                    core.conversation_title(id.clone()).await?
                }
                _ => None,
            };
            listed.push(PersonInfo {
                seen_at: here.is_none().then_some(person.seen_at),
                at,
                id: person.id,
                name: person.name,
                role: person.role,
                role_id: person.role_id,
            });
        }
        Ok(PeopleReport {
            you: self.who.person.clone(),
            people: listed,
            invitations: invitations
                .into_iter()
                .map(|invitation| InvitationInfo {
                    id: invitation.id,
                    label: invitation.label,
                    role: invitation.role,
                    ends_at: invitation.ends_at,
                    places: invitation.places,
                    used: invitation.used,
                })
                .collect(),
            roles,
            public: self.app.access.is_public(),
        })
    }
}

/// Ends every tab of somebody who is no longer of this server.
fn taken_out(app: &App, browsers: &[BrowserId]) {
    app.hub.expel(browsers);
    for browser in browsers {
        app.terminals.end_browser(browser);
        app.viewers.end_browser(browser);
        app.preview.end_browser(browser);
    }
}

/// Has every browser of a person open again, held to what their role is now.
fn held_anew(app: &App, person: &PersonId, role: Role, browsers: &[BrowserId]) {
    for browser in browsers {
        app.viewers.end_browser(browser);
        if role < Role::Member {
            app.preview.revoke(browser);
        }
    }
    app.hub.change_role(person, role);
}
