//! What was offered to a person, what they said no to and the apps that stopped.

use anarchy_store::{
    HelpKept, MailAccount, MailAccountId, MailLook, MailServer, NewHelpOffer, OfferTopic, Sealed,
    SourceError,
};

use super::*;

const DAY: i64 = 24 * 60 * 60 * 1000;
const NOW: i64 = 1_000 * DAY;

fn offer(agent: &AgentId, subject: &str, at: i64) -> NewHelpOffer {
    NewHelpOffer {
        person_id: PersonId::owner(),
        agent_id: agent.clone(),
        subject: subject.to_owned(),
        title: "Sexta você entrega o relatório".to_owned(),
        detail: "Preparo um rascunho?".to_owned(),
        button: "Preparar".to_owned(),
        shows_at: at,
        ends_at: at + DAY,
        day: (at / DAY).to_string(),
        at,
        topic: OfferTopic::Next,
    }
}

fn about(agent: &AgentId, subject: &str, topic: OfferTopic, at: i64) -> NewHelpOffer {
    NewHelpOffer {
        topic,
        ..offer(agent, subject, at)
    }
}

/// The person takes or refuses the offer they are shown at `at`.
async fn answer_shown(store: &Store, yes: bool, at: i64) -> Result<()> {
    let shown = store.open_offer(PersonId::owner(), at).await?;
    let shown = shown.context("nothing shown")?;
    let me = PersonId::owner();
    store.answer_offer(me, shown.id, yes, at).await?;
    Ok(())
}

#[tokio::test]
async fn a_subject_is_offered_once_and_a_day_holds_no_more_than_asked() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, nina) = (&fixture.store, &fixture.nina);
    let kept = |subject: &str| offer(nina, subject, NOW);

    assert_eq!(store.add_offer(kept("relatorio"), 2).await?, HelpKept::Kept);
    assert_eq!(
        store.add_offer(kept("relatorio"), 2).await?,
        HelpKept::Again
    );
    assert_eq!(store.add_offer(kept("luz"), 2).await?, HelpKept::Kept);
    assert_eq!(store.add_offer(kept("agua"), 2).await?, HelpKept::Full);
    Ok(())
}

#[tokio::test]
async fn what_was_refused_stays_quiet_longer_each_time_and_is_of_the_person_alone() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, nina) = (&fixture.store, &fixture.nina);
    let me = PersonId::owner();
    let other = PersonId::random();
    let ask = |at: i64| store.add_offer(offer(nina, "relatorio", at), 9);
    let refuse = |at: i64| answer_shown(store, false, at);

    ask(NOW).await?;
    assert_eq!(store.open_offer(other.clone(), NOW).await?, None);
    let mine = store.open_offer(me.clone(), NOW).await?.context("shown")?;
    let taken = store.answer_offer(other, mine.id, true, NOW).await;
    assert!(taken.is_err());

    refuse(NOW).await?;
    assert_eq!(ask(NOW + DAY).await?, HelpKept::Refused);
    assert_eq!(ask(NOW + 3 * DAY).await?, HelpKept::Kept);
    refuse(NOW + 3 * DAY).await?;
    assert_eq!(ask(NOW + 9 * DAY).await?, HelpKept::Refused);
    assert_eq!(ask(NOW + 11 * DAY).await?, HelpKept::Kept);
    refuse(NOW + 11 * DAY).await?;
    assert_eq!(ask(NOW + 40 * DAY).await?, HelpKept::Refused);
    Ok(())
}

/// A subject turned off must not be offered, ideas are off until asked for, and what one person
/// turns off is not off for another.
#[tokio::test]
async fn a_topic_turned_off_generates_no_offer() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, nina) = (&fixture.store, &fixture.nina);
    let of = |subject: &str, topic| about(nina, subject, topic, NOW);
    let me = PersonId::owner();

    let idea = store.add_offer(of("ideia", OfferTopic::Ideas), 9).await?;
    assert_eq!(idea, HelpKept::Off);
    store
        .set_offer_topics(me.clone(), vec![OfferTopic::Ideas])
        .await?;
    assert_eq!(store.offering(me).await?.topics, [OfferTopic::Ideas]);
    let idea = store.add_offer(of("ideia", OfferTopic::Ideas), 9).await?;
    assert_eq!(idea, HelpKept::Kept);
    let bill = store.add_offer(of("luz", OfferTopic::Deadlines), 9).await?;
    assert_eq!(bill, HelpKept::Off);
    Ok(())
}

