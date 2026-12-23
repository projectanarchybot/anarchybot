//! What the owner asks about the people.

use anarchy_core::CoreError;
use anarchy_store::Role;

use crate::{
    access,
    session::Session,
    wire::{Command, InvitationInfo, Payload, PeopleReport, PersonInfo},
};

impl Session {
    /// Each of these answers with how the people stand after it, or with a link.
    pub(crate) async fn people(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let app = &self.app;
        let core = &app.core;
        match command {
            Command::Invite { label, role } => {
                let (link, token_hash) = access::invitation(app)?;
                core.invite(&label, role, token_hash).await?;
                return Ok(Some(Payload::Link(link)));
            }
            Command::InviteLink { id } => {
                let (link, token_hash) = access::invitation(app)?;
                core.renew_invitation(id, token_hash).await?;
                return Ok(Some(Payload::Link(link)));
            }
            Command::RemoveInvite { id } => core.remove_invitation(id).await?,
            Command::SetRole { id, role } => {
                let browsers = core.set_role(id.clone(), role).await?;
                for browser in &browsers {
                    // It opens again, held to what the role is now.
                    app.viewers.end_browser(browser);
                    if role < Role::Member {
                        app.preview.revoke(browser);
                    }
                }
                app.hub.change_role(&id, role);
            }
            Command::RemovePerson { id } => {
                let browsers = core.remove_person(id).await?;
                app.hub.expel(&browsers);
                for browser in &browsers {
                    app.terminals.end_browser(browser);
                    app.viewers.end_browser(browser);
                    app.preview.end_browser(browser);
                }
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
                })
                .collect(),
            public: self.app.access.is_public(),
        })
    }
}
