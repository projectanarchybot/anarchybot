//! Teams of bots: making one from a ready one or from what the person wrote, all at once, and
//! what is linked to it afterwards.

use anarchy_store::{
    AgentId, Body, Color, ConnectorId, Conversation, ConversationId, Every, Linked, LivePageId,
    MessageId, NewLivePage, NewTeam, Number, PersonId, ProjectId, Reach, Team, Teamwork, TopicEdit,
};
use serde::Deserialize;

use crate::{
    Core, CoreError, Event, LONGEST_TITLE, NewBot, READY_TEAMS, ReadyTeam, checked, log, named, now,
};

/// Bots a team is made of at most.
const MOST_BOTS: usize = 8;
const MOST_NUMBERS: usize = 4;
const LONGEST_GREETING: usize = 2_000;
/// The hour of the weekly meeting a team begins with.
const MEETING_AT: &str = "09:00";

/// One bot of a team about to be made.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamMember {
    #[serde(flatten)]
    pub bot: NewBot,
    /// Which bot of the ready team it is, when it is one.
    pub area: Option<String>,
}

/// A team as the person decided it on the screen. The first bot conducts.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamRequest {
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    /// Absent where no folder was chosen yet: the conversation goes to the one of the bots.
    pub project_id: Option<ProjectId>,
    pub ready: Option<String>,
    pub name: String,
    /// What the conductor says first, written by the screen in the person's language.
    pub greeting: String,
    pub bots: Vec<TeamMember>,
    /// The names of the numbers its panel begins with.
    pub numbers: Vec<String>,
    /// Whether it meets every Monday.
    pub meeting: bool,
    pub zone: String,
}

