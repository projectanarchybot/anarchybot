//! What a bot tells only one person of a group, over real sockets.

use super::{
    notices::{PERSON, away_and_tied, subscribe, tied_as},
    people::Joined,
    *,
};

/// What the fake tool tells apart, which no message of these tests says.
const TOLD: &str = "oitenta reais";
/// The chat of Telegram of who joined.
const BIA: i64 = 30;

fn done(frame: &Value) -> bool {
    frame["activities"][0]["state"] == "done"
}

/// The hub sends it, or what leads to it, to a tab of somebody else.
#[tokio::test]
async fn told_only_to_one_it_reaches_no_tab_of_another() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let lia = owner.new_agent("Lia").await?;
    let tobias = owner.new_agent("Tobias").await?;
    let group = new_id();
    // Begun by the owner, so that both read it: what Bia begins is hers alone.
    let begun = json!({"type": "create", "conversationId": group, "agentIds": [lia, tobias],
        "message": written("oi")});
    owner.done(begun).await?;
    owner.until(done).await?;
    // A tab is told of a conversation from when it opens it.
    bia.done(json!({"type": "open", "conversationId": group}))
        .await?;

    let asked = json!({"type": "send", "conversationId": group, "message": written("whisper")});
    let mut hers = bia.done(asked).await?;
    hers.extend(bia.until(done).await?);
    let others = owner.until(done).await?;

    assert!(
        hers.iter()
            .any(|frame| frame["type"] == "apart" && frame.to_string().contains(TOLD)),
        "Bia was not told"
    );
    for frame in &others {
        assert!(!frame.to_string().contains(TOLD), "it reached {frame}");
    }

    let open = json!({"type": "open", "conversationId": group});
    let shown = owner.done(open).await?;
    assert!(!json!(shown).to_string().contains(TOLD), "{shown:?}");
    let mut again = running.tab().await?;
    let search = json!({"type": "search", "text": "oitenta"});
    let found = again.done(search).await?;
    assert!(!json!(found).to_string().contains(TOLD), "{found:?}");
    Ok(())
}

/// The text of each message of Telegram that went to one chat.
fn sent(fake: &engine_lab::FakeAway, who: i64) -> Vec<String> {
    let calls = fake.calls("sendMessage").into_iter();
    let theirs = calls.filter(|call| call["chat_id"] == who);
    theirs.map(|call| call["text"].to_string()).collect()
}

/// A notice of it reaches the phone or the chat of another, or says what was told to who asked.
#[tokio::test]
async fn told_only_to_one_it_is_in_no_notice() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    team.tab.done(subscribe(&fake.endpoint("ok"))).await?;
    let (mut bia, _) = team.running.member(&mut team.tab, "Bia").await?;
    bia.done(subscribe(&fake.endpoint("bia"))).await?;
    tied_as(&mut bia, &fake, BIA).await?;
    let ivo = team.tab.new_agent("Ivo").await?;
    let group = new_id();
    let begun = json!({"type": "create", "conversationId": group, "agentIds": [team.nina, ivo],
        "message": written("oi")});
    team.tab.done(begun).await?;
    team.tab.until(done).await?;
    bia.done(json!({"type": "open", "conversationId": group}))
        .await?;
    // The owner is told of that answer, all there is to tell them.
    fake.first_push("ok").await?;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (chat, pushes) = (sent(&fake, PERSON), fake.pushed("ok").len());

    bia.done(send(&group, "whisper")).await?;
    bia.until(done).await?;

    fake.first_push("bia").await?;
    timeout(PATIENCE, async {
        while !sent(&fake, BIA)
            .iter()
            .any(|text| text.contains("só para você"))
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await?;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(sent(&fake, PERSON), chat);
    assert_eq!(fake.pushed("ok").len(), pushes);
    let all = fake.calls("sendMessage");
    assert!(!json!(all).to_string().contains(TOLD), "{all:?}");
    team.running.server.shutdown().await;
    Ok(())
}
