//! The certificates people keep: whose they are, which bots may ask for them, and what the person
//! is told of their end.

use anarchy_store::{Certificate, CertificateId, PersonId, Sealed};
use anyhow::{Result, ensure};

use super::Fixture;

const DAY: i64 = 24 * 60 * 60 * 1000;

impl Fixture {
    async fn keeping(&self, until: i64) -> Result<CertificateId> {
        let id = CertificateId::random();
        let certificate = Certificate {
            id: id.clone(),
            name: "MARINA EXEMPLO".to_owned(),
            holder: "person".to_owned(),
            number: "***.000.000-**".to_owned(),
            until,
            agent_ids: vec![self.nina.clone()],
            used: None,
        };
        let sealed = Sealed {
            nonce: vec![1],
            value: vec![2],
            tail: String::new(),
        };
        self.store
            .put_certificate(PersonId::owner(), certificate, Some(sealed), 1)
            .await?;
        Ok(id)
    }
}

#[tokio::test]
async fn only_its_person_sees_it_and_only_the_bots_named_may_ask() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.keeping(100 * DAY).await?;
    let (owner, other): (_, PersonId) = (PersonId::owner(), "other".parse()?);
    let store = &fixture.store;
    ensure!(store.certificates(other.clone()).await?.is_empty());
    let asked = |person: PersonId, bot| store.certificate_secret(person, bot, None);
    ensure!(asked(other.clone(), fixture.nina.clone()).await?.is_none());
    ensure!(asked(owner.clone(), fixture.ivo.clone()).await?.is_none());
    ensure!(asked(owner.clone(), fixture.nina.clone()).await?.is_some());
    let company = Some("company".to_owned());
    let of_company = store.certificate_secret(owner.clone(), fixture.nina.clone(), company);
    ensure!(of_company.await?.is_none());
    // What another says of it changes nothing and takes nothing away.
    store.remove_certificate(other, id.clone()).await?;
    ensure!(store.certificates(owner.clone()).await?.len() == 1);
    store
        .certificate_used(
            id.clone(),
            fixture.nina.clone(),
            fixture.conversation.id.clone(),
            "https://site.example".to_owned(),
            5,
        )
        .await?;
    let kept = store.certificates(owner.clone()).await?;
    let used = kept[0]
        .used
        .as_ref()
        .map(|used| (used.at, used.bot.as_deref()));
    ensure!(used == Some((5, Some("Nina"))), "{used:?}");
    store.remove_certificate(owner.clone(), id).await?;
    ensure!(store.certificates(owner).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_end_is_told_at_thirty_days_and_at_seven_and_once_each() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.keeping(100 * DAY).await?;
    let told = async |at: i64| -> Result<Vec<u32>> {
        let ending = fixture.store.certificates_ending(at).await?;
        Ok(ending.iter().map(|one| one.days).collect())
    };
    ensure!(told(60 * DAY).await?.is_empty());
    ensure!(told(71 * DAY).await? == [30]);
    ensure!(told(72 * DAY).await?.is_empty());
    ensure!(told(94 * DAY).await? == [7]);
    ensure!(told(95 * DAY).await?.is_empty());
    // One already over says nothing more.
    fixture.keeping(DAY).await?;
    ensure!(told(95 * DAY).await?.is_empty());
    Ok(())
}
