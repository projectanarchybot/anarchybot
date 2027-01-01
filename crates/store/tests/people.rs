//! Invitations and the people they bring in.

use std::sync::Arc;

use anarchy_store::{
    Browser, BrowserId, Chat, Face, InitialColor, Invitation, InvitationId, Language, MailRule,
    MailRuleId, Me, NoticeWay, PersonId, PhotoChange, Role, Store, backups,
};
use anyhow::{Context as _, Result};
use tempfile::TempDir;

/// A link for one member, good until 100.
async fn invited(store: &Store) -> Result<()> {
    let invitation = Invitation {
        id: InvitationId::random(),
        label: "bia".to_owned(),
        role: Role::Member,
        conversation_id: None,
        ends_at: 100,
        places: 1,
        used: 0,
    };
    Ok(store.add_invitation(invitation, [1; 32], 0).await?)
}

/// A new store, with that link in it, and the folder that holds it.
async fn invited_store() -> Result<(TempDir, Store)> {
    let folder = tempfile::tempdir()?;
    let store = Store::open(&folder.path().join("team.db"))?;
    invited(&store).await?;
    Ok((folder, store))
}

fn browser(seen_at: i64) -> Browser {
    Browser {
        id: BrowserId::random(),
        name: "Firefox".to_owned(),
        seen_at,
        person_id: PersonId::random(),
        extension: false,
        anywhere: false,
    }
}

#[tokio::test]
async fn an_ended_invitation_lets_nobody_in() -> Result<()> {
    let (_folder, store) = invited_store().await?;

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
            let token = [number.saturating_add(2); 32];
            store
                .accept_invitation([1; 32], format!("Bia {number}"), token, browser(50), 0)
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

#[tokio::test]
async fn a_photo_goes_in_the_copy_and_leaves_with_the_person() -> Result<()> {
    let (folder, store) = invited_store().await?;
    let entering = browser(1);
    let bia = entering.person_id.clone();
    store
        .accept_invitation([1; 32], "Bia".to_owned(), [2; 32], entering, 0)
        .await?;
    let me = |photo| Me {
        name: "Bia".to_owned(),
        calls_me: "Bibi".to_owned(),
        color: Some(InitialColor::Green),
        photo,
        hides_reading: None,
    };
    let photo = vec![1, 2, 3];
    store
        .set_me(bia.clone(), me(PhotoChange::New(photo.clone())), 7)
        .await?;
    // Another photo is another address, even in the same moment.
    store
        .set_me(bia.clone(), me(PhotoChange::New(photo.clone())), 7)
        .await?;
    let face = |faces: Vec<Face>| faces.into_iter().find(|one| one.id == bia);
    let kept = face(store.faces().await?).context("Bia has no face")?;
    assert_eq!(kept.photo, Some(8));
    assert_eq!(kept.color, Some(InitialColor::Green));
    assert_eq!(store.person_photo(bia.clone(), 7).await?, None);
    assert_eq!(store.persona(bia.clone()).await?.calls_me, "Bibi");
    store.set_me(bia.clone(), me(PhotoChange::Same), 9).await?;
    assert_eq!(
        store.person_photo(bia.clone(), 8).await?,
        Some(photo.clone())
    );

    let copies = folder.path().join("backups");
    store
        .back_up(copies.clone(), folder.path().join("files"), 10)
        .await?;
    let copy = backups(&copies)?.pop().context("no copy")?;
    let restored = Store::open(&copy.path)?;
    assert_eq!(restored.person_photo(bia.clone(), 8).await?, Some(photo));

    store.remove_person(bia.clone(), 11).await?;
    assert_eq!(face(store.faces().await?), None);
    assert_eq!(store.person_photo(bia, 8).await?, None);
    Ok(())
}

#[tokio::test]
async fn who_leaves_takes_their_rules_of_the_mail_and_who_was_told_when_they_are_free() -> Result<()>
{
    let (_folder, store) = invited_store().await?;
    let entered = browser(99);
    store
        .accept_invitation([1; 32], "Bia".to_owned(), [2; 32], entered.clone(), 0)
        .await?;
    let bia = entered.person_id;
    let names = store.person_names().await?;
    let owner = names.into_iter().find(|one| one.id != bia);
    let owner = owner.context("there is no owner")?.id;

    let rule = MailRule {
        id: MailRuleId::random(),
        person_id: bia.clone(),
        sender: "loja@exemplo.com".to_owned(),
        word: String::new(),
        folder: "Compras".to_owned(),
        created_at: 1,
    };
    store.add_mail_rule(rule.clone(), 5).await?;
    store
        .set_free_busy(bia.clone(), owner.clone(), true)
        .await?;
    store
        .set_free_busy(owner.clone(), bia.clone(), true)
        .await?;
    assert_eq!(store.mail_rules(bia.clone()).await?, [rule]);
    let viewers = store.free_busy_viewers(bia.clone()).await?;
    assert_eq!(viewers, std::slice::from_ref(&owner));

    store.remove_person(bia.clone(), 101).await?;
    assert!(store.mail_rules(bia.clone()).await?.is_empty());
    assert!(store.free_busy_viewers(bia).await?.is_empty());
    assert!(store.free_busy_viewers(owner).await?.is_empty());
    Ok(())
}

// Catches a number that moves a chat from the person it is tied to to whoever tapped it later.
#[tokio::test]
async fn a_chat_of_one_person_is_not_taken_by_another() -> Result<()> {
    let (_folder, store) = invited_store().await?;
    let entered = browser(99);
    let joined = store.accept_invitation([1; 32], "Bia".to_owned(), [2; 32], entered.clone(), 0);
    assert!(joined.await?);
    let chat = |person: &PersonId, chat: &str| Chat {
        way: NoticeWay::Slack,
        person: person.clone(),
        chat: chat.to_owned(),
        user: "U1".to_owned(),
        language: Language::Pt,
        fresh: false,
        heard_at: 0,
    };
    let owner = PersonId::owner();
    assert!(store.tie_free_chat(chat(&owner, "D1")).await?);

    // The same chat, and the same user in another.
    for other in ["D1", "D2"] {
        let taken = store.tie_free_chat(chat(&entered.person_id, other)).await?;
        assert!(!taken, "{other}");
    }
    let kept = store
        .chat_of_user(NoticeWay::Slack, "U1".to_owned())
        .await?;
    assert_eq!(kept.context("untied")?.person, owner);
    // Their own chat they may tie again.
    assert!(store.tie_free_chat(chat(&owner, "D3")).await?);
    Ok(())
}
