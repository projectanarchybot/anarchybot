//! Searching what was said, and reading what a month took.

use super::*;

#[tokio::test]
async fn what_was_said_is_found_and_a_month_is_told() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, _) = team.answered("echo Cobrança dupla").await?;
    let Team {
        running,
        mut tab,
        nina,
    } = team;

    let command = json!({"type": "search", "text": "cobranca dup"});
    let found = tab.reply(command).await?["found"].take();
    assert_eq!(found.as_array().map(Vec::len), Some(2), "{found}");
    assert_eq!(found[1]["match"], "Cobrança");
    assert_eq!(found[1]["before"], "echo ");
    assert_eq!(found[0]["agentId"], nina.as_str());
    assert_eq!(found[0]["conversationId"], id.as_str());
    let nowhere = json!({"type": "search", "text": "cobranca", "projectId": "gone"});
    assert_eq!(tab.reply(nowhere).await?["found"], json!([]));

    let older = json!({
        "type": "older", "conversationId": id,
        "before": found[0]["messageId"], "until": found[1]["messageId"],
    });
    let older = tab.reply(older).await?["older"].take();
    assert_eq!(older["messages"][0]["id"], found[1]["messageId"]);

    let usage = json!({"type": "usage", "month": "2000-02", "offset": -180});
    let usage = tab.reply(usage).await?["usage"].take();
    assert_eq!(usage["days"].as_array().map(Vec::len), Some(29));
    assert_eq!(usage["agents"], json!([]));
    assert_eq!(usage["cachedShare"], Value::Null);
    let wrong = json!({"type": "usage", "month": "2000-13", "offset": 0});
    assert!(tab.refused(wrong).await?.contains("month"));
    running.server.shutdown().await;
    Ok(())
}
