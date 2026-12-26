//! The things as the agents reach them: kept for whoever asked, and undone with the conversation.
//! And the tasks as cards that follow the work of the agent they were given to.

use std::time::Duration;

use anarchy_store::{
    Answer, Item, ItemFilter, ItemId, PersonId, Place, RoutineId, RoutinePlan, Rules, Sight, Stage,
    When,
};
use anyhow::Context;
use serde_json::{Value, json};
use tokio::time::timeout;

use super::*;

pub(super) fn tool(name: &str, input: &Value) -> String {
    format!("tool {name} {input}")
}

pub(super) fn put(title: &str) -> String {
    let items = json!({"items": [{"kind": "task", "title": title}]});
    tool("things_put", &items)
}

async fn titles(team: &Team, sight: Sight) -> Result<Vec<String>> {
    let items = team.core.items(sight, ItemFilter::default(), 0).await?;
    Ok(items.into_iter().map(|item: Item| item.title).collect())
}

#[tokio::test]
async fn what_an_agent_notes_belongs_to_who_asked_and_is_undone_at_once() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let owner = Some(PersonId::owner());

        let id = converse_and_wait(&team, &nina, &put("comprar pão")).await?;

        assert!(
            last_text(&team, &id).await?.starts_with("ok: "),
            "{engine:?}"
        );
        assert_eq!(titles(&team, owner.clone()).await?, ["comprar pão"]);
        assert_eq!(titles(&team, None).await?, Vec::<String>::new());
        let found = ask(&team, &id, &nina, &tool("things_find", &json!({}))).await?;
        assert!(found.contains("comprar pão"), "{found}");

        let undone = ask(&team, &id, &nina, &tool("things_undo", &json!({}))).await?;

        assert!(undone.contains("Undone: 1."), "{undone}");
        assert_eq!(titles(&team, owner).await?, Vec::<String>::new());
    }
    Ok(())
}

#[tokio::test]
async fn a_routine_of_another_person_reaches_their_things_and_not_the_owners() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    converse_and_wait(&team, &nina, &put("segredo do dono")).await?;
    let bia = joined(&team, "Bia").await?;

    for task in [put("da Bia"), tool("things_find", &json!({}))] {
        let plan = RoutinePlan {
            id: RoutineId::random(),
            name: "Coisas".to_owned(),
            agent_id: nina.clone(),
            flow_id: None,
            task,
            on: false,
            when: When::Call,
            zone: "UTC".to_owned(),
            place: Place::New,
            rules: Rules::default(),
        };
        let project = team.project_id.clone();
        let mut events = team.core.watch();
        team.core
            .save_routine(project.clone(), plan.clone(), bia.clone())
            .await?;
        team.core.run_routine(plan.id.clone(), bia.clone()).await?;
        events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;
    }

    assert_eq!(titles(&team, Some(bia.clone())).await?, ["da Bia"]);
    // What her routine said is in conversations of hers.
    let listed = team
        .core
        .conversations(team.project_id.clone(), Some(bia))
        .await?;
    let mut said = Vec::new();
    for conversation in listed {
        said.push(last_text(&team, &conversation.conversation.id).await?);
    }
    let found = said
        .iter()
        .find(|text| text.contains("da Bia") && text.contains("task"))
        .context("nothing found")?;
    assert!(!found.contains("segredo do dono"), "{found}");
    Ok(())
}

/// A task of the owner given to Nina.
async fn card(team: &Team, title: &str) -> Result<ItemId> {
    let input = json!({"kind": "task", "title": title, "agent": "nina"});
    let input = serde_json::from_value(input)?;
    Ok(team.core.save_item(PersonId::owner(), input).await?.id)
}

async fn read(team: &Team, id: &ItemId) -> Result<Item> {
    let items = team
        .core
        .items(Some(PersonId::owner()), ItemFilter::default(), 0)
        .await?;
    let found = items.into_iter().find(|item| item.id == *id);
    found.context("no card")
}

/// Waits until the card is in a stage.
async fn until_stage(
    team: &Team,
    events: &mut Receiver<Event>,
    id: &ItemId,
    stage: Stage,
) -> Result<Item> {
    loop {
        let item = read(team, id).await?;
        if item.stage == Some(stage) {
            return Ok(item);
        }
        timeout(Duration::from_secs(30), events.recv())
            .await
            .with_context(|| format!("still {item:?}"))??;
    }
}

async fn start(team: &Team, id: &ItemId) -> Result<()> {
    let project = team.project_id.clone();
    Ok(team
        .core
        .start_item(project, PersonId::owner(), id.clone())
        .await?)
}

