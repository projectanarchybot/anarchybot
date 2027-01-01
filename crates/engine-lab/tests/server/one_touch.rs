//! Telegram by one touch over the whole way: a server of an account asks the site of the accounts
//! for a link, the person makes their bot, and the server has it, tied to who made it.

use std::sync::Arc;

use engine_lab::{FakeAway, FakeSignIn, PretendedEntry};
use tokio::time::{Instant, sleep};

use super::{
    anywhere::{DOMAIN, World},
    notices::{PERSON, STRANGER, away, typed},
    *,
};

/// A home in an account whose service offers the bot, and the Telegram it talks to.
async fn offered() -> Result<(World, Running, Tab, Arc<PretendedEntry>, FakeAway)> {
    let fake = FakeAway::start().await?;
    let world = World::new().await?;
    let leaf = world.authority.signer.leaf(DOMAIN, (2020, 2090))?;
    let entry = PretendedEntry::new(Arc::new(FakeSignIn::start().await?));
    entry.offer_bot();
    world
        .bridge
        .serve_site(&leaf.certificate, &leaf.key, Arc::clone(&entry))?;
    let telegram = fake.origin().to_owned();
    let (running, mut owner) = world
        .home(|config| config.telegram_api = Some(telegram))
        .await?;
    world.join(&mut owner).await?;
    told(&mut owner, |notices| notices["link"].is_object()).await?;
    Ok((world, running, owner, entry, fake))
}

/// The notices as they stand once they are as expected.
async fn told(tab: &mut Tab, expected: impl Fn(&Value) -> bool) -> Result<Value> {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let settings = tab.settings(json!({"type": "settings"})).await?;
        if expected(&settings["notices"]) {
            return Ok(settings);
        }
        ensure!(
            Instant::now() < until,
            "not as expected: {}",
            settings["notices"]
        );
        sleep(Duration::from_millis(200)).await;
    }
}

fn link_bot() -> Value {
    json!({"type": "linkTelegram", "language": "en"})
}

/// Catches a bot that is not tied to who made it, one that answers somebody else, two taps that
/// make two links, and the key of the bot shown to a screen.
#[tokio::test]
async fn one_touch_ends_in_a_bot_that_answers_only_who_made_it() -> Result<()> {
    let (_world, running, mut owner, entry, fake) = offered().await?;

    let first = owner.settings(link_bot()).await?;
    let open = first["notices"]["link"]["phone"]["open"].clone();
    assert_eq!(open, "https://t.me/maker_bot?start=code-1", "{first}");
    let again = owner.settings(link_bot()).await?;
    assert_eq!(again["notices"]["link"]["phone"]["open"], open);

    entry.make_bot(FakeAway::token(), PERSON);
    let linked = told(&mut owner, |notices| notices["bot"]["tied"] == true).await?;
    assert_eq!(linked["notices"]["bot"]["name"], "team_bot");
    assert!(linked["notices"]["link"].is_null(), "{linked}");
    assert!(!linked.to_string().contains(FakeAway::token()), "{linked}");
    let begun = entry.asked_of_bots();
    assert_eq!(
        begun.iter().filter(|asked| *asked == "Begin en").count(),
        1,
        "{begun:?}"
    );

    fake.hear("message", typed(STRANGER, "/start")).await?;
    fake.hear("message", typed(PERSON, "/start")).await?;
    let sent = fake.called("sendMessage", 1).await?;
    assert_eq!(sent["chat_id"], PERSON, "{sent}");
    assert_eq!(fake.calls("sendMessage").len(), 1);
    running.server.shutdown().await;
    Ok(())
}

/// Catches a link that waits for ever when it is over, and a service out of the air that leaves a
/// dead end.
#[tokio::test]
async fn a_link_that_ends_or_a_service_that_is_out_says_so() -> Result<()> {
    let (_world, running, mut owner, entry, _fake) = offered().await?;

    entry.go_out(true);
    let (reason, _) = owner.refusal(link_bot()).await?;
    assert_eq!(reason, "offline");
    entry.go_out(false);

    owner.settings(link_bot()).await?;
    entry.end_link();
    let over = told(&mut owner, |notices| notices["link"]["failed"] == "expired").await?;
    assert!(over["notices"]["link"]["phone"].is_null(), "{over}");
    let fresh = owner.settings(link_bot()).await?;
    assert_eq!(
        fresh["notices"]["link"]["phone"]["open"],
        "https://t.me/maker_bot?start=code-2"
    );
    running.server.shutdown().await;
    Ok(())
}

/// Catches the offer made to a server of no account, which nobody would answer.
#[tokio::test]
async fn a_server_of_no_account_is_offered_no_bot() -> Result<()> {
    let (_fake, mut team) = away().await?;

    let settings = team.tab.settings(json!({"type": "settings"})).await?;
    assert!(settings["notices"]["link"].is_null(), "{settings}");
    team.tab.refused(link_bot()).await?;
    team.running.server.shutdown().await;
    Ok(())
}
