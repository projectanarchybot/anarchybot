//! The other servers each person keeps.

use anarchy_store::{KeptServer, PersonId, Store, StoreError};
use anyhow::Result;

fn server(id: &str, name: &str) -> KeptServer {
    KeptServer {
        id: id.to_owned(),
        name: name.to_owned(),
        address: "https://shop.example.com".to_owned(),
    }
}

#[tokio::test]
async fn what_one_person_keeps_is_out_of_reach_of_another() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let store = Store::open(&folder.path().join("team.db"))?;
    let (owner, other) = (PersonId::owner(), PersonId::random());
    store
        .keep_server(owner.clone(), server("a", "Loja"), 1)
        .await?;

    assert_eq!(store.kept_servers(other.clone()).await?, []);
    let taken = store.keep_server(other.clone(), server("a", "Minha"), 2);
    assert!(matches!(taken.await, Err(StoreError::Refused(_))));
    let forgotten = store.forget_server(other.clone(), "a".to_owned());
    assert!(matches!(forgotten.await, Err(StoreError::NotFound(_))));

    store
        .keep_server(owner.clone(), server("a", "Armazém"), 3)
        .await?;
    assert_eq!(
        store.kept_servers(owner.clone()).await?,
        [server("a", "Armazém")]
    );
    store.forget_server(owner.clone(), "a".to_owned()).await?;
    assert_eq!(store.kept_servers(owner).await?, []);
    Ok(())
}

#[tokio::test]
async fn a_person_keeps_no_more_than_twenty() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let store = Store::open(&folder.path().join("team.db"))?;
    for number in 0..20 {
        let kept = server(&number.to_string(), "Loja");
        store.keep_server(PersonId::owner(), kept, number).await?;
    }
    let more = store.keep_server(PersonId::owner(), server("more", "Loja"), 20);
    assert!(matches!(more.await, Err(StoreError::Refused(_))));
    // One that is kept still changes, and everybody else has room of their own.
    store
        .keep_server(PersonId::owner(), server("0", "Armazém"), 21)
        .await?;
    store
        .keep_server(PersonId::random(), server("theirs", "Loja"), 22)
        .await?;
    Ok(())
}
