//! Several people in one program: a change of who does what holds at once, also in a turn that
//! runs, and what is divided goes back to whose it is.

use anarchy_store::{Audience, ItemFilter, Share};
use serde_json::json;

use super::*;

/// Bia, in a conversation where Nina goes on answering her.
async fn bia_at_work() -> Result<(Team, AgentId, PersonId, Receiver<Event>, ConversationId)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let bia = joined(&team, "Bia").await?;
    let mut events = team.core.watch();
    let id = ConversationId::random();
    let mut asked = request("slow");
    asked.by = Some(bia.clone());
    team.core
        .create_conversation(
            id.clone(),
            team.project_id.clone(),
            vec![nina.clone()],
            asked,
        )
        .await?;
    until_text(&mut events, &id).await?;
    Ok((team, nina, bia, events, id))
}

#[tokio::test]
async fn a_person_taken_out_in_the_middle_of_a_turn_has_it_stopped() -> Result<()> {
    let (team, nina, bia, mut events, id) = bia_at_work().await?;
    team.core.remove_person(bia).await?;
    until_stopped(&mut events, &id, &nina).await
}

#[tokio::test]
async fn a_bot_kept_to_its_owner_stops_what_it_did_for_another() -> Result<()> {
    let (team, nina, _, mut events, id) = bia_at_work().await?;
    team.core
        .set_bot_users(nina.clone(), PersonId::owner(), Audience::Mine, Vec::new())
        .await?;
    until_stopped(&mut events, &id, &nina).await
}

#[tokio::test]
async fn a_bot_is_not_called_for_who_may_not_use_it() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.team.delegates = true
        })
        .await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let bia = joined(&team, "Bia").await?;
    team.core
        .set_bot_users(ivo.clone(), PersonId::owner(), Audience::Mine, Vec::new())
        .await?;

    let mut events = team.core.watch();
    let id = ConversationId::random();
    let task = json!({"name": "Ivo", "task": "echo pong"});
    let mut asked = request(&format!("tool ask_teammate {task}"));
    asked.by = Some(bia);
    team.core
        .create_conversation(
            id.clone(),
            team.project_id.clone(),
            vec![nina.clone()],
            asked,
        )
        .await?;
    until_done(&mut events, &id, &nina).await?;

    // It tried, and was told no.
    let told = last_text(&team, &id).await?;
    assert!(told.starts_with("error:"), "{told}");
    let answered = messages(&team, &id).await?;
    assert!(
        answered
            .iter()
            .all(|message| message.agent_id.as_ref() != Some(&ivo)),
        "{answered:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_list_divided_with_the_house_is_private_again() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 1).await?;
    let bia = joined(&team, "Bia").await?;
    let milk = serde_json::from_value(json!({"kind": "entry", "title": "Leite", "list": "Feira"}))?;
    // Who comes in begins with nothing divided.
    team.core
        .set_share(bia.clone(), Share::Shopping, true)
        .await?;
    team.core.save_item(bia.clone(), milk).await?;
    let seen = || {
        team.core
            .items(Some(PersonId::owner()), ItemFilter::default(), 0)
    };
    assert_eq!(seen().await?.len(), 1);

    team.core.set_share(bia, Share::Shopping, false).await?;
    assert!(seen().await?.is_empty());
    Ok(())
}
