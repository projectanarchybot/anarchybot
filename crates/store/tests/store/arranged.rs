//! The order each person gives to their bots, groups and apps.

use anarchy_store::{Arrangeable, Move, Persona};

use super::*;

fn moved(kind: Arrangeable, id: &str, pinned: bool, before: Option<&str>) -> Move {
    Move {
        kind,
        id: id.to_owned(),
        pinned,
        before: before.map(str::to_owned),
    }
}

fn bot(id: &AgentId, pinned: bool, before: Option<&AgentId>) -> Move {
    moved(
        Arrangeable::Bot,
        id.as_str(),
        pinned,
        before.map(AgentId::as_str),
    )
}

/// The bots of a person as they are kept: the name, with a mark on the pinned.
async fn order(store: &Store, person: &PersonId) -> Result<Vec<String>> {
    let agents = store.agents().await?;
    let arrangement = store.arrangement(person.clone()).await?;
    Ok(arrangement
        .bots
        .into_iter()
        .filter_map(|one| {
            let agent = agents.iter().find(|agent| agent.id.as_str() == one.id)?;
            let mark = if one.pinned { "*" } else { "" };
            Some(format!("{}{mark}", agent.profile.name))
        })
        .collect())
}

async fn another(store: &Store, name: &str, at: i64) -> Result<AgentId> {
    let id = AgentId::random();
    store
        .create_agent(id.clone(), profile(name), None, at)
        .await?;
    Ok(id)
}

/// Nina and Ivo, and Dora made after them, with the owner who puts them in order.
async fn with_dora() -> Result<(Fixture, PersonId, AgentId)> {
    let fixture = Fixture::new().await?;
    let dora = another(&fixture.store, "Dora", 3).await?;
    Ok((fixture, PersonId::owner(), dora))
}

#[tokio::test]
async fn the_order_survives_bots_that_go_and_come() -> Result<()> {
    let (fixture, owner, dora) = with_dora().await?;
    let Fixture {
        store, nina, ivo, ..
    } = &fixture;
    assert!(order(store, &owner).await?.is_empty());

    assert!(store.arrange(owner.clone(), bot(&dora, true, None)).await?);
    assert_eq!(order(store, &owner).await?, ["Dora*", "Nina", "Ivo"]);

    store
        .remove_agent(nina.clone(), PersonId::owner(), 4)
        .await?;
    another(store, "Rui", 5).await?;
    assert_eq!(order(store, &owner).await?, ["Dora*", "Ivo"]);
    // A new one goes to the end, and one that is gone is ignored.
    assert!(!store.arrange(owner.clone(), bot(nina, true, None)).await?);
    // Taken ahead of one that is gone, it goes last.
    let last = bot(ivo, false, Some(nina));
    assert!(store.arrange(owner.clone(), last).await?);
    assert_eq!(order(store, &owner).await?, ["Dora*", "Rui", "Ivo"]);
    Ok(())
}

#[tokio::test]
async fn the_pinned_stay_ahead_of_the_others() -> Result<()> {
    let (fixture, owner, dora) = with_dora().await?;
    let Fixture {
        store, nina, ivo, ..
    } = &fixture;

    store.arrange(owner.clone(), bot(ivo, true, None)).await?;
    // Ahead of an unpinned one, a pinned one goes no further than the last pinned.
    store
        .arrange(owner.clone(), bot(&dora, true, Some(nina)))
        .await?;
    assert_eq!(order(store, &owner).await?, ["Ivo*", "Dora*", "Nina"]);
    store
        .arrange(owner.clone(), bot(&dora, false, Some(ivo)))
        .await?;
    assert_eq!(order(store, &owner).await?, ["Ivo*", "Dora", "Nina"]);
    let again = bot(&dora, false, Some(nina));
    assert!(!store.arrange(owner.clone(), again).await?);
    Ok(())
}

#[tokio::test]
async fn each_person_has_an_order_and_the_assistant_is_in_none() -> Result<()> {
    let fixture = Fixture::new().await?;
    let Fixture {
        store, nina, ivo, ..
    } = &fixture;
    let (owner, bia) = (PersonId::owner(), PersonId::random());
    let persona = Persona::default();
    store
        .set_persona(owner.clone(), Some(nina.clone()), persona)
        .await?;

    assert!(!store.arrange(owner.clone(), bot(nina, true, None)).await?);
    assert!(store.arrange(owner.clone(), bot(ivo, true, None)).await?);
    assert!(store.arrange(bia.clone(), bot(nina, true, None)).await?);

    assert_eq!(order(store, &owner).await?, ["Ivo*"]);
    assert_eq!(order(store, &bia).await?, ["Nina*", "Ivo"]);
    Ok(())
}

#[tokio::test]
async fn two_devices_at_once_lose_no_bot() -> Result<()> {
    let (fixture, owner, dora) = with_dora().await?;
    let Fixture {
        store, nina, ivo, ..
    } = &fixture;

    tokio::try_join!(
        store.arrange(owner.clone(), bot(&dora, true, None)),
        store.arrange(owner.clone(), bot(ivo, false, Some(nina))),
    )?;

    assert_eq!(order(store, &owner).await?, ["Dora*", "Ivo", "Nina"]);
    Ok(())
}

#[tokio::test]
async fn only_a_group_everybody_sees_is_pinned_and_it_goes_with_the_conversation() -> Result<()> {
    let fixture = Fixture::new().await?;
    let Fixture {
        store, nina, ivo, ..
    } = &fixture;
    let owner = PersonId::owner();
    let group = Conversation {
        id: ConversationId::random(),
        agent_ids: vec![nina.clone(), ivo.clone()],
        ..fixture.conversation.clone()
    };
    store
        .create_conversation(group.clone(), message("os dois"), vec![nina.clone()])
        .await?;
    let alone = fixture.conversation.id.as_str();
    let pin = |id: &str| moved(Arrangeable::Group, id, true, None);

    assert!(!store.arrange(owner.clone(), pin(alone)).await?);
    assert!(!store.arrange(owner.clone(), pin("nada")).await?);
    assert!(store.arrange(owner.clone(), pin(group.id.as_str())).await?);
    let kept = store.arrangement(owner.clone()).await?.groups;
    assert_eq!(kept, [group.id.as_str()]);

    store.remove_conversation(group.id.clone(), None, 5).await?;
    assert!(store.arrangement(owner).await?.groups.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_menu_of_a_browser_is_taken_once() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let owner = PersonId::owner();
    let keys = |keys: &[&str]| keys.iter().map(ToString::to_string).collect::<Vec<_>>();

    let had = keys(&["conversas", "quadro", "quadro", "../x", "agenda"]);
    assert!(store.start_menu(owner.clone(), had).await?);
    let other = keys(&["conversas", "uso"]);
    assert!(!store.start_menu(owner.clone(), other).await?);
    assert_eq!(
        store.arrangement(owner.clone()).await?.apps,
        ["conversas", "quadro", "agenda"]
    );

    let agenda = moved(Arrangeable::App, "agenda", true, Some("quadro"));
    assert!(store.arrange(owner.clone(), agenda).await?);
    let out = moved(Arrangeable::App, "quadro", false, None);
    assert!(store.arrange(owner.clone(), out).await?);
    assert_eq!(
        store.arrangement(owner).await?.apps,
        ["conversas", "agenda"]
    );
    Ok(())
}
