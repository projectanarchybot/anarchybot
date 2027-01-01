//! What an app and the server say of the contract they speak, and what is left to one too old.

use super::*;

/// Whether `frame` says all that `pattern` says: what the pattern leaves out is free.
pub(super) fn says(frame: &Value, pattern: &Value) -> bool {
    match pattern {
        Value::Object(fields) => fields.iter().all(|(name, inner)| says(&frame[name], inner)),
        Value::Array(wanted) => frame.as_array().is_some_and(|all| {
            wanted
                .iter()
                .all(|one| all.iter().any(|item| says(item, one)))
        }),
        other => frame == other,
    }
}

/// Plays what an app of `contract` said, as recorded, and waits for what it needs to hear.
async fn replayed(contract: u64) -> Result<()> {
    let recorded =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/server/apps/{contract}.jsonl"));
    let recorded = fs::read_to_string(&recorded)
        .with_context(|| format!("no app of contract {contract} was recorded"))?;
    let running = Running::start().await?;
    let mut tab = running.connect().await?;
    // What came and was not yet waited for.
    let mut came = Vec::new();
    for line in recorded.lines() {
        let step: Value = serde_json::from_str(line)?;
        if step["say"].is_object() {
            tab.say(step["say"].clone()).await?;
            continue;
        }
        let wanted = &step["hear"];
        if let Some(at) = came.iter().position(|frame| says(frame, wanted)) {
            came.remove(at);
            continue;
        }
        loop {
            let frame = tab
                .next()
                .await
                .with_context(|| format!("contract {contract} did not hear {wanted}"))?;
            if says(&frame, wanted) {
                break;
            }
            came.push(frame);
        }
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_apps_of_every_contract_still_taken_are_served() -> Result<()> {
    let running = Running::start().await?;
    let told: Value = serde_json::from_str(&running.get("/contract", &[]).await?.body)?;
    running.server.shutdown().await;
    let number = |name: &str| told[name].as_u64().context("no number");

    for contract in number("least")?..=number("contract")? {
        replayed(contract).await?;
    }
    Ok(())
}

/// What `POST /program/update` answers, asked from this page with this cookie.
async fn asked(running: &Running, cookie: &str, origin: &str) -> Result<u16> {
    let headers = [("Cookie", cookie), ("Origin", origin)];
    let answer = running
        .request("POST", "/program/update", &headers, "")
        .await?;
    Ok(answer.status)
}

/// A server whose releases are of this machine and signed by no key, so nothing is asked outside.
async fn unsigned(contained: bool) -> Result<Running> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.updates = Updates {
        program: None,
        releases: Some("http://127.0.0.1:1".to_owned()),
        keys: Some(String::new()),
        list_keys: Some(String::new()),
        contained,
        managed: false,
        updater: None,
        in_volume: false,
        packaged: None,
        warning: None,
    };
    Running::configured(folders, config).await
}

#[tokio::test]
async fn whoever_has_not_entered_is_told_the_numbers_of_the_contract_alone() -> Result<()> {
    let running = Running::start().await?;

    let answer = running.get("/contract", &[]).await?;

    assert_eq!(answer.status, 200);
    let told: Value = serde_json::from_str(&answer.body)?;
    assert_eq!(told, json!({"contract": 1, "least": 1}));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_app_is_greeted_with_the_version_and_one_too_old_is_refused_but_stays_in() -> Result<()>
{
    let running = Running::start().await?;

    let mut old = running.connect().await?;
    let welcome = old.next().await?;
    old.say(json!({"type": "start", "open": [], "contract": 0, "least": 0}))
        .await?;
    let code = old.closing_code().await?;

    assert_eq!(welcome["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        (&welcome["contract"], &welcome["least"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(code, Some(4426));
    // The session is not lost: an app that says nothing, as before there were numbers, gets in.
    running.tab().await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_the_server_does_not_know_of_is_ignored() -> Result<()> {
    let running = Running::start().await?;
    let newer = json!({"type": "start", "open": [], "contract": 9, "least": 1, "later": {"a": 1}});

    let mut tab = running.tab_with(newer).await?;

    tab.done(json!({"type": "general", "later": true})).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn only_the_owner_on_the_page_of_the_server_asks_to_update_over_http() -> Result<()> {
    let running = unsigned(false).await?;
    let mut owner = running.tab().await?;
    let member = running.joined(&mut owner, "Caio", "member").await?;
    let here = format!("http://{}", running.host);
    let owner = running.cookie.clone();

    assert_eq!(asked(&running, "", &here).await?, 401);
    assert_eq!(asked(&running, &member, &here).await?, 403);
    assert_eq!(
        asked(&running, &owner, "http://elsewhere.example").await?,
        403
    );
    assert_eq!(asked(&running, &owner, &here).await?, 202);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_server_in_a_container_is_not_updated_over_http() -> Result<()> {
    let running = unsigned(true).await?;
    let here = format!("http://{}", running.host);

    let status = asked(&running, &running.cookie, &here).await?;

    assert_eq!(status, 409);
    running.server.shutdown().await;
    Ok(())
}
