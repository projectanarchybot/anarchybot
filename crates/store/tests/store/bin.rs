//! The bin: what is removed leaves every list and comes back as it was, only for whoever it is of,
//! until it is deleted for good.

use anarchy_store::{
    BinEntry, BinId, BinKind, BinMissing, BroughtBack, FactSubject, Flow, FlowId, FlowStep, Item,
    ItemId, PathStep, Place, RoutineId, RoutinePlan, Rules, Undo, When,
};

use super::{
    going_back::joined,
    items::{author, item},
    *,
};

async fn binned(store: &Store, person: PersonId) -> Result<Vec<BinEntry>> {
    Ok(store.bin(person).await?)
}

async fn mine(store: &Store) -> Result<Vec<BinEntry>> {
    binned(store, PersonId::owner()).await
}

/// Brings back the only entry of the owner.
async fn back(store: &Store) -> Result<BroughtBack> {
    let entry = mine(store).await?.pop().context("nothing in the bin")?;
    Ok(store
        .restore_from_bin(PersonId::owner(), entry.id, |_| {})
        .await?)
}

/// The names of the bots of the conversation of the fixture, in their order.
async fn there(fixture: &Fixture) -> Result<Vec<AgentId>> {
    let id = fixture.conversation.id.clone();
    Ok(fixture.store.conversation(id).await?.agent_ids)
}

fn kinds(entries: &[BinEntry]) -> Vec<BinKind> {
    entries.iter().map(|entry| entry.kind).collect()
}

#[tokio::test]
async fn a_removed_conversation_leaves_every_list_and_comes_back_whole() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, id) = (&fixture.store, fixture.conversation.id.clone());
    fixture
        .finish(&fixture.started().await?, done("pronto"))
        .await?;
    let project = fixture.conversation.project_id.clone();
    let listed = async || {
        let found = store.conversations(project.clone(), Some(PersonId::owner()));
        anyhow::Ok(found.await?.len())
    };
    let found = async || {
        let found = store.search("primeiro", None, Some(PersonId::owner()));
        anyhow::Ok(found.await?.len())
    };
    let before = fixture.texts().await?;
    assert_eq!((listed().await?, found().await?), (1, 1));

    store
        .remove_conversation(id.clone(), Some(PersonId::owner()), 30)
        .await?;

    assert_eq!((listed().await?, found().await?), (0, 0));
    assert!(fixture.texts().await?.is_empty());
    let entries = mine(store).await?;
    assert_eq!(kinds(&entries), [BinKind::Conversation]);
    assert_eq!(entries[0].name, "Pix");
    assert_eq!(entries[0].subject, id.to_string());

    // The notice that shows right after removing names what was removed, not its entry.
    let undone: BinId = id.to_string().parse()?;
    let brought = store
        .restore_from_bin(PersonId::owner(), undone, |_| {})
        .await?;

    assert_eq!(brought.missing, []);
    assert_eq!((listed().await?, found().await?), (1, 1));
    assert_eq!(fixture.texts().await?, before);
    assert_eq!(store.conversation(id).await?.title, "Pix");
    assert_eq!(there(&fixture).await?, std::slice::from_ref(&fixture.nina));
    assert!(mine(store).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_removed_bot_comes_back_to_its_conversations_under_a_free_name() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    store
        .remove_agent(fixture.nina.clone(), PersonId::owner(), 30)
        .await?;
    assert!(there(&fixture).await?.is_empty());
    // A bot made meanwhile took the name.
    let other = AgentId::random();
    store.create_agent(other, profile("Nina"), None, 31).await?;

    back(store).await?;

    assert_eq!(there(&fixture).await?, std::slice::from_ref(&fixture.nina));
    assert_eq!(
        store.agent(fixture.nina.clone()).await?.profile.name,
        "Nina 2"
    );
    Ok(())
}

#[tokio::test]
async fn a_removed_flow_turns_its_routine_back_on_when_it_comes_back() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let project = fixture.conversation.project_id.clone();
    let flow = Flow {
        id: FlowId::random(),
        project_id: project.clone(),
        name: "Fechamento".to_owned(),
        steps: vec![PathStep::from(FlowStep {
            agent_id: fixture.nina.clone(),
            task: "Some as contas".to_owned(),
            wait: false,
        })],
        on_fail: Default::default(),
        proposed: false,
        paused: false,
    };
    store.put_flow(flow.clone(), PersonId::owner(), 5).await?;
    let routine = RoutinePlan {
        id: RoutineId::random(),
        name: "Toda sexta".to_owned(),
        agent_id: fixture.nina.clone(),
        flow_id: Some(flow.id.clone()),
        task: "Feche".to_owned(),
        on: true,
        when: When::Clock {
            days: vec![5],
            at: "09:00".to_owned(),
            month_day: None,
            month: None,
            also: Vec::new(),
        },
        zone: "UTC".to_owned(),
        place: Place::Same,
        rules: Rules::default(),
    };
    store
        .save_routine(
            routine.clone(),
            project.clone(),
            Some(100),
            PersonId::owner(),
            6,
        )
        .await?;
    let on = async || anyhow::Ok(store.routine(routine.id.clone()).await?.plan.on);

    store
        .remove_flow(flow.id.clone(), PersonId::owner())
        .await?;
    assert!(store.flows(project.clone()).await?.is_empty());
    assert!(!on().await?);

    let brought = back(store).await?;

    let names = store.flows(project).await?;
    let names: Vec<_> = names.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Fechamento"]);
    assert!(on().await?);
    assert_eq!(brought.routines, std::slice::from_ref(&routine.id));

    // A routine whose bot is gone comes back turned off, and it is said.
    store
        .remove_routine(routine.id.clone(), Some(PersonId::owner()))
        .await?;
    store
        .remove_agent(fixture.nina.clone(), PersonId::owner(), 30)
        .await?;
    let entries = mine(store).await?;
    let entry = entries.iter().find(|one| one.kind == BinKind::Routine);
    let entry = entry.context("no routine")?.id.clone();
    let brought = store
        .restore_from_bin(PersonId::owner(), entry, |_| {})
        .await?;
    assert_eq!(brought.missing, [BinMissing::Bot]);
    assert!(!on().await?);
    Ok(())
}

