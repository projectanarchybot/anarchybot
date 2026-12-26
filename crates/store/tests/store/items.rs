//! The things of the assistant: whose they are, and their history.

use anarchy_store::{
    AttachmentKind, Author, ConversationId, Document, Item, ItemFilter, ItemId, PersonId, Priority,
    Sight, Store, StoreError, Undo,
};
use anyhow::{Context, Result, ensure};
use serde_json::Map;
use tempfile::TempDir;

const AT: i64 = 1_800_000_000_000;

struct Things {
    store: Store,
    _folder: TempDir,
    ana: PersonId,
    bia: PersonId,
}

fn things() -> Result<Things> {
    let folder = tempfile::tempdir()?;
    Ok(Things {
        store: Store::open(&folder.path().join("test.db"))?,
        _folder: folder,
        ana: PersonId::owner(),
        bia: PersonId::random(),
    })
}

pub(super) fn item(id: &ItemId, owner: Option<&PersonId>, title: &str) -> Item {
    Item {
        id: id.clone(),
        kind: "task".to_owned(),
        owner: owner.cloned(),
        list: String::new(),
        title: title.to_owned(),
        text: String::new(),
        data: Map::new(),
        day: None,
        due_at: None,
        zone: "UTC".to_owned(),
        repeat: None,
        remind_at: None,
        insist: false,
        ring: None,
        done_at: None,
        version: 0,
        made_by: "Nina".to_owned(),
        conversation_id: None,
        created_at: AT,
        changed_at: AT,
        stage: None,
        agent_id: None,
        position: None,
        progress: None,
        reason: None,
        priority: Priority::default(),
        parent: None,
        waits_for: None,
        proposed: false,
        paused: false,
    }
}

pub(super) fn author() -> Author {
    Author {
        by: "Nina".to_owned(),
        conversation_id: None,
    }
}

impl Things {
    /// Puts in place of one thing what `change` makes of it.
    async fn change(
        &self,
        sight: Sight,
        id: &ItemId,
        change: impl Fn(Option<Item>) -> Option<Item> + Send + 'static,
    ) -> Result<(), StoreError> {
        self.store
            .change_items(sight, vec![id.clone()], author(), AT, move |_, before| {
                Ok(change(before))
            })
            .await?;
        Ok(())
    }

    async fn add(&self, owner: Option<&PersonId>, title: &str) -> Result<ItemId> {
        let id = ItemId::random();
        let new = item(&id, owner, title);
        let sight = Some(owner.cloned().unwrap_or_else(PersonId::owner));
        self.change(sight, &id, move |_| Some(new.clone())).await?;
        Ok(id)
    }

    async fn rename(&self, sight: Sight, id: &ItemId, title: &'static str) -> Result<()> {
        self.change(sight, id, move |before| {
            before.map(|item| Item {
                title: title.to_owned(),
                ..item
            })
        })
        .await?;
        Ok(())
    }

    async fn titles(&self, sight: Sight, text: Option<&str>) -> Result<Vec<String>> {
        let filter = ItemFilter {
            text: text.map(str::to_owned),
            limit: 100,
            ..ItemFilter::default()
        };
        let found = self.store.items(sight, filter).await?;
        Ok(found.into_iter().map(|item| item.title).collect())
    }
}

fn missing<T: std::fmt::Debug>(result: Result<T, StoreError>) -> Result<()> {
    ensure!(
        matches!(result, Err(StoreError::NotFound("item"))),
        "{result:?}"
    );
    Ok(())
}

