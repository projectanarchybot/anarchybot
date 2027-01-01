//! The notices a person turns off and the folders they keep their bots in.

use anarchy_store::{About, ConversationFolder, FolderId, MutedKind, NoticeChoice, Persona};

use super::*;

const NOW: i64 = 1_000;

#[tokio::test]
async fn a_muted_bot_is_muted_until_its_time_for_that_person_alone() -> Result<()> {
    let fixture = Fixture::new().await?;
    let Fixture {
        store,
        nina,
        ivo,
        conversation,
        ..
    } = &fixture;
    let owner = PersonId::owner();
    let muted = |agent: &AgentId, at: i64| {
        store.is_muted(owner.clone(), Some(agent.clone()), None, true, at)
    };

    let off = Some(Some(NOW + 10));
    let (id, kind) = (nina.to_string(), MutedKind::Bot);
    assert!(store.mute(owner.clone(), kind, id.clone(), off).await?);
    assert!(muted(nina, NOW).await?);
    assert!(!muted(ivo, NOW).await?);
    // The end comes by itself, whether a page is open or not.
    assert!(!muted(nina, NOW + 10).await?);
    // What happens in a conversation with the bot alone is its too.
    let here = Some(conversation.id.clone());
    assert!(store.is_muted(owner.clone(), None, here, true, NOW).await?);
    let other = PersonId::random();
    let theirs = store.is_muted(other, Some(nina.clone()), None, true, NOW);
    assert!(!theirs.await?);

    let arrangement = store.arrangement(owner.clone()).await?;
    assert_eq!(arrangement.muted.len(), 1);
    assert_eq!(arrangement.muted[0].until, Some(NOW + 10));
    assert!(store.mute(owner.clone(), kind, id, None).await?);
    assert!(!muted(nina, NOW).await?);

    let (gone, for_good) = (nina.to_string(), Some(None));
    store
        .mute(owner.clone(), kind, gone.clone(), for_good)
        .await?;
    assert!(muted(nina, i64::MAX - 1).await?);
    store
        .remove_agent(nina.clone(), PersonId::owner(), NOW)
        .await?;
    assert!(store.arrangement(owner.clone()).await?.muted.is_empty());
    // One that is gone is not muted again.
    assert!(!store.mute(owner.clone(), kind, gone, for_good).await?);
    Ok(())
}

