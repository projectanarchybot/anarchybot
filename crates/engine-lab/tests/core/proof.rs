//! What goes under an answer: what was checked, the rows of a request split in several, and the
//! answer of a bot from outside a group.

use std::time::Duration;

use anarchy_store::{Card, MessageId, PersonId, SplitRow, Stage};
use anyhow::Context;
use serde_json::json;
use tokio::time::timeout;

use super::{guests::invited, items::tool, *};

async fn answer(team: &Team, id: &ConversationId) -> Result<(MessageId, Card)> {
    let last = messages(team, id).await?.pop().context("no answer")?;
    let card = last.card.context("no card under the answer")?;
    Ok((last.id, *card))
}

#[tokio::test]
async fn a_claim_nothing_shows_is_not_checked_and_is_looked_at_again_only_once() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let claim = json!({"checked": [{"line": "O site já mostra Pago", "saw": "Pago"}]});

    let id = converse_and_wait(&team, &nina, &tool("answer_card", &claim)).await?;

    let (message, card) = answer(&team, &id).await?;
    let proof = card.proof.context("no proof")?;
    assert!(proof.unchecked && proof.checks.is_empty(), "{proof:?}");
    let look = || {
        team.core.look_again(
            team.project_id.clone(),
            PersonId::owner(),
            id.clone(),
            message.clone(),
        )
    };
    look().await?;
    assert!(look().await.is_err(), "a second routine was made");
    let (_, card) = answer(&team, &id).await?;
    assert!(card.proof.is_some_and(|proof| proof.again));
    Ok(())
}

async fn rows(team: &Team, id: &ConversationId, message: &MessageId) -> Result<Vec<SplitRow>> {
    let person = PersonId::owner();
    Ok(team
        .core
        .split_rows(person, id.clone(), message.clone())
        .await?)
}

/// Waits until the rows are in these stages.
async fn until_stages(
    team: &Team,
    events: &mut Receiver<Event>,
    id: &ConversationId,
    message: &MessageId,
    stages: [Stage; 3],
) -> Result<Vec<SplitRow>> {
    loop {
        let found = rows(team, id, message).await?;
        if found.iter().map(|row| row.stage).eq(stages) {
            return Ok(found);
        }
        timeout(Duration::from_secs(30), events.recv())
            .await
            .with_context(|| format!("still {found:?}"))??;
    }
}

#[tokio::test]
async fn each_row_goes_by_itself_and_one_is_stopped_alone() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    // Splitting is of a bot that shares work out.
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.team.delegates = true;
        })
        .await?;
    let split = json!({"rows": [
        {"what": "echo feito"},
        {"what": "wait"},
        {"what": "Voo de sexta", "missing": "De manhã ou à noite?"},
    ]});
    let mut events = team.core.watch();

    let id = converse_and_wait(&team, &nina, &tool("split_request", &split)).await?;

    let (message, card) = answer(&team, &id).await?;
    assert!(card.split);
    let running = [Stage::Done, Stage::Doing, Stage::Todo];
    let found = until_stages(&team, &mut events, &id, &message, running).await?;
    assert_eq!(found[2].asks.as_deref(), Some("De manhã ou à noite?"));
    // A page loaded again is told the same.
    assert_eq!(rows(&team, &id, &message).await?, found);

    team.core
        .move_item(PersonId::owner(), found[1].id.clone(), Stage::Todo, None)
        .await?;

    let stopped = [Stage::Done, Stage::Todo, Stage::Todo];
    let after = until_stages(&team, &mut events, &id, &message, stopped).await?;
    assert_eq!(after[0], found[0]);
    assert_eq!(after[2], found[2]);
    Ok(())
}

#[tokio::test]
async fn a_bot_from_outside_answers_once_each_time_and_never_joins() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let tobias = team.agent("Tobias", Engine::Claude).await?;
    let mut events = team.core.watch();
    let group = team.converse(&[&nina, &ivo], "@Nina echo oi").await?;
    until_done(&mut events, &group, &nina).await?;

    for text in ["@Tobias echo um", "@Tobias echo dois"] {
        let mut events = team.core.watch();
        let (person, asked) = (PersonId::owner(), request(text));
        team.core
            .ask_once(person, group.clone(), tobias.clone(), asked)
            .await?;
        until_done(&mut events, &group, &tobias).await?;

        let (_, card) = answer(&team, &group).await?;
        assert!(card.once, "{card:?}");
        let members = open(&team, &group).await?.conversation.agent_ids;
        assert!(!members.contains(&tobias), "{members:?}");
    }

    let guest = invited(&team, &group).await?;
    let refused = team
        .core
        .ask_once(guest, group.clone(), tobias, request("@Tobias echo três"));
    assert!(
        refused.await.is_err(),
        "a guest reached a bot they do not see"
    );
    let inside = team
        .core
        .ask_once(PersonId::owner(), group, ivo, request("echo"));
    assert!(
        inside.await.is_err(),
        "a member was asked as if from outside"
    );
    Ok(())
}
