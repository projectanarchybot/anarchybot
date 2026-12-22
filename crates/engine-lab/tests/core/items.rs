//! The things as the agents reach them: kept for whoever asked, and undone with the conversation.

use anarchy_store::{Item, ItemFilter, PersonId, Place, Role, RoutineId, RoutinePlan, Sight, When};
use anyhow::Context;
use serde_json::{Value, json};

use super::*;

fn tool(name: &str, input: &Value) -> String {
    format!("tool {name} {input}")
}

fn put(title: &str) -> String {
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
    let (invited, browser) = ([1; 32], [2; 32]);
    team.core.invite("Bia", Role::Member, invited).await?;
    let entered = team
        .core
        .accept_invitation(invited, "Bia", browser, "browser".to_owned())
        .await?;
    assert!(entered);
    let bia = team.core.person_names();
    let bia = bia.iter().find(|one| one.name == "Bia").context("no Bia")?;
    let bia = bia.id.clone();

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
        };
        let project = team.project_id.clone();
        let mut events = team.core.watch();
        team.core
            .save_routine(project.clone(), plan.clone(), bia.clone())
            .await?;
        team.core.run_routine(plan.id.clone(), bia.clone()).await?;
        events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;
    }

    assert_eq!(titles(&team, Some(bia)).await?, ["da Bia"]);
    let listed = team.core.conversations(team.project_id.clone()).await?;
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
