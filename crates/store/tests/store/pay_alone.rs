//! What a bot pays without asking: what is counted before each press, and what takes it away.

use anarchy_store::{
    ApprovalId, CardCode, CardKept, Ceilings, PayAlone, Paying, PersonId, Sealed, TurnId, backups,
    restore,
};
use anyhow::{Context, Result};

use super::Fixture;

const DAY: &str = "2026-12-25";

pub(super) fn choice(each_limit: i64, day_limit: i64) -> PayAlone {
    PayAlone {
        currency: "BRL".to_owned(),
        each_limit,
        day_limit,
        sites: Vec::new(),
    }
}

fn card(number: u8) -> (CardKept, Sealed) {
    let kept = CardKept {
        holder: "Marina Prado".to_owned(),
        expiry: "08/29".to_owned(),
        tail: "1111".to_owned(),
        ceilings: Ceilings::default(),
    };
    let sealed = Sealed {
        nonce: vec![number],
        value: vec![number],
        tail: "1111".to_owned(),
    };
    (kept, sealed)
}

fn code() -> CardCode {
    CardCode::New(Sealed {
        nonce: vec![7],
        value: vec![7],
        tail: String::new(),
    })
}

impl Fixture {
    /// Nina allowed to pay the owner's purchases up to these, and a turn of hers.
    async fn paying_alone(&self, chosen: PayAlone) -> Result<TurnId> {
        self.store
            .set_pay_alone(
                self.nina.clone(),
                PersonId::owner(),
                Some((chosen, CardCode::None)),
            )
            .await?;
        Ok(self.started().await?.id)
    }

    fn paying(&self, turn: TurnId, cents: i64, site: &str) -> Paying {
        Paying {
            id: ApprovalId::random(),
            agent_id: self.nina.clone(),
            person: PersonId::owner(),
            turn,
            day: DAY.to_owned(),
            currency: "BRL".to_owned(),
            cents,
            site: site.to_owned(),
        }
    }

    /// What is left of the day when a payment is counted, or nothing when it is not.
    async fn count(&self, paying: Paying) -> Result<Option<i64>> {
        Ok(self.store.reserve_payment(paying, |_| true).await?)
    }

    async fn code_kept(&self) -> Result<bool> {
        let kept = self
            .store
            .pay_alone(self.nina.clone(), PersonId::owner())
            .await?;
        Ok(kept.context("no choice")?.1.is_some())
    }
}

#[tokio::test]
async fn a_payment_is_counted_up_to_each_ceiling_and_never_past_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.paying_alone(choice(30_000, 50_000)).await?;
    let pay = |cents, site| fixture.count(fixture.paying(turn, cents, site));

    assert_eq!(pay(30_001, "https://a.exemplo.com").await?, None);
    // Exactly the most of one purchase.
    assert_eq!(pay(30_000, "https://a.exemplo.com").await?, Some(20_000));
    // The same again in the same answer may be one purchase pressed twice.
    assert_eq!(pay(30_000, "https://a.exemplo.com").await?, None);
    assert_eq!(pay(20_001, "https://b.exemplo.com").await?, None);
    // Exactly what is left of the day.
    assert_eq!(pay(20_000, "https://b.exemplo.com").await?, Some(0));
    assert_eq!(pay(1, "https://c.exemplo.com").await?, None);

    // What was certainly never pressed is given back.
    let turn_of = fixture.paying(turn, 1, "https://d.exemplo.com");
    let tomorrow = Paying {
        day: "2026-12-26".to_owned(),
        ..turn_of
    };
    assert_eq!(fixture.count(tomorrow.clone()).await?, Some(49_999));
    fixture.store.release_payment(tomorrow.id.clone()).await?;
    assert_eq!(fixture.count(tomorrow).await?, Some(49_999));
    Ok(())
}

