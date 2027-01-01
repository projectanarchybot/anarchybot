//! Who sees the number that ties a chat of Slack: the chat it was told to, and, among others, who
//! waits. It is in no log, error or notice, nor in what another person is shown.

use std::time::{SystemTime, UNIX_EPOCH};

use engine_lab::{FakeAway, Logged};
use tracing_subscriber::filter::LevelFilter;

use super::{
    notices::{away, until},
    *,
};

/// Whether a text says the number, as a word of its own.
fn says(text: &str, number: u64) -> bool {
    let number = number.to_string();
    let mut words = text.split(|one: char| !one.is_ascii_alphanumeric());
    words.any(|word| word == number)
}

fn text_of(message: &Value) -> Result<&str> {
    message["text"].as_str().context("no text")
}

/// A message of a stranger in their own chat with the bot, written now.
fn from_a_stranger(event: &str) -> Result<Value> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let said = json!({"type": "message", "channel_type": "im", "user": "U7", "channel": "D7",
        "text": "oi", "ts": format!("{now}.000007")});
    Ok(json!({"event_id": event, "event": said}))
}

// Catches a number that leaks to a log, a notice or another person, or a window told which of
// its numbers is the one.
#[tokio::test]
async fn only_who_was_told_and_who_waits_see_the_number_of_a_chat() -> Result<()> {
    let (fake, mut team) = away().await?;
    let (bot, app) = FakeAway::slack_tokens();
    let tokens = json!({"botToken": bot, "appToken": app});
    let register =
        json!({"type": "register", "provider": "slackChat", "values": tokens, "language": "pt"});
    team.tab.settings(register).await?;
    let cookie = team.running.joined(&mut team.tab, "Bia", "member").await?;
    let (mut bia, _) = team.running.greeted(&cookie).await?;
    let (logged, _capture) = Logged::capture(LevelFilter::INFO);
    let asked = json!({"type": "settings"});

    let wait_for = json!({"type": "awaitChat", "way": "slack"});
    team.tab.settings(wait_for).await?;
    // The first answer is refused, so that the failure is recorded and said.
    let closed = json!({"ok": false, "error": "cannot_dm_bot"});
    fake.refuse("chat.postMessage", 200, closed)?;
    fake.on_slack("events_api", &from_a_stranger("Ev1")?);
    until(&mut team.tab, |notices| {
        notices["slackBot"]["wait"]["failed"] == "unsent"
    })
    .await?;
    fake.on_slack("events_api", &from_a_stranger("Ev2")?);
    let told = fake.called("chat.postMessage", 2).await?;
    let mut words = text_of(&told)?.split_whitespace();
    let number: u64 = words
        .find_map(|word| word.parse().ok())
        .context("no number")?;
    until(&mut team.tab, |notices| {
        notices["slackBot"]["wait"]["failed"].is_null()
    })
    .await?;

    let mine = team.tab.settings(asked.clone()).await?;
    let wait = mine["notices"]["slackBot"]["wait"]
        .as_object()
        .context("no wait")?;
    // Nothing says which of them is the one.
    assert_eq!(wait.keys().collect::<Vec<_>>(), ["numbers"]);
    let shown: Vec<u64> = serde_json::from_value(wait["numbers"].clone())?;
    assert_eq!(shown.len(), 3);
    assert!(shown.contains(&number) && shown.is_sorted(), "{shown:?}");

    let theirs = bia.settings(asked).await?;
    assert!(theirs["notices"]["slackBot"].is_object());
    assert_eq!(theirs["notices"]["slackBot"]["wait"], Value::Null);
    // The right number from who does not wait ties nothing.
    let pick = json!({"type": "pickChatNumber", "way": "slack", "number": number});
    let picked = bia.settings(pick.clone()).await?;
    assert_eq!(picked["notices"]["slackBot"]["tied"], false);

    let picked = team.tab.settings(pick).await?;
    assert_eq!(picked["notices"]["slackBot"]["tied"], true);
    let confirmed = fake.called("chat.postMessage", 3).await?;
    assert!(!says(text_of(&confirmed)?, number), "{confirmed}");
    let log = logged.text();
    assert!(
        log.contains("could not answer who wants to tie a chat"),
        "{log}"
    );
    assert!(!says(&log, number), "{log}");
    team.running.server.shutdown().await;
    Ok(())
}
