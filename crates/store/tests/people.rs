//! Invitations and the people they bring in.

use std::sync::Arc;

use anarchy_store::{Browser, BrowserId, Invitation, InvitationId, PersonId, Role, Store};
use anyhow::Result;

#[tokio::test]
async fn an_ended_invitation_lets_nobody_in() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let store = Store::open(&folder.path().join("team.db"))?;
    let invitation = Invitation {
        id: InvitationId::random(),
        label: "bia".to_owned(),
        role: Role::Member,
        conversation_id: None,
        ends_at: 100,
        places: 1,
        used: 0,
    };
    store.add_invitation(invitation, [1; 32], 0).await?;
    let browser = |seen_at| Browser {
        id: BrowserId::random(),
        name: "Firefox".to_owned(),
        seen_at,
        person_id: PersonId::random(),
        extension: false,
    };

    let late = store
        .accept_invitation([1; 32], "Bia".to_owned(), [2; 32], browser(100), 0)
        .await?;
    assert!(!late);
    assert!(store.people(100).await?.1.is_empty());
    assert!(store.person_names().await?.is_empty());

    let entered = browser(99);
    assert!(
        store
            .accept_invitation([1; 32], "Bia".to_owned(), [2; 32], entered.clone(), 0)
            .await?
    );
    // Once there is someone besides the owner, both can be told apart.
    assert_eq!(store.person_names().await?.len(), 2);
    let ended = store.remove_person(entered.person_id, 101).await?;
    assert_eq!(ended, [entered.id]);
    assert_eq!(store.browser([2; 32], 0, false).await?, None);
    Ok(())
}

#[tokio::test]
async fn a_link_for_several_stops_at_its_places_even_all_at_once() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let store = Arc::new(Store::open(&folder.path().join("team.db"))?);
    let invitation = Invitation {
        id: InvitationId::random(),
        label: String::new(),
        role: Role::Viewer,
        conversation_id: None,
        ends_at: 100,
        places: 5,
        used: 0,
    };
    store.add_invitation(invitation, [1; 32], 0).await?;

    let mut entering = tokio::task::JoinSet::new();
    for number in 0..20_u8 {
        let store = Arc::clone(&store);
        entering.spawn(async move {
            let browser = Browser {
                id: BrowserId::random(),
                name: "Firefox".to_owned(),
                seen_at: 50,
                person_id: PersonId::random(),
                extension: false,
            };
            let token = [number.saturating_add(2); 32];
            store
                .accept_invitation([1; 32], format!("Bia {number}"), token, browser, 0)
                .await
        });
    }
    let mut came_in = 0;
    while let Some(entered) = entering.join_next().await {
        came_in += u32::from(entered??);
    }

    assert_eq!(came_in, 5);
    let (people, invitations) = store.people(50).await?;
    assert_eq!(people.len(), 6, "the owner and the five");
    assert!(invitations.is_empty(), "a full link is gone");
    Ok(())
}