impl Core {
    /// Every team. Who sees which is told by who sees its conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn teams(&self) -> Result<Vec<Team>, CoreError> {
        Ok(self.inner.store.teams().await?)
    }

    /// Makes the bots, their conversation and its panel: all of it or nothing. No model is asked
    /// anything. Asking again for the same conversation is harmless.
    ///
    /// # Errors
    ///
    /// Fails when a field is not valid, a name is taken or no account is connected.
    pub async fn make_team(&self, person: PersonId, request: TeamRequest) -> Result<(), CoreError> {
        let name = named(&request.name)?;
        if request.greeting.trim().is_empty() || request.greeting.chars().count() > LONGEST_GREETING
        {
            return Err(CoreError::Invalid("the message is empty or too long"));
        }
        if !(1..=MOST_BOTS).contains(&request.bots.len()) {
            return Err(CoreError::Invalid("a team has 1 to 8 bots"));
        }
        if !(1..=MOST_NUMBERS).contains(&request.numbers.len()) {
            return Err(CoreError::Invalid("a panel begins with 1 to 4 numbers"));
        }
        let ready = match &request.ready {
            Some(key) => Some(
                READY_TEAMS
                    .iter()
                    .find(|team| team.key == key)
                    .ok_or(CoreError::Invalid("there is no such team"))?,
            ),
            None => None,
        };
        let bots = self.team_profiles(ready, &request.bots).await?;
        let conductor = bots
            .first()
            .map(|(id, _)| id.clone())
            .ok_or(CoreError::Invalid("a team has 1 to 8 bots"))?;
        let project_id = match request.project_id {
            Some(id) => id,
            None => self.open_project(&self.bots_folder().await?).await?,
        };
        let at = now();
        let numbers = request.numbers.into_iter().map(|label| Number {
            label,
            value: "—".to_owned(),
            note: None,
            tone: None,
        });
        let page = NewLivePage {
            id: LivePageId::random(),
            owner: person.clone(),
            agent_id: conductor,
            conversation_id: request.conversation_id.clone(),
            title: name.clone(),
            icon: None,
            blocks: vec![Body::Numbers {
                items: numbers.collect(),
            }],
            kept: true,
            at,
        };
        let new = NewTeam {
            owner: person.clone(),
            conversation: Conversation {
                id: request.conversation_id.clone(),
                project_id,
                title: name,
                agent_ids: bots.iter().map(|(id, _)| id.clone()).collect(),
            },
            message_id: request.message_id,
            greeting: request.greeting,
            bots,
            ready: ready.map(|team| team.key.to_owned()),
            icon: ready.map_or("users", |team| team.icon).to_owned(),
            color: ready.map_or(Color::Violet, |team| team.color),
            page,
            at,
        };
        self.inner.store.create_team(new).await?;
        // The team is made: a meeting that could not be marked is marked by hand.
        if request.meeting
            && let Err(error) = self
                .weekly_meeting(request.conversation_id, request.zone, person)
                .await
        {
            log("could not mark the meeting of a new team", &error);
        }
        self.inner.tell(Event::Workspace);
        self.inner.tell(Event::Pages);
        Ok(())
    }

    /// The bots as they are to be, with what their jobs need and nothing else.
    async fn team_profiles(
        &self,
        ready: Option<&ReadyTeam>,
        members: &[TeamMember],
    ) -> Result<Vec<(AgentId, anarchy_store::Profile)>, CoreError> {
        let mut bots = Vec::with_capacity(members.len());
        for (position, TeamMember { bot, area }) in members.iter().enumerate() {
            let template = ready
                .zip(area.as_deref())
                .and_then(|(team, area)| team.bots.iter().find(|one| one.key == area));
            let mut profile = self
                .assistant_profile(named(&bot.name)?, bot.shape, bot.color)
                .await?;
            profile.role.clone_from(&bot.role);
            profile.instructions.clone_from(&bot.instructions);
            profile.tools.web = template.is_none_or(|one| one.web);
            profile.tools.browser = template.is_some_and(|one| one.browser);
            profile.tools.calendar = template.is_some_and(|one| one.calendar);
            profile.tools.mail = template.is_some_and(|one| one.mail);
            // Only the one who conducts asks the others.
            if position > 0 {
                profile.team = Teamwork::default();
            }
            if profile.role.chars().count() > LONGEST_TITLE {
                return Err(CoreError::Invalid("the description is too long"));
            }
            bots.push((bot.agent_id.clone(), checked(profile).await?));
        }
        Ok(bots)
    }

    /// The meeting of a new team, drawn up as any other and made to come back on Mondays.
    async fn weekly_meeting(
        &self,
        conversation_id: ConversationId,
        zone: String,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let meeting = self.plan_meeting(conversation_id, zone, by.clone()).await?;
        let edit = anarchy_store::MeetingEdit {
            bots: meeting
                .bots
                .iter()
                .map(|one| one.agent_id.clone())
                .collect(),
            topics: meeting
                .topics
                .iter()
                .map(|topic| TopicEdit {
                    id: Some(topic.id),
                    title: topic.title.clone(),
                    agent_id: topic.agent_id.clone(),
                    minutes: topic.minutes,
                })
                .collect(),
            to_board: meeting.to_board,
            every: Every::Week,
            weekday: 1,
            at: MEETING_AT.to_owned(),
            turn_limit: meeting.turn_limit,
        };
        self.save_meeting(meeting.id, edit, by).await
    }

    /// Notes how the system of the person is reached by a team. A connected app is given to each
    /// of its bots only to look at: writing with it is chosen afterwards, on the bot, and asks
    /// each time.
    ///
    /// # Errors
    ///
    /// Fails when there is no such team of the person, or no such app.
    pub async fn link_team(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        linked: Linked,
        app: Option<ConnectorId>,
    ) -> Result<(), CoreError> {
        self.reach(&person, &conversation_id).await?;
        let store = &self.inner.store;
        if store.team(conversation_id.clone()).await?.is_none() {
            return Err(CoreError::Invalid("this is not a team"));
        }
        if linked == Linked::App {
            let app = app.ok_or(CoreError::Invalid("choose the app"))?;
            let conversation = store.conversation(conversation_id.clone()).await?;
            for id in conversation.agent_ids {
                let mut profile = store.agent(id.clone()).await?.profile;
                if !profile.tools.connectors.contains(&app) {
                    profile.tools.connectors.push(app.clone());
                    let mut trust = store.trust(id.clone()).await?;
                    trust.apps.entry(app.clone()).or_insert(Reach::Reads);
                    // The limit first: between the two writes it reaches less, never more.
                    store.set_trust(id.clone(), trust).await?;
                    store.update_agent(id, profile).await?;
                }
            }
            self.inner.engines.forget_warm();
        }
        store.set_team_linked(conversation_id, linked).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}
