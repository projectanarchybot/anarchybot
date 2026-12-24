//! The ceilings of a card and the words a person hides.

use anarchy_store::{
    ApprovalId, CardKept, Ceilings, PastCeiling, PersonId, Sealed, Store, StoreError,
};
use anyhow::Result;

fn card() -> (CardKept, Sealed) {
    let kept = CardKept {
        holder: "Ana Lima".to_owned(),
        expiry: "08/29".to_owned(),
        tail: "4021".to_owned(),
        ceilings: Ceilings::default(),
    };
    let sealed = Sealed {
        nonce: vec![1],
        value: vec![2],
        tail: "4021".to_owned(),
    };
    (kept, sealed)
}

#[tokio::test]
async fn two_purchases_at_once_never_pass_a_ceiling_together() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let store = Store::open(&folder.path().join("team.db"))?;
    let owner = PersonId::owner();
    store.set_card(owner.clone(), Some(card())).await?;
    let ceilings = Ceilings {
        day_limit: Some(1_000),
        ..Ceilings::default()
    };
    store
        .set_card_ceilings(owner.clone(), ceilings.clone())
        .await?;
    // A card written again keeps them.
    store.set_card(owner.clone(), Some(card())).await?;

    let day = "2026-12-24".to_owned();
    let (first, second) = (ApprovalId::random(), ApprovalId::random());
    let count =
        |id: &ApprovalId| store.count_payment(owner.clone(), id.clone(), day.clone(), Some(600));
    let (one, other) = tokio::join!(count(&first), count(&second));

    let (one, other) = (one?, other?);
    assert_ne!(one.is_some(), other.is_some());
    assert_eq!(one.or(other), Some(PastCeiling::Day(1_000)));
    let spent = store.card_ceilings(owner.clone(), day.clone()).await?;
    assert_eq!(spent, Some((ceilings, 600)));

    // What failed is given back, and a request is never counted twice.
    let passed = if one.is_none() { first } else { second };
    let again = store.count_payment(owner.clone(), passed.clone(), day.clone(), Some(100));
    assert!(matches!(again.await, Err(StoreError::Changed)));
    store.uncount_payment(passed).await?;
    let left = store.card_ceilings(owner, day).await?;
    assert_eq!(left.map(|(_, spent)| spent), Some(0));
    Ok(())
}

#[tokio::test]
async fn hidden_words_are_kept_for_who_hid_them_and_hide_for_everybody() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let database = folder.path().join("team.db");
    let (owner, other) = (PersonId::owner(), PersonId::random());
    let store = Store::open(&database)?;
    let hide =
        |who: &PersonId, word: &str| store.set_hidden_word(who.clone(), word.to_owned(), true, 1);
    hide(&owner, "abacaxi").await?;
    hide(&other, "goiaba").await?;

    assert_eq!(store.hidden_words(owner.clone()).await?, ["abacaxi"]);
    assert_eq!(store.mask().apply("Abacaxi e goiaba"), "•••• e ••••");

    // As it was after a restart, and the word shown again once taken off the list.
    drop(store);
    let store = Store::open(&database)?;
    assert_eq!(store.mask().apply("abacaxi"), "••••");
    store
        .set_hidden_word(owner, "abacaxi".to_owned(), false, 2)
        .await?;
    assert_eq!(store.mask().apply("abacaxi e goiaba"), "abacaxi e ••••");
    Ok(())
}
