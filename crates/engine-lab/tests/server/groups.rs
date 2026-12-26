//! What a bot tells only one person of a group, over real sockets.

use super::{people::Joined, *};

/// What the fake tool tells apart, which no message of these tests says.
const TOLD: &str = "oitenta reais";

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
    // The end of that answer reaches her too, before she asks.
    bia.until(done).await?;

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
