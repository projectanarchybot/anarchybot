//! Going back to a moment gives nobody what they may not see or use today.

use std::path::{Path, PathBuf};

use anarchy_store::{
    Audience, Browser, BrowserId, Invitation, InvitationId, Item, ItemFilter, ItemId, May, Named,
    NamedRole, Role, RoleId, Share, UsesBot, backups, go_back, go_back_to,
};
use anyhow::ensure;

use super::{items, *};

/// Another person of the house, in by a link.
pub(super) async fn joined(store: &Store, name: &str) -> Result<PersonId> {
    let invitation = Invitation {
        id: InvitationId::random(),
        label: name.to_owned(),
        role: Role::Member,
        ends_at: i64::MAX,
        places: 1,
        used: 0,
        conversation_id: None,
    };
    store.add_invitation(invitation, [1; 32], 1).await?;
    let person = PersonId::random();
    let browser = Browser {
        id: BrowserId::random(),
        name: "browser".to_owned(),
        seen_at: 1,
        person_id: person.clone(),
        extension: false,
        anywhere: false,
    };
    let entered = store.accept_invitation([1; 32], name.to_owned(), [2; 32], browser, 0);
    ensure!(entered.await?, "did not get in");
    Ok(person)
}

/// Copies the database of a fixture at 1000, and says where it, its files and its copies are.
pub(super) async fn backed_up(store: &Store, folder: &Path) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let (database, files) = (folder.join("test.db"), folder.join("files"));
    let copies = folder.join("backups");
    store.back_up(copies.clone(), files.clone(), 1_000).await?;
    Ok((database, files, copies))
}

async fn listed(store: &Store, person: &PersonId) -> Result<usize> {
    let filter = ItemFilter {
        limit: 10,
        ..ItemFilter::default()
    };
    Ok(store.items(Some(person.clone()), filter).await?.len())
}

#[tokio::test]
async fn who_was_taken_from_a_bot_or_a_list_stays_without_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let Fixture {
        store,
        folder,
        nina,
        ivo,
        ..
    } = fixture;
    let owner = PersonId::owner();
    let bia = joined(&store, "Bia").await?;
    let chosen = vec![UsesBot {
        id: bia.clone(),
        changes: true,
    }];
    store
        .set_bot_users(nina.clone(), owner.clone(), Audience::Chosen, chosen)
        .await?;
    store
        .set_share(bia.clone(), Share::Shopping, true, 1)
        .await?;
    let id = ItemId::random();
    let milk = Item {
        kind: "entry".to_owned(),
        ..items::item(&id, None, "Leite")
    };
    store
        .change_items(
            Some(bia.clone()),
            vec![id],
            items::author(),
            1,
            move |_, _| Ok(Some(milk.clone())),
        )
        .await?;
    assert_eq!(listed(&store, &owner).await?, 1);
    let secret = AgentId::random();
    store
        .create_agent(secret.clone(), profile("Segredo"), Some(bia.clone()), 1)
        .await?;
    let (database, files, copies) = backed_up(&store, folder.path()).await?;

    // Since then: taken from Nina, held to a role that uses no bot, and the list hers alone.
    store
        .set_bot_users(nina.clone(), owner.clone(), Audience::Chosen, Vec::new())
        .await?;
    let role = NamedRole {
        id: RoleId::random(),
        name: "Filhos".to_owned(),
        role: Role::Member,
        answers: false,
        bots: Some(Vec::new()),
    };
    store.put_named_role(role.clone(), 2).await?;
    store
        .set_role(bia.clone(), Role::Member, Some(role.id))
        .await?;
    store
        .set_share(bia.clone(), Share::Shopping, false, 2)
        .await?;
    store.remove_agent(secret, PersonId::owner(), 2).await?;
    let points = store.restore_points().await?;
    assert!(points.iter().all(|point| point.name != "Segredo"));
    store.close();
    go_back(&database, &files, &copies, i64::MAX, 2_000)?;
    let store = Store::open(&database)?;

    let may = store
        .may(bia.clone(), vec![Named::Agent(nina), Named::Agent(ivo)])
        .await?;
    assert_eq!(may, [May::Nothing, May::Nothing]);
    assert_eq!(store.shares(bia.clone()).await?, []);
    assert_eq!(listed(&store, &owner).await?, 0);
    assert_eq!(listed(&store, &bia).await?, 1);
    Ok(())
}

#[tokio::test]
async fn a_brought_copy_begins_a_server_where_nothing_was_said() -> Result<()> {
    let old = Fixture::new().await?;
    let bia = joined(&old.store, "Bia").await?;
    let folder = old.folder.path();
    let kept = folder.join("backups");
    old.store
        .back_up(kept.clone(), folder.join("files"), 1_000)
        .await?;
    let copy = backups(&kept)?.pop().context("no copy")?;
    let new = tempfile::tempdir()?;
    let (database, files) = (new.path().join("test.db"), new.path().join("files"));
    let copies = new.path().join("backups");
    Store::open(&database)?.close();

    go_back_to(&database, &files, &copies, &copy.path, 2_000)?;

    let store = Store::open(&database)?;
    let (people, _) = store.people(3_000).await?;
    ensure!(people.iter().any(|person| person.id == bia));
    let before = backups(&copies)?;
    ensure!(before.len() == 1 && before[0].before, "{before:?}");
    Ok(())
}