/// Saying no to one offer makes the whole topic quieter, not only its subject.
#[tokio::test]
async fn a_no_rests_the_topic_for_a_while() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, nina) = (&fixture.store, &fixture.nina);
    let of = |subject: &str, topic, at| about(nina, subject, topic, at);

    store
        .add_offer(of("relatorio", OfferTopic::Next, NOW), 9)
        .await?;
    answer_shown(store, false, NOW).await?;

    let same = of("viagem", OfferTopic::Next, NOW);
    assert_eq!(store.add_offer(same, 9).await?, HelpKept::Refused);
    let other = of("luz", OfferTopic::Deadlines, NOW);
    assert_eq!(store.add_offer(other, 9).await?, HelpKept::Kept);
    let later = of("viagem", OfferTopic::Next, NOW + 2 * DAY);
    assert_eq!(store.add_offer(later, 9).await?, HelpKept::Kept);
    let told = store.offered_subjects(PersonId::owner(), NOW).await?;
    assert!(
        !told.iter().any(|one| one.starts_with("topic:")),
        "{told:?}"
    );
    Ok(())
}

#[tokio::test]
async fn one_left_for_later_shows_from_its_time_and_the_clock_tells_it_once() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let later = NewHelpOffer {
        shows_at: NOW + DAY,
        ends_at: NOW + 2 * DAY,
        ..offer(&fixture.nina, "relatorio", NOW)
    };
    store.add_offer(later, 3).await?;

    assert_eq!(store.open_offer(PersonId::owner(), NOW).await?, None);
    assert_eq!(store.next_offer_at().await?, Some(NOW + DAY));
    assert!(store.announce_offers(NOW + DAY).await?);
    assert!(!store.announce_offers(NOW + DAY).await?);
    assert_eq!(store.next_offer_at().await?, None);
    assert!(
        store
            .open_offer(PersonId::owner(), NOW + DAY)
            .await?
            .is_some()
    );
    // A day that passed shows nothing.
    assert_eq!(
        store.open_offer(PersonId::owner(), NOW + 3 * DAY).await?,
        None
    );
    Ok(())
}

#[tokio::test]
async fn an_app_that_stopped_is_told_until_it_is_back_or_refused() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let server = MailServer {
        host: "mail.example.com".to_owned(),
        port: 993,
    };
    let account = MailAccount {
        id: MailAccountId::random(),
        person_id: PersonId::owner(),
        name: "Trabalho".to_owned(),
        address: "ana@example.com".to_owned(),
        user: "ana@example.com".to_owned(),
        imap: server.clone(),
        smtp: server,
        password: Sealed {
            nonce: vec![0],
            value: vec![0],
            tail: String::new(),
        },
        uid_validity: None,
        last_uid: None,
        error: None,
        google: false,
        microsoft: false,
        signature: String::new(),
        other_address: String::new(),
        use_other: false,
    };
    store.add_mail_account(account.clone()).await?;
    let stopped = || async { store.stopped_apps(PersonId::owner()).await };

    store
        .fail_mail_account(&account, SourceError::Offline, 100)
        .await?;
    assert_eq!(stopped().await?, []);
    let account = MailAccount {
        error: Some(SourceError::Offline),
        ..account
    };
    store
        .fail_mail_account(&account, SourceError::Refused, 200)
        .await?;
    let [one] = &stopped().await?[..] else {
        bail!("not told");
    };
    assert_eq!((one.name.as_str(), one.at), ("Trabalho", 200));

    store
        .refuse_stopped(PersonId::owner(), one.key.clone(), 300)
        .await?;
    assert_eq!(stopped().await?, []);
    // It stopped again later.
    let account = MailAccount {
        error: Some(SourceError::Offline),
        ..account
    };
    store
        .fail_mail_account(&account, SourceError::Refused, 400)
        .await?;
    assert_eq!(stopped().await?.len(), 1);

    // Back by itself before the card was seen.
    let account = MailAccount {
        error: Some(SourceError::Refused),
        ..account
    };
    let back = MailLook {
        uid_validity: 1,
        last_uid: 1,
        news: Vec::new(),
        answered: Vec::new(),
        unread: false,
    };
    store.save_mail_look(&account, back, 500).await?;
    assert_eq!(stopped().await?, []);
    Ok(())
}

#[tokio::test]
async fn three_offers_let_end_in_a_row_are_noticed_until_one_is_taken() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, nina) = (&fixture.store, &fixture.nina);
    let ignored = |at: i64| store.offers_ignored(PersonId::owner(), at);
    for (day, subject) in ["relatorio", "luz", "agua"].into_iter().enumerate() {
        let at = NOW + i64::try_from(day)? * DAY;
        store.add_offer(offer(nina, subject, at), 9).await?;
    }
    // The last one still shows, so only two were let end.
    assert!(!ignored(NOW + 2 * DAY).await?);
    assert!(ignored(NOW + 4 * DAY).await?);

    let later = NOW + 5 * DAY;
    store.add_offer(offer(nina, "gas", later), 9).await?;
    answer_shown(store, true, later).await?;
    assert!(!ignored(later).await?);
    Ok(())
}
