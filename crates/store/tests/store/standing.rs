//! All that goes without asking, taken back wherever it is kept, how long a request waits and the
//! codes by which a serious one is answered from a chat.

use std::collections::{BTreeMap, HashMap};

use anarchy_store::{
    Answer, Area, Audience, Autonomy, CardCode, Chat, CodeTried, Connector, ConnectorId, Language,
    Leave, Level, NoticeWay, PersonId, RequestWaits, Sealed, SecondChange, SecondStep,
    ServiceLevel, SitePassword, SitePasswordId, Store, Trust, Weight, go_back,
};
use anyhow::{Context, Result};

use super::{going_back::backed_up, pay_alone::choice, *};

const HOUR: i64 = 60 * 60 * 1000;

impl Fixture {
    /// Nina given every leave there is a place for.
    async fn all_given(&self) -> Result<ConnectorId> {
        let (store, nina) = (&self.store, self.nina.clone());
        let request = self.asked(1000).await?;
        store
            .answer(request, Answer::Always, None, false, 20)
            .await?;
        let mut alone = profile("Nina");
        alone.autonomy = Autonomy::Act;
        store.update_agent(nina.clone(), alone).await?;
        let app = ConnectorId::random();
        store
            .put_connector(Connector {
                id: app.clone(),
                name: "Loja".to_owned(),
                address: "https://loja.exemplo.com/mcp".to_owned(),
                key: None,
                on: true,
                tools: None,
                error: None,
                signed_in: false,
                by_key: None,
                owner: None,
                service: None,
                icon: false,
                program: None,
            })
            .await?;
        store
            .set_levels(app.clone(), vec![(nina.clone(), Some(ServiceLevel::Does))])
            .await?;
        let trust = Trust {
            areas: BTreeMap::from([(Area::Calendar, Level::Does)]),
            spends: HashMap::from([(app.clone(), BTreeMap::from([("gerar".to_owned(), false)]))]),
            ..Trust::default()
        };
        store.set_trust(nina.clone(), trust).await?;
        let chosen = Some((choice(1000, 5000), CardCode::None));
        store
            .set_pay_alone(nina.clone(), PersonId::owner(), chosen)
            .await?;
        let password = SitePassword {
            id: SitePasswordId::random(),
            site: "https://mercado.exemplo.com".to_owned(),
            user: "marina".to_owned(),
            agent_ids: vec![nina],
            second: SecondStep::default(),
            used: None,
        };
        let sealed = Sealed {
            nonce: vec![1],
            value: vec![1],
            tail: String::new(),
        };
        store
            .put_site_password(
                PersonId::owner(),
                password,
                Some(sealed),
                SecondChange::default(),
                30,
            )
            .await?;
        Ok(app)
    }

    /// A serious request that waits, with a chat of the owner tied.
    async fn serious(&self) -> Result<ApprovalId> {
        let turn = self.started().await?;
        let asked = self
            .asking_weighed(&turn, "make", 100 * HOUR, Weight::Hold)
            .await?;
        self.finish(&turn, end("", TurnResult::Waiting)).await?;
        let id = asked.context("asked")?.approval.id;
        let chat = Chat {
            way: NoticeWay::Telegram,
            person: PersonId::owner(),
            chat: "1".to_owned(),
            user: "1".to_owned(),
            language: Language::Pt,
            fresh: false,
            heard_at: 0,
        };
        assert!(self.store.tie_chat(chat).await?);
        Ok(id)
    }

    async fn shown(&self, id: &ApprovalId, fresh: &str, at: i64) -> Result<Option<String>> {
        let found = self
            .store
            .chat_code(id.clone(), PersonId::owner(), fresh.to_owned(), at)
            .await?;
        Ok(found.map(|(code, _)| code))
    }

    async fn typed(&self, code: &str, at: i64) -> Result<CodeTried> {
        let owner = PersonId::owner();
        Ok(self.store.try_chat_code(owner, code.to_owned(), at).await?)
    }
}

#[tokio::test]
async fn every_leave_is_listed_and_taking_all_back_leaves_none() -> Result<()> {
    let fixture = Fixture::new().await?;
    let app = fixture.all_given().await?;
    let owner = PersonId::owner();

    let held = fixture.store.standing(owner.clone()).await?;

    let mut kinds: Vec<&str> = held
        .iter()
        .map(|one| match one.leave {
            Leave::Yes { .. } => "yes",
            Leave::Alone => "alone",
            Leave::Area { .. } => "area",
            Leave::App { .. } => "app",
            Leave::Spends { .. } => "spends",
            Leave::Pays { .. } => "pays",
            Leave::Site { .. } => "site",
        })
        .collect();
    kinds.sort_unstable();
    assert_eq!(
        kinds,
        ["alone", "app", "area", "pays", "site", "spends", "yes"]
    );

    // Who has nothing to do with them sees none, and takes none: the bot is kept to the owner,
    // as a bot of everybody would be theirs to set too.
    let kept = fixture.nina.clone();
    fixture
        .store
        .set_bot_users(kept, owner.clone(), Audience::Chosen, Vec::new())
        .await?;
    let stranger = PersonId::random();
    assert!(fixture.store.standing(stranger.clone()).await?.is_empty());
    let key = held.first().context("nothing held")?.key.clone();
    assert!(
        fixture
            .store
            .take_back_leave(stranger, Some(key))
            .await
            .is_err()
    );

    fixture.store.take_back_leave(owner.clone(), None).await?;

    assert!(fixture.store.standing(owner.clone()).await?.is_empty());
    assert!(!fixture.allowed("make").await?);
    let nina = fixture.nina.clone();
    let agent = fixture.store.agent(nina.clone()).await?;
    assert_eq!(agent.profile.autonomy, Autonomy::Ask);
    let trust = fixture.store.trust(nina.clone()).await?;
    assert_ne!(trust.areas.get(&Area::Calendar), Some(&Level::Does));
    assert!(trust.spends.get(&app).is_none_or(BTreeMap::is_empty));
    let apps = fixture
        .store
        .bot_apps(nina.clone(), Some(owner.clone()))
        .await?;
    assert!(apps.iter().all(|one| one.level != Some(ServiceLevel::Does)));
    assert!(
        fixture
            .store
            .pay_alone(nina, owner.clone())
            .await?
            .is_none()
    );
    let passwords = fixture.store.site_passwords(owner).await?;
    assert!(passwords.iter().all(|one| one.agent_ids.is_empty()));
    Ok(())
}

