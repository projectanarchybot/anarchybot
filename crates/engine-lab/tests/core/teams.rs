//! Teams of bots: made all at once or not at all, and what is linked to them is only read.

use anarchy_core::{CoreError, NewBot, READY_TEAMS, ReadyTeam, TeamMember, TeamRequest};
use anarchy_store::{
    AgentId, Body, Color, ConversationId, Every, Linked, MessageId, PersonId, Reach, Shape,
    StoreError,
};
use anyhow::{Context, Result, bail};
use engine_lab::{FakeMcp, Team};

use super::{ask, assistant::connected, connectors::connect, messages};

const GREETING: &str = "A equipe está pronta.";

fn member(area: Option<&str>, name: &str) -> TeamMember {
    TeamMember {
        bot: NewBot {
            agent_id: AgentId::random(),
            ready: None,
            name: name.to_owned(),
            role: "conduz".to_owned(),
            instructions: "Junte tudo".to_owned(),
            shape: Shape::Petals,
            color: Color::Violet,
        },
        area: area.map(str::to_owned),
    }
}

/// The bots of a ready team that come turned on, each with its own name.
fn asked(team: &Team, ready: &ReadyTeam, suffix: &str) -> TeamRequest {
    TeamRequest {
        conversation_id: ConversationId::random(),
        message_id: MessageId::random(),
        project_id: Some(team.project_id.clone()),
        ready: Some(ready.key.to_owned()),
        name: format!("Equipe{suffix}"),
        greeting: GREETING.to_owned(),
        bots: ready
            .bots
            .iter()
            .filter(|bot| bot.on)
            .map(|bot| member(Some(bot.key), &format!("{}{suffix}", bot.key)))
            .collect(),
        numbers: ready.numbers.iter().map(|&key| key.to_owned()).collect(),
        meeting: true,
        zone: "America/Sao_Paulo".to_owned(),
    }
}

async fn made(team: &Team, request: TeamRequest) -> Result<()> {
    team.core.make_team(PersonId::owner(), request).await?;
    Ok(())
}

#[tokio::test]
async fn every_ready_team_is_made_with_its_group_panel_and_meeting() -> Result<()> {
    let team = connected().await?;
    for (at, ready) in READY_TEAMS.iter().enumerate() {
        let request = asked(&team, ready, &at.to_string());
        let id = request.conversation_id.clone();
        made(&team, request.clone()).await?;
        // Asked again after a lost answer, nothing is made twice.
        made(&team, request).await?;

        let teams = team.core.teams().await?;
        let found = teams
            .iter()
            .find(|one| one.conversation_id == id)
            .context("no team")?;
        assert_eq!(found.ready.as_deref(), Some(ready.key));
        let page = team
            .core
            .live_page(PersonId::owner(), found.page_id.clone())
            .await?;
        let Some(Body::Numbers { items }) = page.blocks.first().map(|block| &block.body) else {
            bail!("{:?}", page.blocks);
        };
        assert_eq!(items.len(), ready.numbers.len());
        let greeted = messages(&team, &id).await?;
        assert_eq!(greeted.len(), 1);
        let meeting = team
            .core
            .plan_meeting(id, "America/Sao_Paulo".to_owned(), PersonId::owner())
            .await?;
        assert_eq!((meeting.every, meeting.weekday), (Every::Week, 1));
    }
    assert_eq!(team.core.teams().await?.len(), READY_TEAMS.len());
    Ok(())
}

#[tokio::test]
async fn a_bot_that_cannot_be_made_leaves_nothing_behind() -> Result<()> {
    let team = connected().await?;
    let [ready, ..] = &READY_TEAMS;
    made(&team, asked(&team, ready, "1")).await?;
    let before = team.core.agents().await?.len();

    // The last bot has the name of one that exists.
    let mut request = asked(&team, ready, "2");
    let taken = format!("{}1", ready.bots.first().context("no bot")?.key);
    request.bots.last_mut().context("no bot")?.bot.name = taken;
    let id = request.conversation_id.clone();
    let refused = team.core.make_team(PersonId::owner(), request).await;

    assert!(
        matches!(refused, Err(CoreError::Store(StoreError::Taken))),
        "{refused:?}"
    );
    assert_eq!(team.core.agents().await?.len(), before);
    assert_eq!(team.core.teams().await?.len(), 1);
    assert!(team.core.open(id, 10).await.is_err());
    Ok(())
}

#[tokio::test]
async fn a_linked_app_is_only_read_by_the_bots_of_the_team() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let team = connected().await?;
    let app = connect(&team, &mcp, "json", "Crm").await?;
    let [ready, ..] = &READY_TEAMS;
    let request = asked(&team, ready, "");
    let id = request.conversation_id.clone();
    let lead = request.bots.first().context("no bot")?.bot.agent_id.clone();
    made(&team, request).await?;

    team.core
        .link_team(
            PersonId::owner(),
            id.clone(),
            Linked::App,
            Some(app.clone()),
        )
        .await?;

    for agent in team.core.agents().await? {
        assert_eq!(agent.profile.tools.connectors, std::slice::from_ref(&app));
        let trust = team.core.trust(agent.id).await?;
        assert_eq!(trust.apps.get(&app), Some(&Reach::Reads));
    }
    assert_eq!(
        team.core.teams().await?.first().and_then(|one| one.linked),
        Some(Linked::App)
    );
    // The first turn of the bot is told the greeting too: only after it does it hear one line.
    ask(&team, &id, &lead, "echo oi").await?;
    // Writing is refused without being asked, and a system that went away stops nothing.
    let written = r#"tool crm_say {"text":"oi"}"#;
    let said = ask(&team, &id, &lead, written).await?;
    assert!(said.starts_with("error: "), "{said}");
    drop(mcp);
    let said = ask(&team, &id, &lead, written).await?;
    assert!(said.starts_with("error: "), "{said}");
    Ok(())
}
