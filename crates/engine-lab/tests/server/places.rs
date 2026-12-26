//! Where the server is reached from, as the screen asks it, and the other device brought in.

use super::*;

impl Tab {
    pub(super) async fn places(&mut self, command: Value) -> Result<Value> {
        self.reply_to(command, "places").await
    }
}

#[tokio::test]
async fn another_device_enters_once_by_code_or_by_link() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let pair = json!({"type": "pair"});

    let alone = tab.reply_to(pair.clone(), "pairing").await?;
    assert_eq!(alone["seconds"], 300);
    assert!(
        alone["url"].is_null(),
        "no other device reaches it: {alone}"
    );
    let code = alone["code"].as_str().context("no code")?;
    let origin = format!("http://{}", running.host);
    let headers = [
        ("Origin", origin.as_str()),
        ("Content-Type", "application/json"),
    ];
    let body = json!({"code": code}).to_string();
    let entered = running.request("POST", "/session", &headers, &body).await?;
    assert_eq!(entered.status, 204);
    let again = running.request("POST", "/session", &headers, &body).await?;
    assert_eq!(again.status, 401);
    running.server.shutdown().await;

    let running = Running::public().await?;
    let reached = running.tab().await?.reply_to(pair, "pairing").await?;
    let url = reached["url"].as_str().context("no link")?;
    let path = url
        .strip_prefix("https://anarchy.example")
        .context("not the address of the server")?;
    let elsewhere = [("Host", "anarchy.example")];
    let entered = running.get(path, &elsewhere).await?;
    assert_eq!(entered.status, 303);
    assert!(entered.head.contains("; secure"), "{}", entered.head);
    let again = running.get(path, &elsewhere).await?;
    assert_eq!(again.status, 401);
    running.server.shutdown().await;
    Ok(())
}