#[tokio::test]
async fn a_task_given_to_an_agent_is_done_when_its_turn_ends() -> Result<()> {
    for engine in ENGINES {
        let (team, _) = team_of_one(engine, 4).await?;
        let id = card(&team, "echo feito").await?;
        let mut events = team.core.watch();

        start(&team, &id).await?;
        let done = until_stage(&team, &mut events, &id, Stage::Done).await?;

        assert!(done.done_at.is_some(), "{engine:?}");
        let conversation = done.conversation_id.context("no conversation")?;
        assert_eq!(last_text(&team, &conversation).await?, "feito");
    }
    Ok(())
}

#[tokio::test]
async fn a_card_waits_while_its_agent_asks_the_person() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let id = card(&team, "use mystery x").await?;
    let before = team.core.board_rev().await?;
    let mut events = team.core.watch();

    start(&team, &id).await?;
    let request = asked_of_person(&mut events).await?;
    assert_eq!(read(&team, &id).await?.stage, Some(Stage::Waiting));
    team.core.answer(request.id, Answer::Refuse).await?;
    until_stage(&team, &mut events, &id, Stage::Done).await?;

    // Doing, waiting, doing again and done.
    assert_eq!(team.core.board_rev().await? - before, 4);
    Ok(())
}

#[tokio::test]
async fn a_task_that_was_not_finished_comes_back_with_the_reason() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let failing = card(&team, "crash").await?;
    let mut events = team.core.watch();

    start(&team, &failing).await?;
    let back = until_stage(&team, &mut events, &failing, Stage::Todo).await?;
    assert!(back.reason.is_some_and(|why| why != "stopped"));

    let id = card(&team, "wait").await?;
    start(&team, &id).await?;
    assert!(start(&team, &id).await.is_err());
    until_answering(&mut events, &nina).await?;
    let conversation = read(&team, &id).await?.conversation_id;
    let conversation = conversation.context("no conversation")?;

    // The work is still followed after a restart in the middle of it.
    let team = restart_at_work(team, &conversation, &nina).await?;
    assert_eq!(read(&team, &id).await?.stage, Some(Stage::Doing));
    let mut events = team.core.watch();
    team.core.stop(conversation, nina.clone()).await?;
    let back = until_stage(&team, &mut events, &id, Stage::Todo).await?;
    assert_eq!(back.reason.as_deref(), Some("stopped"));
    assert_eq!(back.done_at, None);

    start(&team, &id).await?;
    team.core.remove_agent(nina, PersonId::owner()).await?;
    let back = until_stage(&team, &mut events, &id, Stage::Todo).await?;
    assert_eq!(back.agent_id, None);
    assert!(start(&team, &id).await.is_err());
    Ok(())
}

#[tokio::test]
async fn a_dragged_card_takes_its_place_without_touching_the_others() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let mut ids = Vec::new();
    for title in ["um", "dois", "tres"] {
        ids.push(card(&team, title).await?);
    }
    let kept = [read(&team, &ids[0]).await?, read(&team, &ids[1]).await?];
    let owner = PersonId::owner;

    let above = Some(ids[1].clone());
    team.core
        .move_item(owner(), ids[2].clone(), Stage::Todo, above)
        .await?;

    let cards = ItemFilter {
        stage: Some(Stage::Todo),
        ..ItemFilter::default()
    };
    let cards = team.core.items(Some(owner()), cards, 0).await?;
    let titles: Vec<_> = cards.into_iter().map(|card| card.title).collect();
    assert_eq!(titles, ["um", "tres", "dois"]);
    for before in kept {
        assert_eq!(read(&team, &before.id).await?, before);
    }

    team.core
        .move_item(owner(), ids[0].clone(), Stage::Done, None)
        .await?;
    assert!(read(&team, &ids[0]).await?.done_at.is_some());
    team.core
        .finish_item(owner(), ids[0].clone(), false)
        .await?;
    assert_eq!(read(&team, &ids[0]).await?.stage, Some(Stage::Todo));
    Ok(())
}

#[tokio::test]
async fn taking_a_card_from_its_agent_stops_the_turn() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = card(&team, "wait").await?;
    let mut events = team.core.watch();
    start(&team, &id).await?;
    until_answering(&mut events, &nina).await?;

    team.core
        .move_item(PersonId::owner(), id.clone(), Stage::Todo, None)
        .await?;

    events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;
    let card = read(&team, &id).await?;
    // Where the person put it, with nothing said about a work that did not finish.
    assert_eq!((card.stage, card.reason), (Some(Stage::Todo), None));
    Ok(())
}
