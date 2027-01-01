//! The vote and the notes of a conversation, as the bots of a group use them by their tools.

use anarchy_store::{Engine, PersonId};
use anyhow::{Context, Result, ensure};
use serde_json::json;

use super::{ask, fake, messages};
use engine_lab::{Team, events_until};

#[tokio::test]
async fn a_bot_opens_a_vote_reads_it_and_adds_to_the_notes() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let lia = team.agent("Lia", Engine::Claude).await?;
    let tobias = team.agent("Tobias", Engine::Claude).await?;
    let mut events = team.core.watch();
    let rules = json!({"question": "Que horas saimos?", "options": ["7:00", "9:00"]});
    let id = team
        .converse(&[&lia, &tobias], &format!("tool group_vote {rules}"))
        .await?;
    events_until(
        &mut events,
        |event| matches!(event, anarchy_core::Event::Carded { card, .. } if card.vote.is_some()),
    )
    .await?;
    let said = messages(&team, &id).await?;
    let vote = said
        .iter()
        .find_map(|one| one.card.as_ref()?.vote.clone())
        .context("no vote under the answer")?;
    let owner = PersonId::owner();
    team.core
        .cast_vote(id.clone(), vote, owner, vec![1])
        .await?;

    // Lia was the last asked, so no name is needed, and the command has to come first.
    let told = ask(&team, &id, &lia, "tool group_vote {}").await?;
    ensure!(told.contains("9:00: 1"), "{told}");

    let add = json!({"add": ["Levar agua"]});
    ask(&team, &id, &lia, &format!("tool subject_notes {add}")).await?;
    let notes = team.core.subject_notes(id).await?;
    ensure!(notes == "Levar agua", "{notes}");
    Ok(())
}
