//! Steps and requests for permission, as the screen sees them.

use super::*;

#[tokio::test]
async fn a_request_is_shown_answered_and_looked_back_at() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let id = new_id();

    tab.done(create(&id, &nina, "use bash make")).await?;

    // The lists are read side by side: the count may come one telling after the request.
    let workspace = tab
        .workspace_where(|it| {
            it["requests"][0]["approval"]["command"] == "make"
                && it["conversations"][0]["waiting"] == 1
        })
        .await?;
    let request = &workspace["requests"][0];
    assert_eq!(request["conversationId"], id.as_str());
    assert_eq!(request["agentId"], nina.as_str());
    assert_eq!(request["approval"]["kind"], "command");
    assert!(request["projectId"].is_string() && request["title"].is_string());
    let approval_id = request["approval"]["id"].clone();

    let answer = json!({"type": "answer", "approvalId": approval_id, "answer": "once"});
    tab.done(answer).await?;
    tab.until(|frame| frame["type"] == "step" && frame["step"]["status"] == "done")
        .await?;
    tab.workspace_where(|it| it["requests"] == json!([]))
        .await?;

    let frames = tab.done(json!({"type": "answered"})).await?;
    let reply = frames.last().context("no reply")?;
    assert_eq!(reply["answered"][0]["approval"]["answer"], "once");
    assert!(reply["answered"][0]["answeredAt"].is_i64());

    let frames = tab
        .done(json!({"type": "setLimit", "limitUsd": 25}))
        .await?;
    let reply = frames.last().context("no reply")?;
    assert_eq!(reply["settings"]["limitUsd"], 25.0);
    tab.workspace_where(|it| it["spend"]["limitUsd"] == 25.0)
        .await?;
    running.server.shutdown().await;
    Ok(())
}