#[tokio::test]
async fn a_forgotten_memory_and_a_removed_thing_come_back_from_the_bin() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, sight) = (&fixture.store, Some(PersonId::owner()));
    let note = fixture
        .knows(PersonId::owner(), "Prefere chá", FactSubject::Home)
        .await?;
    store
        .remove_note(sight.clone(), note.clone(), PersonId::owner())
        .await?;
    assert!(store.facts(sight.clone(), false, 0).await?.is_empty());
    back(store).await?;
    assert_eq!(store.facts(sight.clone(), false, 0).await?.len(), 1);
    // The undo of the screen is the same thing: nothing is left in the bin by it.
    store
        .remove_note(sight.clone(), note.clone(), PersonId::owner())
        .await?;
    store.restore_fact(sight.clone(), note, 40).await?;
    assert!(mine(store).await?.is_empty());

    let id = ItemId::random();
    let made = item(&id, Some(&PersonId::owner()), "Levar o bolo");
    let change = async |to: Option<Item>| {
        store
            .change_items(
                sight.clone(),
                vec![id.clone()],
                author(),
                50,
                move |_, _| Ok(to.clone()),
            )
            .await
    };
    change(Some(made)).await?;
    change(None).await?;
    let entries = mine(store).await?;
    assert_eq!(kinds(&entries), [BinKind::Thing]);
    assert_eq!(entries[0].sort.as_deref(), Some("task"));
    back(store).await?;
    assert_eq!(
        store.item(sight.clone(), id.clone()).await?.title,
        "Levar o bolo"
    );

    change(None).await?;
    store.undo_items(sight, Undo::Item(id), |_| {}).await?;
    assert!(mine(store).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_bin_is_of_each_person_and_is_deleted_for_good() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let bia = joined(store, "Bia").await?;
    let id = fixture.conversation.id.clone();
    store
        .remove_conversation(id.clone(), Some(PersonId::owner()), 30)
        .await?;
    let entry = mine(store).await?.pop().context("nothing")?.id;

    assert!(binned(store, bia.clone()).await?.is_empty());
    for refused in [
        store
            .restore_from_bin(bia.clone(), entry.clone(), |_| {})
            .await
            .err(),
        store
            .discard_bin(bia.clone(), Some(entry.clone()))
            .await
            .err(),
    ] {
        assert!(
            matches!(refused, Some(StoreError::NotFound(_))),
            "{refused:?}"
        );
    }

    store
        .discard_bin(PersonId::owner(), Some(entry.clone()))
        .await?;
    assert!(mine(store).await?.is_empty());
    let gone = store
        .restore_from_bin(PersonId::owner(), entry, |_| {})
        .await;
    assert!(matches!(gone, Err(StoreError::NotFound(_))), "{gone:?}");
    while store.purge_bin(1).await? {}
    assert!(matches!(
        store.conversation(id).await,
        Err(StoreError::Removed)
    ));

    // What a person removed goes with them at once.
    let theirs = ConversationId::random();
    let conversation = Conversation {
        id: theirs.clone(),
        ..fixture.conversation.clone()
    };
    store
        .create_conversation(conversation, message("oi"), vec![fixture.nina.clone()])
        .await?;
    store
        .remove_conversation(theirs, Some(bia.clone()), 60)
        .await?;
    assert_eq!(binned(store, bia.clone()).await?.len(), 1);
    store.remove_person(bia.clone(), 70).await?;
    assert!(binned(store, bia).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn only_what_stayed_thirty_days_is_cleared_by_time() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let id = fixture.conversation.id.clone();
    store
        .remove_conversation(id, Some(PersonId::owner()), 30)
        .await?;
    let at = mine(store).await?.first().context("nothing")?.at;

    while store.purge_bin(at).await? {}
    assert_eq!(mine(store).await?.len(), 1);
    while store.purge_bin(at + 1).await? {}
    assert!(mine(store).await?.is_empty());
    Ok(())
}
