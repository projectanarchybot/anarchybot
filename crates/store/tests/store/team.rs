//! Who has the place in a conversation while agents ask one another.

use anarchy_store::{Autonomy, Ceiling, Handing, Tools, TurnId};

use super::*;

impl Fixture {
    /// `from` asks a new agent for something.
    async fn asks(&self, from: &StartedTurn, name: &str) -> Result<TurnId> {
        let to = AgentId::random();
        self.store
            .create_agent(to.clone(), profile(name), 3)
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
                },
                at: 16,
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