/// An exception that asks for everything must be kept, and must never count as the bot muted.
#[tokio::test]
async fn a_bot_told_of_in_full_is_an_exception_and_not_a_mute() -> Result<()> {
    let Fixture {
        ref store,
        ref nina,
        ..
    } = Fixture::new().await?;
    let owner = PersonId::owner();
    let choose =
        |about: About, kept| store.set_notice_choice(owner.clone(), nina.clone(), about, kept);
    let exceptions = || store.notice_choices(owner.clone(), NOW);
    let in_full = || store.told_in_full(owner.clone(), Some(nina.clone()), None, NOW);
    let of_nina = |about| NoticeChoice {
        agent_id: nina.clone(),
        about,
        until: None,
    };

    assert!(exceptions().await?.is_empty());
    assert!(!in_full().await?);

    assert!(choose(About::All, true).await?);
    assert_eq!(exceptions().await?, [of_nina(About::All)]);
    assert!(in_full().await?);
    let muted = store.is_muted(owner.clone(), Some(nina.clone()), None, false, NOW);
    assert!(!muted.await?);
    assert!(store.arrangement(owner.clone()).await?.muted.is_empty());

    assert!(choose(About::Nothing, true).await?);
    assert_eq!(exceptions().await?, [of_nina(About::Nothing)]);
    assert!(!in_full().await?);

    // Following the channels again leaves no exception.
    assert!(choose(About::All, false).await?);
    assert!(exceptions().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn what_waits_for_the_person_is_told_of_a_bot_that_tells_nothing_else() -> Result<()> {
    let Fixture {
        ref store,
        ref nina,
        ..
    } = Fixture::new().await?;
    let owner = PersonId::owner();
    let muted =
        |answered: bool| store.is_muted(owner.clone(), Some(nina.clone()), None, answered, NOW);
    let choose = |about: About| store.set_notice_choice(owner.clone(), nina.clone(), about, false);
    let chosen = || store.notice_choice(owner.clone(), nina.clone(), NOW);

    assert_eq!(chosen().await?, About::All);
    assert!(choose(About::Waiting).await?);
    assert_eq!(chosen().await?, About::Waiting);
    assert!(muted(true).await?);
    assert!(!muted(false).await?);
    // It is not shown as muted.
    assert!(store.arrangement(owner.clone()).await?.muted.is_empty());

    assert!(choose(About::Nothing).await?);
    assert_eq!(chosen().await?, About::Nothing);
    assert!(muted(false).await?);
    assert_eq!(store.arrangement(owner.clone()).await?.muted.len(), 1);

    assert!(choose(About::All).await?);
    assert!(!muted(true).await?);
    Ok(())
}

#[tokio::test]
async fn a_bot_is_kept_in_a_folder_until_one_of_them_goes() -> Result<()> {
    let Fixture {
        ref store,
        ref nina,
        ref ivo,
        ref conversation,
        folder: _kept,
    } = Fixture::new().await?;
    let owner = PersonId::owner();
    let folder = ConversationFolder {
        id: FolderId::random(),
        project_id: conversation.project_id.clone(),
        name: "Casa".to_owned(),
    };
    store.put_folder(folder.clone(), owner.clone()).await?;
    let shelve = |agent: &AgentId, folder: Option<&FolderId>| {
        store.shelve(owner.clone(), agent.clone(), folder.cloned())
    };

    // The main bot stays on top of the list, in no folder.
    let persona = Persona::default();
    store
        .set_persona(owner.clone(), Some(ivo.clone()), persona)
        .await?;
    assert!(!shelve(ivo, Some(&folder.id)).await?);
    assert!(shelve(nina, Some(&folder.id)).await?);
    assert!(!shelve(nina, Some(&folder.id)).await?);
    assert!(!shelve(nina, Some(&FolderId::random())).await?);
    let kept = store.arrangement(owner.clone()).await?.shelved;
    assert_eq!(kept.len(), 1);
    assert_eq!((&kept[0].id, &kept[0].folder), (nina, &folder.id));

    store.remove_folder(folder.id.clone()).await?;
    assert!(store.arrangement(owner.clone()).await?.shelved.is_empty());
    store.put_folder(folder.clone(), owner.clone()).await?;
    shelve(nina, Some(&folder.id)).await?;
    store
        .remove_agent(nina.clone(), PersonId::owner(), NOW)
        .await?;
    assert!(store.arrangement(owner.clone()).await?.shelved.is_empty());
    Ok(())
}

#[tokio::test]
async fn what_another_keeps_to_themselves_is_not_muted() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let (owner, bia, hers) = (PersonId::owner(), PersonId::random(), AgentId::random());
    store
        .create_agent(hers.clone(), profile("Dora"), Some(bia.clone()), NOW)
        .await?;
    let mute = |person: &PersonId| {
        store.mute(person.clone(), MutedKind::Bot, hers.to_string(), Some(None))
    };

    // It answers as one that is gone.
    assert!(!mute(&owner).await?);
    assert!(mute(&bia).await?);
    Ok(())
}

/// Catches a mute of the routines alone that silences everything, or nothing.
#[tokio::test]
async fn a_bot_muted_for_its_routines_alone_still_tells_the_rest() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, nina) = (&fixture.store, &fixture.nina);
    let owner = PersonId::owner();
    let all = || store.is_muted(owner.clone(), Some(nina.clone()), None, true, NOW);
    let routines = || store.is_routine_muted(owner.clone(), None, Some(nina.clone()), None, NOW);

    let (kind, id) = (MutedKind::Bot, nina.to_string());
    assert!(
        store
            .mute_routines(owner.clone(), kind, id.clone(), None)
            .await?
    );
    assert!(routines().await?);
    assert!(!all().await?);

    // Muted whole afterwards, it is no longer of the routines alone.
    assert!(store.mute(owner.clone(), kind, id, Some(None)).await?);
    assert!(all().await?);
    assert!(!routines().await?);
    Ok(())
}
