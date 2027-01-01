//! What the owner asks about the people.

use anarchy_core::{CoreError, Several};
use anarchy_store::{BrowserId, EntryKind, NewEntry, PersonId, Role};

use crate::{
    App, access,
    hub::Tab,
    named, own_data,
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
                asks,
            } => {
                let several = match (places, ends_at) {
                    (Some(places), Some(ends_at)) => Some(Several { places, ends_at }),
                    (None, None) => None,
                    _ => return Err(CoreError::Invalid("say how many and until when")),
                };
                let (link, token_hash) = access::invitation(app)?;
                let id = match conversation_id {
                    Some(group) => core.invite_guest(&label, group, token_hash).await?,
                    None => core.invite(&label, role, several, token_hash).await?,
                };
                core.mark_invitation(id, self.who.person.clone(), asks)
                    .await?;
                return Ok(Some(Payload::Link(link)));
            }
            Command::InviteLink { id } => {
                let (link, token_hash) = access::invitation(app)?;
                core.renew_invitation(id, token_hash).await?;
                return Ok(Some(Payload::Link(link)));
            }
            Command::RemoveInvite { id } => core.remove_invitation(id).await?,
            Command::AnswerJoin { id, yes } => core.answer_join(id, yes).await?,
            Command::SetRole { id, role, role_id } => {
                let (held, browsers) = core.set_role(id.clone(), role, role_id).await?;
                held_anew(app, &id, held, &browsers, None);
                self.note_role(id).await;
            }
            Command::PutRole { named } => {
                let role = named.role;
                for (person, browsers) in core.put_named_role(named).await? {
                    held_anew(app, &person, role, &browsers, None);
                    self.note_role(person).await;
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
                let browsers = core.remove_person(id.clone()).await?;
                own_data::expel(app, &browsers);
                let entry = NewEntry {
                    by: Some(self.who.person.clone()),
                    ..NewEntry::of(id, EntryKind::SentAway)
                };
                core.note_entry(entry).await;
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
            requests: core.join_requests().await?,
            roles,
            public: self.app.access.web_address().is_some(),
        })
    }
}

/// Has every browser of a person open again, held to what their role is now.
pub(crate) fn held_anew(
    app: &App,
    person: &PersonId,
    role: Role,
    browsers: &[BrowserId],
    spare: Option<&Tab>,
) {
    for browser in browsers {
        app.viewers.end_browser(browser);
        if role < Role::Member {
            app.preview.revoke(browser);
        }
    }
    app.hub.change_role(person, role, spare);
}

impl Session {
    /// Keeps in the record that who asks changed what `person` may do.
    async fn note_role(&self, person: PersonId) {
        let entry = NewEntry {
            by: Some(self.who.person.clone()),
            ..NewEntry::of(person, EntryKind::Role)
        };
        self.app.core.note_entry(entry).await;
    }
}