#[tokio::test]
async fn what_is_of_another_person_never_comes_out() -> Result<()> {
    let things = things()?;
    let (ana, bia) = (things.ana.clone(), things.bia.clone());
    let secret = things.add(Some(&ana), "presente surpresa").await?;
    things.add(None, "leite da casa").await?;

    for sight in [Some(bia.clone()), None] {
        assert_eq!(things.titles(sight.clone(), None).await?, ["leite da casa"]);
        let found = things.titles(sight.clone(), Some("surpresa")).await?;
        assert_eq!(found, Vec::<String>::new());
        missing(things.store.item(sight.clone(), secret.clone()).await)?;
        missing(
            things
                .store
                .item_history(sight.clone(), secret.clone())
                .await,
        )?;
        missing(things.change(sight.clone(), &secret, |before| before).await)?;
        missing(things.change(sight.clone(), &secret, |_| None).await)?;
        let what = Undo::Item(secret.clone());
        missing(things.store.undo_items(sight, what, |_| {}).await)?;
    }
    assert_eq!(things.titles(Some(ana), None).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn each_change_can_be_taken_back() -> Result<()> {
    let things = things()?;
    let ana = Some(things.ana.clone());
    let id = things.add(Some(&things.ana), "um").await?;
    things.rename(ana.clone(), &id, "dois").await?;
    things
        .change(ana.clone(), &id, |before| {
            before.map(|item| Item {
                done_at: Some(AT),
                ..item
            })
        })
        .await?;
    things.change(ana.clone(), &id, |_| None).await?;
    assert_eq!(things.titles(ana.clone(), None).await?.len(), 0);

    let undo = || {
        things
            .store
            .undo_items(ana.clone(), Undo::Item(id.clone()), |_| {})
    };
    let read = || things.store.item(ana.clone(), id.clone());
    // The removal, the mark, the name and the making.
    undo().await?;
    assert!(read().await?.done_at.is_some());
    undo().await?;
    assert_eq!(read().await?.done_at, None);
    undo().await?;
    assert_eq!(read().await?.title, "um");
    undo().await?;
    missing(read().await)?;
    missing(undo().await)?;
    Ok(())
}

#[tokio::test]
async fn a_conversation_is_undone_but_not_what_changed_since() -> Result<()> {
    let things = things()?;
    let ana = Some(things.ana.clone());
    let kept = things.add(Some(&things.ana), "antes").await?;
    let conversation = ConversationId::random();
    let from = Author {
        by: "Nina".to_owned(),
        conversation_id: Some(conversation.clone()),
    };
    let new = ItemId::random();
    let made = item(&new, Some(&things.ana), "novo");
    things
        .store
        .change_items(
            ana.clone(),
            vec![new.clone(), kept.clone()],
            from,
            AT,
            move |index, before| {
                Ok(match index {
                    0 => Some(made.clone()),
                    _ => before.map(|item| Item {
                        title: "da conversa".to_owned(),
                        ..item
                    }),
                })
            },
        )
        .await?;
    things.rename(ana.clone(), &kept, "depois").await?;

    let what = Undo::Conversation(conversation);
    let undone = things.store.undo_items(ana.clone(), what, |_| {}).await?;

    assert_eq!(undone.restored.first().context("nothing")?, &new);
    assert_eq!((undone.restored.len(), undone.left), (1, 1));
    assert_eq!(things.titles(ana, None).await?, ["depois"]);
    Ok(())
}

#[tokio::test]
async fn only_what_was_done_since_a_moment_is_found() -> Result<()> {
    let things = things()?;
    let before = things.add(None, "antes").await?;
    let after = things.add(None, "depois").await?;
    for (id, done_at) in [(&before, AT - 1), (&after, AT)] {
        things
            .change(Some(PersonId::owner()), id, move |item| {
                item.map(|item| Item {
                    done_at: Some(done_at),
                    ..item
                })
            })
            .await?;
    }

    let filter = ItemFilter {
        done_since: Some(AT),
        limit: 10,
        ..ItemFilter::default()
    };
    let found = things.store.items(Some(PersonId::owner()), filter).await?;

    assert_eq!(
        found.iter().map(|item| &item.title).collect::<Vec<_>>(),
        ["depois"]
    );
    Ok(())
}

#[tokio::test]
async fn a_removed_document_keeps_its_file_while_the_removal_can_be_undone() -> Result<()> {
    let things = things()?;
    let ana = Some(things.ana.clone());
    let paper = |id: &ItemId| Document {
        item_id: id.clone(),
        name: "papel.pdf".to_owned(),
        extension: "pdf".to_owned(),
        kind: AttachmentKind::Other,
        bytes: 8,
    };
    let store = &things.store;

    let back = things.add(Some(&things.ana), "carro").await?;
    store.keep_document(paper(&back), String::new(), AT).await?;
    things.change(ana.clone(), &back, |_| None).await?;
    assert_eq!(store.documents(ana.clone()).await?, []);
    assert_eq!(store.documents_gone().await?, []);
    store
        .undo_items(ana.clone(), Undo::Item(back.clone()), |_| {})
        .await?;
    assert_eq!(
        store.document(ana.clone(), back.clone()).await?,
        paper(&back)
    );

    // Undoing the making leaves nothing to bring back.
    let made = things.add(Some(&things.ana), "multa").await?;
    store.keep_document(paper(&made), String::new(), AT).await?;
    store
        .undo_items(ana.clone(), Undo::Item(made.clone()), |_| {})
        .await?;
    assert_eq!(
        store.documents_gone().await?,
        [(made.clone(), "pdf".to_owned())]
    );
    store.documents_deleted(vec![made]);

    // A removal too old to be undone: any later change lets the file go.
    things.change(ana.clone(), &back, |_| None).await?;
    let later = AT + 91 * 24 * 60 * 60 * 1000;
    let next = ItemId::random();
    let new = item(&next, Some(&things.ana), "depois");
    store
        .change_items(ana.clone(), vec![next], author(), later, move |_, _| {
            Ok(Some(new.clone()))
        })
        .await?;
    assert_eq!(store.documents_gone().await?, [(back, "pdf".to_owned())]);
    Ok(())
}
