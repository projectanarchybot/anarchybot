//! What a person wrote to a bot, as it is read to find what they ask again and again.

use anarchy_store::PersonId;

use super::*;

/// The turn that is next, answered.
async fn answer(fixture: &Fixture) -> Result<()> {
    let turn = fixture.started().await?;
    fixture.finish(&turn, done("feito")).await
}

/// What another wrote, or what was thrown away, would be offered to somebody as a button.
#[tokio::test]
async fn only_what_the_person_wrote_and_kept_is_read() -> Result<()> {
    let fixture = Fixture::new().await?;
    answer(&fixture).await?;
    fixture.send("oi", &fixture.nina).await?;
    answer(&fixture).await?;
    let id = fixture.conversation.id.clone();
    let owner = PersonId::owner();

    let last = fixture.store.last_said(id.clone(), owner.clone()).await?;
    let last = last.context("nothing said")?;
    assert_eq!((last.text.as_str(), &last.agent_id), ("oi", &fixture.nina));
    let other = PersonId::random();
    assert_eq!(
        fixture.store.last_said(id.clone(), other.clone()).await?,
        None
    );

    let read = async |agent: &AgentId, person: &PersonId| {
        let said = fixture
            .store
            .said_to(agent.clone(), person.clone(), 0, last.seq);
        anyhow::Ok(
            said.await?
                .into_iter()
                .map(|one| one.text)
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(read(&fixture.nina, &owner).await?, ["primeiro"]);
    assert!(read(&fixture.ivo, &owner).await?.is_empty());
    assert!(read(&fixture.nina, &other).await?.is_empty());

    fixture.store.remove_conversation(id, None, 100).await?;
    assert!(read(&fixture.nina, &owner).await?.is_empty());
    Ok(())
}
