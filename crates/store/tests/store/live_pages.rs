//! The pages: who reaches them, changes of one block, versions and the link to look.

use anarchy_store::{
    Body, CheckLine, LinkRow, LivePage, LivePageChange, LivePageId, NewLivePage, PersonId,
};

use super::*;

/// Far in the future, for a link that is good.
const LATER: i64 = 1_000;

fn text(said: &str) -> Body {
    Body::Text {
        title: None,
        text: said.to_owned(),
    }
}

fn said(page: &LivePage) -> Vec<&str> {
    page.blocks
        .iter()
        .filter_map(|block| match &block.body {
            Body::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

async fn made(fixture: &Fixture, kept: bool, blocks: Vec<Body>) -> Result<LivePage> {
    let new = NewLivePage {
        id: LivePageId::random(),
        owner: PersonId::owner(),
        agent_id: fixture.nina.clone(),
        conversation_id: fixture.conversation.id.clone(),
        title: "Viagem".to_owned(),
        icon: Some("plane".to_owned()),
        blocks,
        kept,
        at: 10,
    };
    Ok(fixture.store.new_live_page(new).await?)
}

async fn change(fixture: &Fixture, page: &LivePage, change: LivePageChange) -> Result<LivePage> {
    let (owner, id) = (PersonId::owner(), page.id.clone());
    Ok(fixture
        .store
        .change_live_page(owner, id, change, 20)
        .await?)
}

fn block(id: u32, said: &str) -> LivePageChange {
    LivePageChange::Block {
        id: Some(id),
        to: Some(text(said)),
    }
}

#[tokio::test]
async fn two_changes_at_once_are_both_kept_and_the_one_before_comes_back() -> Result<()> {
    let fixture = Fixture::new().await?;
    let page = made(&fixture, true, vec![text("a"), text("b")]).await?;

    let (first, second) = tokio::join!(
        change(&fixture, &page, block(1, "A")),
        change(&fixture, &page, block(2, "B")),
    );
    first?;
    second?;
    let owner = Some(PersonId::owner());
    let now = fixture.store.live_page(owner, page.id.clone()).await?;
    assert_eq!((said(&now), now.version), (vec!["A", "B"], 3));

    let before = change(&fixture, &now, LivePageChange::Before).await?;
    assert_eq!(said(&before).len(), 2);
    assert_ne!(said(&before), said(&now));
    assert_eq!(before.version, 4);
    Ok(())
}

#[tokio::test]
async fn blocks_are_added_and_taken_out_and_only_so_many_versions_stay() -> Result<()> {
    let fixture = Fixture::new().await?;
    let mut page = made(&fixture, true, vec![text("0")]).await?;
    let add = LivePageChange::Block {
        id: None,
        to: Some(text("x")),
    };
    page = change(&fixture, &page, add).await?;
    assert_eq!(said(&page), ["0", "x"]);
    let take = LivePageChange::Block {
        id: Some(1),
        to: None,
    };
    page = change(&fixture, &page, take).await?;
    assert_eq!(said(&page), ["x"]);
    let none = LivePageChange::Block {
        id: Some(2),
        to: None,
    };
    assert!(
        change(&fixture, &page, none).await.is_err(),
        "no block left"
    );
    for number in 0..60 {
        page = change(&fixture, &page, block(2, &number.to_string())).await?;
    }
    assert_eq!(page.version, 63);
    assert_eq!(said(&page), ["59"]);
    let back = change(&fixture, &page, LivePageChange::Before).await?;
    assert_eq!(said(&back), ["58"]);
    Ok(())
}

#[tokio::test]
async fn a_page_is_of_its_owner_until_shared() -> Result<()> {
    let fixture = Fixture::new().await?;
    let page = made(&fixture, true, vec![text("a")]).await?;
    let (store, id) = (&fixture.store, page.id.clone());
    let other: PersonId = "ana".parse()?;

    let reached = store.live_page(Some(other.clone()), id.clone()).await;
    assert!(matches!(reached, Err(StoreError::NotFound(_))));
    assert!(store.live_pages(Some(other.clone())).await?.is_empty());
    let shared = store.share_live_page(PersonId::owner(), id.clone(), true);
    shared.await?;
    assert_eq!(store.live_pages(Some(other.clone())).await?.len(), 1);
    let changed = store.change_live_page(other.clone(), id.clone(), block(1, "b"), 20);
    assert!(matches!(changed.await, Err(StoreError::Refused(_))));
    assert!(store.remove_live_page(other, id.clone()).await.is_err());
    store.remove_live_page(PersonId::owner(), id).await?;
    assert!(store.live_pages(None).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn what_was_shown_is_ticked_then_kept_and_goes_with_its_conversation() -> Result<()> {
    let fixture = Fixture::new().await?;
    let list = Body::Checklist {
        title: Some("Compras".to_owned()),
        items: vec![CheckLine {
            text: "Leite".to_owned(),
            done: false,
        }],
    };
    let shown = made(&fixture, false, vec![list.clone()]).await?;
    let passing = made(&fixture, false, vec![list]).await?;
    assert!(
        fixture
            .store
            .live_pages(Some(PersonId::owner()))
            .await?
            .is_empty()
    );

    let tick = LivePageChange::Tick {
        block: 1,
        item: 0,
        done: true,
    };
    let other: PersonId = "ana".parse()?;
    let store = &fixture.store;
    let ticked = store
        .change_live_page(other, shown.id.clone(), tick, 20)
        .await?;
    assert_eq!(ticked.version, 1, "a touch makes no version");
    assert!(matches!(&ticked.blocks[0].body, Body::Checklist { items, .. } if items[0].done));

    let kept = store
        .keep_live_page(PersonId::owner(), shown.id.clone(), 30)
        .await?;
    assert_eq!((kept.kept, kept.title.as_str()), (true, "Compras"));
    let conversation = fixture.conversation.id.clone();
    store.remove_conversation(conversation, None, 40).await?;
    let owner = Some(PersonId::owner());
    assert!(store.live_page(owner.clone(), passing.id).await.is_err());
    assert!(store.live_page(owner, shown.id).await.is_ok());
    Ok(())
}

#[tokio::test]
async fn a_link_opens_until_its_date_and_until_turned_off() -> Result<()> {
    let fixture = Fixture::new().await?;
    let page = made(&fixture, true, vec![text("a")]).await?;
    let (store, owner) = (&fixture.store, PersonId::owner());
    let link = LinkRow {
        token: "hash".to_owned(),
        salt: String::new(),
        password: None,
        until: LATER,
        copy: "{}".to_owned(),
    };
    store.put_link(owner.clone(), page.id.clone(), link).await?;

    assert!(
        store
            .opened_link("hash".to_owned(), LATER - 1)
            .await
            .is_ok()
    );
    assert!(store.opened_link("hash".to_owned(), LATER).await.is_err());
    assert!(store.opened_link("other".to_owned(), 0).await.is_err());
    let changed = Some(("salt".to_owned(), Some("password".to_owned())));
    store
        .change_link(owner.clone(), page.id.clone(), LATER * 2, changed)
        .await?;
    let opened = store.opened_link("hash".to_owned(), LATER).await?;
    assert_eq!(opened.password.as_deref(), Some("password"));
    let state = store
        .live_page(Some(owner.clone()), page.id.clone())
        .await?;
    assert!(state.link.is_some_and(|link| link.password));
    store.remove_link(owner, page.id).await?;
    assert!(store.opened_link("hash".to_owned(), 0).await.is_err());
    Ok(())
}
