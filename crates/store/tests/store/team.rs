//! Who has the place in a conversation while agents ask one another.

use anarchy_store::{
    Autonomy, Ceiling, Handing, Item, ItemId, PersonId, Stage, Start, Tools, TurnId,
};

use super::{
    items::{author, item},
    *,
};

impl Fixture {
    /// `from` asks a new agent for something.
    async fn asks(&self, from: &StartedTurn, name: &str) -> Result<TurnId> {
        let to = AgentId::random();
        self.store
            .create_agent(to.clone(), profile(name), None, 3)
            .await?;
        let handed = self
            .store
            .hand_off(Handing {
                from_turn: from.id,
                from_agent: from.agent.id.clone(),
                conversation_id: self.conversation.id.clone(),
                to,
                task: "Confira".to_owned(),
                instead_of: None,
                ceiling: Ceiling {
                    autonomy: Autonomy::Read,
                    tools: Tools::default(),
                    secrets: Vec::new(),
                    folder: from.folder.clone(),
                    chain: vec![from.agent.id.clone()],
                    depth: 3,
                    root: from.id,
                    fed: false,
                },
                at: 16,
                beside: false,
            })
            .await?;
        match handed {
            Ok(handed) => Ok(handed.turn),
            Err(refused) => bail!("refused: {refused:?}"),
        }
    }
}

#[tokio::test]
async fn whoever_has_its_answer_waits_for_the_one_speaking() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let nina = fixture.started().await?;
    fixture.asks(&nina, "Lia").await?;
    fixture.asks(&nina, "Dora").await?;
    let lia = fixture.started().await?;
    let of_lia = fixture.asks(&lia, "Tobias").await?;
    let dora = fixture.started().await?;
    let of_dora = fixture.asks(&dora, "Caio").await?;

    let tobias = fixture.started().await?;
    assert_eq!(tobias.id, of_lia);
    fixture.finish(&tobias, done("pronto")).await?;
    // Another request takes the place before Lia has it back.
    let caio = fixture.started().await?;
    assert_eq!(caio.id, of_dora);

    assert!(!store.came_back(lia.id, of_lia).await?);
    fixture.finish(&caio, done("pronto")).await?;
    assert!(store.came_back(lia.id, of_lia).await?);
    assert!(!store.came_back(dora.id, of_dora).await?);
    fixture.finish(&lia, done("pronto")).await?;
    assert!(store.came_back(dora.id, of_dora).await?);
    Ok(())
}

#[tokio::test]
async fn a_card_is_not_done_while_a_teammate_works_on_it() -> Result<()> {
    let mut fixture = Fixture::new().await?;
    let first = fixture.started().await?;
    fixture.finish(&first, done("pronto")).await?;
    let id = ItemId::random();
    let owner = Some(PersonId::owner());
    let card = Item {
        stage: Some(Stage::Todo),
        agent_id: Some(fixture.nina.clone()),
        ..item(&id, None, "Conferir")
    };
    let conversation_id = ConversationId::random();
    let start = Start {
        id: id.clone(),
        project_id: fixture.conversation.project_id.clone(),
        conversation_id: conversation_id.clone(),
        title: "Conferir".to_owned(),
        message: message("Conferir"),
    };
    fixture
        .store
        .change_items(owner.clone(), vec![id.clone()], author(), 5, move |_, _| {
            Ok(Some(card.clone()))
        })
        .await?;
    fixture.store.start_item(owner.clone(), start).await?;
    fixture.conversation.id = conversation_id;

    let nina = fixture.started().await?;
    let asked = fixture.asks(&nina, "Lia").await?;
    fixture.finish(&nina, done("pedi")).await?;
    let stage = fixture.store.item(owner.clone(), id.clone()).await?.stage;
    assert_eq!(stage, Some(Stage::Doing));

    let lia = fixture.started().await?;
    assert_eq!(lia.id, asked);
    fixture.finish(&lia, done("pronto")).await?;
    let stage = fixture.store.item(owner, id).await?.stage;
    assert_eq!(stage, Some(Stage::Done));
    Ok(())
}