#[tokio::test]
async fn one_leave_taken_back_leaves_the_others() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.all_given().await?;
    let owner = PersonId::owner();
    let held = fixture.store.standing(owner.clone()).await?;
    let yes = held
        .iter()
        .find(|one| matches!(one.leave, Leave::Yes { .. }))
        .context("no yes")?;

    fixture
        .store
        .take_back_leave(owner.clone(), Some(yes.key.clone()))
        .await?;

    assert!(!fixture.allowed("make").await?);
    assert_eq!(fixture.store.standing(owner).await?.len(), held.len() - 1);
    Ok(())
}

#[tokio::test]
async fn a_code_is_used_once_and_five_wrong_ones_end_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.serious().await?;
    assert_eq!(
        fixture.shown(&id, "111111", 100).await?.as_deref(),
        Some("111111")
    );
    // Asked again while it counts, it is the same.
    assert_eq!(
        fixture.shown(&id, "222222", 101).await?.as_deref(),
        Some("111111")
    );
    for left in (0..5).rev() {
        assert_eq!(
            fixture.typed("000000", 200).await?,
            CodeTried::Wrong { left }
        );
    }
    assert_eq!(fixture.typed("111111", 200).await?, CodeTried::Over);
    assert_eq!(fixture.shown(&id, "333333", 300).await?, None);
    Ok(())
}

#[tokio::test]
async fn a_right_code_counts_once_and_not_after_five_minutes() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.serious().await?;
    fixture.shown(&id, "111111", 100).await?;
    assert_eq!(
        fixture.typed("111111", 200).await?,
        CodeTried::Right(id.clone())
    );
    assert_ne!(
        fixture.typed("111111", 201).await?,
        CodeTried::Right(id.clone())
    );
    fixture.shown(&id, "222222", 10 * 60 * 1000).await?;
    assert_ne!(
        fixture.typed("222222", 16 * 60 * 1000).await?,
        CodeTried::Right(id.clone())
    );
    // Once the request is answered, there is no code to type.
    fixture
        .store
        .answer(id, Answer::Refuse, None, false, 17 * 60 * 1000)
        .await?;
    assert_eq!(
        fixture.typed("222222", 17 * 60 * 1000).await?,
        CodeTried::NoneShown
    );
    Ok(())
}

#[tokio::test]
async fn an_e_mail_tells_of_a_long_wait_once_and_only_where_it_is_on() -> Result<()> {
    let fixture = Fixture::new().await?;
    let owner = PersonId::owner();
    fixture.asked(100 * HOUR).await?;
    let due = 16 + HOUR;
    assert!(fixture.store.take_request_mails(due).await?.is_empty());

    let waits = RequestWaits {
        lasts: None,
        mail: true,
    };
    fixture.store.set_request_waits(owner, waits).await?;

    assert!(fixture.store.take_request_mails(due - 1).await?.is_empty());
    assert_eq!(fixture.store.take_request_mails(due).await?.len(), 1);
    assert!(fixture.store.take_request_mails(due).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_bot_back_from_the_bin_has_the_leaves_it_had_and_no_code_of_a_chat() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.all_given().await?;
    let id = fixture.serious().await?;
    assert!(fixture.shown(&id, "111111", 100).await?.is_some());
    let owner = PersonId::owner();
    let held = fixture.store.standing(owner.clone()).await?;

    let nina = fixture.nina.clone();
    fixture.store.remove_agent(nina, owner.clone(), 200).await?;
    assert!(fixture.store.standing(owner.clone()).await?.is_empty());
    let entry = fixture.store.bin(owner.clone()).await?.remove(0);
    fixture
        .store
        .restore_from_bin(owner.clone(), entry.id, |_| {})
        .await?;

    assert_eq!(fixture.store.standing(owner).await?, held);
    // The code left with the request it was of, and the bin did not keep it.
    assert_eq!(fixture.typed("111111", 300).await?, CodeTried::NoneShown);
    Ok(())
}

#[tokio::test]
async fn going_back_sends_no_e_mail_about_a_wait_a_second_time() -> Result<()> {
    let fixture = Fixture::new().await?;
    let waits = RequestWaits {
        lasts: None,
        mail: true,
    };
    fixture
        .store
        .set_request_waits(PersonId::owner(), waits)
        .await?;
    fixture.asked(100 * HOUR).await?;
    let Fixture { store, folder, .. } = fixture;
    let (database, files, copies) = backed_up(&store, folder.path()).await?;
    let due = 16 + HOUR;
    assert_eq!(store.take_request_mails(due).await?.len(), 1);
    store.close();

    // A copy is as old as its file: the latest one is the one made above.
    go_back(&database, &files, &copies, i64::MAX, 2_000)?;

    let store = Store::open(&database)?;
    assert_eq!(store.waiting_requests().await?.len(), 1);
    assert!(store.take_request_mails(due).await?.is_empty());
    Ok(())
}
