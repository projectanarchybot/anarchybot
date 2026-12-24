//! What the "+" of the field lets one message ask for: a skill or an app that the bots it goes to
//! have already.

use anarchy_store::{
    Agent, AgentId, Color, Connector, PersonId, Picked, Sight, SkillIcon, SkillId, UseKind,
};
use serde::Serialize;

use crate::{Core, CoreError, Inner};

/// The id of the calendar and of the e-mail among the apps. A connector has an id of its own.
const CALENDAR: &str = "calendar";
const MAIL: &str = "mail";
const MOST_PICKED: usize = 5;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Offered {
    pub skills: Vec<OfferedSkill>,
    pub apps: Vec<Picked>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OfferedSkill {
    pub id: SkillId,
    pub name: String,
    pub about: String,
    pub icon: SkillIcon,
    pub color: Color,
}

impl Core {
    /// The skills and the apps of these bots that this person sees.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn offered(
        &self,
        person: PersonId,
        agent_ids: &[AgentId],
    ) -> Result<Offered, CoreError> {
        let agents = self.inner.team_of(Some(person.clone())).await?;
        self.inner.offered(Some(person), &agents, agent_ids).await
    }
}

impl Inner {
    async fn offered(
        &self,
        person: Sight,
        agents: &[Agent],
        present: &[AgentId],
    ) -> Result<Offered, CoreError> {
        let tools: Vec<_> = agents
            .iter()
            .filter(|agent| !agent.removed && present.contains(&agent.id))
            .map(|agent| &agent.profile.tools)
            .collect();
        let (skills, connectors) =
            tokio::try_join!(self.store.skills(person), self.store.connectors())?;
        let skills = skills
            .skills
            .into_iter()
            .filter(|skill| tools.iter().any(|tools| tools.skills.contains(&skill.id)))
            .map(|skill| OfferedSkill {
                id: skill.id,
                name: skill.name,
                about: skill.about,
                icon: skill.icon,
                color: skill.color,
            })
            .collect();
        let built_in = [
            (CALENDAR, tools.iter().any(|tools| tools.calendar)),
            (MAIL, tools.iter().any(|tools| tools.mail)),
        ];
        let used = |connector: &Connector| {
            connector.on
                && tools
                    .iter()
                    .any(|tools| tools.connectors.contains(&connector.id))
        };
        let apps = built_in
            .into_iter()
            .filter(|(_, has)| *has)
            .map(|(id, _)| app(id.to_owned(), id.to_owned()))
            .chain(
                connectors
                    .into_iter()
                    .filter(used)
                    .map(|one| app(one.id.to_string(), one.name)),
            )
            .collect();
        Ok(Offered { skills, apps })
    }

    /// What a message asks for, named by the server; nothing that no bot in it has.
    pub(crate) async fn picked(
        &self,
        person: Sight,
        agents: &[Agent],
        present: &[AgentId],
        wanted: Vec<Picked>,
    ) -> Result<Vec<Picked>, CoreError> {
        const UNKNOWN: CoreError = CoreError::Invalid("no bot here has that");
        if wanted.is_empty() {
            return Ok(wanted);
        }
        if wanted.len() > MOST_PICKED {
            return Err(UNKNOWN);
        }
        let offered = self.offered(person, agents, present).await?;
        wanted
            .into_iter()
            .map(|one| match one.kind {
                UseKind::Skill => offered
                    .skills
                    .iter()
                    .find(|skill| skill.id.to_string() == one.id)
                    .map(|skill| Picked {
                        kind: UseKind::Skill,
                        id: one.id,
                        name: skill.name.clone(),
                    }),
                UseKind::App => offered.apps.iter().find(|app| app.id == one.id).cloned(),
            })
            .map(|found| found.ok_or(UNKNOWN))
            .collect()
    }
}

fn app(id: String, name: String) -> Picked {
    Picked {
        kind: UseKind::App,
        id,
        name,
    }
}
