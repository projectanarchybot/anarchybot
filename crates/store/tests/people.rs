//! Invitations and the people they bring in.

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
        ends_at: 100,
    };
    store.add_invitation(invitation, [1; 32], 0).await?;
    let browser = |seen_at| Browser {
        id: BrowserId::random(),
        name: "Firefox".to_owned(),
        seen_at,
        person_id: PersonId::random(),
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
    assert_eq!(store.browser([2; 32], 0).await?, None);
    Ok(())
}