#[tokio::test]
async fn what_was_counted_before_a_stop_stays_counted() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.paying_alone(choice(30_000, 50_000)).await?;
    let paying = fixture.paying(turn, 30_000, "https://a.exemplo.com");
    assert_eq!(fixture.count(paying).await?, Some(20_000));

    // Stopped between the count and the press: nothing tells whether it was pressed.
    let fixture = fixture.restart().await?;

    let next = fixture.paying(turn, 20_001, "https://b.exemplo.com");
    assert_eq!(fixture.count(next).await?, None);
    Ok(())
}

#[tokio::test]
async fn two_at_once_on_what_is_left_never_pass_together() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.paying_alone(choice(30_000, 30_000)).await?;
    let (one, other) = tokio::join!(
        fixture.count(fixture.paying(turn, 20_000, "https://a.exemplo.com")),
        fixture.count(fixture.paying(turn, 20_000, "https://b.exemplo.com")),
    );
    assert_ne!(one?.is_some(), other?.is_some());
    Ok(())
}

#[tokio::test]
async fn the_ceiling_of_the_card_holds_over_that_of_the_bot() -> Result<()> {
    let fixture = Fixture::new().await?;
    let owner = PersonId::owner();
    fixture.store.set_card(owner.clone(), Some(card(1))).await?;
    let turn = fixture.paying_alone(choice(30_000, 50_000)).await?;
    let ceilings = |currency: &str| Ceilings {
        currency: currency.to_owned(),
        day_limit: Some(15_000),
        ..Ceilings::default()
    };
    fixture
        .store
        .set_card_ceilings(owner.clone(), ceilings("BRL"))
        .await?;
    let pay = |cents, site| fixture.count(fixture.paying(turn, cents, site));
    assert_eq!(pay(15_001, "https://a.exemplo.com").await?, None);
    // What is left is the stricter of the two.
    assert_eq!(pay(10_000, "https://a.exemplo.com").await?, Some(5_000));
    let spent = fixture.store.card_ceilings(owner.clone(), DAY.to_owned());
    assert_eq!(spent.await?.map(|(_, spent)| spent), Some(10_000));
    // A ceiling in another currency cannot be looked at: the person is.
    fixture
        .store
        .set_card_ceilings(owner, ceilings("USD"))
        .await?;
    assert_eq!(pay(1_000, "https://b.exemplo.com").await?, None);
    Ok(())
}

#[tokio::test]
async fn the_code_of_the_card_goes_with_the_card() -> Result<()> {
    let fixture = Fixture::new().await?;
    let owner = PersonId::owner();
    let set = |code| {
        fixture.store.set_pay_alone(
            fixture.nina.clone(),
            owner.clone(),
            Some((choice(100, 100), code)),
        )
    };
    let put = |number| fixture.store.set_card(owner.clone(), Some(card(number)));

    put(1).await?;
    set(code()).await?;
    set(CardCode::Same).await?;
    assert!(fixture.code_kept().await?);
    // Not using the card any more.
    set(CardCode::None).await?;
    assert!(!fixture.code_kept().await?);

    set(code()).await?;
    put(2).await?;
    assert!(!fixture.code_kept().await?, "another card");
    set(code()).await?;
    fixture.store.set_card(owner.clone(), None).await?;
    assert!(!fixture.code_kept().await?, "no card");
    set(code()).await?;
    put(3).await?;
    assert!(!fixture.code_kept().await?, "a new card");
    Ok(())
}

#[tokio::test]
async fn a_copy_put_back_pays_nothing_alone() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.paying_alone(choice(100, 100)).await?;
    let database = fixture.folder.path().join("test.db");
    let (copies, files) = (
        fixture.folder.path().join("backups"),
        fixture.folder.path().join("files"),
    );
    fixture
        .store
        .back_up(copies.clone(), files.clone(), 1_000)
        .await?;
    fixture.store.close();

    let copy = backups(&copies)?.pop().context("no copy")?;
    restore(&database, &files, &copy.path, 2_000)?;
    let store = anarchy_store::Store::open(&database)?;
    let kept = store.pay_alone(fixture.nina.clone(), PersonId::owner());
    assert!(kept.await?.is_none());
    Ok(())
}
