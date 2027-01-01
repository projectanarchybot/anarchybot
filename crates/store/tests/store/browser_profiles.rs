//! Whose other address a bot goes out by.

use anarchy_store::{BrowserProfile, ProfileId};

use super::*;

/// One with `agent` in it.
fn browsing(owner: &PersonId, proxy: Option<&str>, agent: &AgentId) -> BrowserProfile {
    BrowserProfile {
        id: ProfileId::random(),
        name: "Shop".to_owned(),
        color: Color::Blue,
        owner: owner.clone(),
        private: false,
        proxy: proxy.map(str::to_owned),
        proxy_user: None,
        proxy_local: false,
        has_password: false,
        home: None,
        agent_ids: vec![agent.clone()],
    }
}

#[tokio::test]
async fn nobody_goes_out_by_the_address_another_person_chose() -> Result<()> {
    let way = "http://proxy.example:8080";
    let (owner, bia) = (PersonId::owner(), PersonId::random());
    let fixture = Fixture::new().await?;
    let Fixture {
        store, nina, ivo, ..
    } = &fixture;
    let used = |person: &PersonId, agent: &AgentId| {
        store.browser_profile_of(agent.clone(), Some(person.clone()))
    };

    let hers = browsing(&bia, Some(way), nina);
    store
        .put_browser_profile(bia.clone(), hers.clone(), None)
        .await?;
    assert_eq!(used(&bia, nina).await?.0.id, hers.id);
    assert!(used(&owner, nina).await?.0.id.is_first());

    // The one of the server's owner is everybody's, and nobody else takes a bot out of it,
    // changes it or removes it.
    let theirs = browsing(&owner, Some(way), ivo);
    store
        .put_browser_profile(owner.clone(), theirs.clone(), None)
        .await?;
    assert_eq!(used(&bia, ivo).await?.0.id, theirs.id);
    store
        .put_browser_profile(bia.clone(), browsing(&bia, None, ivo), None)
        .await?;
    assert_eq!(used(&owner, ivo).await?.0.id, theirs.id);
    let changed = store
        .put_browser_profile(bia.clone(), theirs.clone(), None)
        .await;
    assert!(changed.is_err());
    assert!(store.remove_browser_profile(bia, theirs.id).await.is_err());
    Ok(())
}
