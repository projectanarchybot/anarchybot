//! What keeps the server well: keys of other programs, and going back to a moment.

use std::time::{SystemTime, UNIX_EPOCH};

use tokio::time::sleep;

use super::*;

/// What a tab is told in answer to a question about the care of the server.
pub(super) async fn care(tab: &mut Tab, question: Value) -> Result<Value> {
    let frames = tab.done(question).await?;
    Ok(frames.last().context("no reply")?["care"].clone())
}

/// A key for these bots, shown this once.
pub(super) async fn key_for(tab: &mut Tab, bots: &[&str], until: Option<i64>) -> Result<String> {
    let made = care(
        tab,
        json!({"type": "makeAppKey", "name": "Editor", "bots": bots, "until": until}),
    )
    .await?;
    Ok(made["key"].as_str().context("no key")?.to_owned())
}

/// What a program with `key` gets for using one of its tools: the status, and what it reads.
async fn app(
    running: &Running,
    key: &str,
    tool: &str,
    arguments: Value,
) -> Result<(u16, bool, String)> {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}});
    let bearer = format!("Bearer {key}");
    let headers = [
        ("Authorization", bearer.as_str()),
        ("Content-Type", "application/json"),
    ];
    let answer = running
        .request("POST", "/mcp", &headers, body.to_string())
        .await?;
    if answer.status != 200 {
        return Ok((answer.status, false, String::new()));
    }
    let told: Value = serde_json::from_str(&answer.body)?;
    let result = &told["result"];
    let text = result["content"][0]["text"].as_str().context("no text")?;
    Ok((answer.status, result["isError"] == true, text.to_owned()))
}

async fn ask(
    running: &Running,
    key: &str,
    bot: &str,
    message: &str,
) -> Result<(u16, bool, String)> {
    app(running, key, "ask", json!({"bot": bot, "message": message})).await
}

fn millis() -> Result<i64> {
    Ok(i64::try_from(
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis(),
    )?)
}

#[tokio::test]
async fn another_program_asks_with_its_key_and_can_do_nothing_else() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    tab.new_agent("Rui").await?;
    let key = key_for(&mut tab, &[&nina], None).await?;

    let (status, ..) = ask(&running, "anb-wrong", "Nina", "echo oi").await?;
    assert_eq!(status, 401);
    let (_, _, bots) = app(&running, &key, "bots", json!({})).await?;
    assert_eq!(bots, "Nina");
    let (_, failed, said) = ask(&running, &key, "Nina", "echo Resumo pronto").await?;
    assert_eq!((failed, said.as_str()), (false, "Resumo pronto"));
    let (_, failed, said) = ask(&running, &key, "Rui", "echo oi").await?;
    assert!(failed && said.contains("may not ask"), "{said}");
    let (_, failed, said) = ask(&running, &key, "Nina", "use bash make").await?;
    assert!(failed && said.contains("Refused"), "{said}");
    // The key opens nothing but that one address.
    let bearer = format!("Bearer {key}");
    let session = running
        .get("/session", &[("Authorization", &bearer)])
        .await?;
    assert_eq!(session.status, 401);

    let id = care(&mut tab, json!({"type": "appKeys"})).await?["keys"][0]["id"].clone();
    let asks = care(&mut tab, json!({"type": "appAsks", "id": id.clone()})).await?;
    let refused: Vec<_> = asks["asks"]
        .as_array()
        .context("nothing asked")?
        .iter()
        .map(|one| one["refused"] == true)
        .collect();
    // The newest first: the change, the bot that was not of the key, and the answer.
    assert_eq!(refused, [true, true, false], "{asks}");

    care(&mut tab, json!({"type": "removeAppKey", "id": id})).await?;
    let (status, ..) = ask(&running, &key, "Nina", "echo oi").await?;
    assert_eq!(status, 401);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_key_that_ends_while_the_bot_answers_hears_nothing() -> Result<()> {
    let mut team = Team::start().await?;
    let key = key_for(&mut team.tab, &[&team.nina], Some(millis()? + 1500)).await?;

    let (_, failed, said) = ask(&team.running, &key, "Nina", "nap 3000").await?;

    assert!(failed && said.contains("ended"), "{said}");
    let (status, ..) = ask(&team.running, &key, "Nina", "echo oi").await?;
    assert_eq!(status, 401);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn going_back_brings_what_there_was_and_not_who_was_taken_away() -> Result<()> {
    let mut team = Team::start().await?;
    // The changes are kept from the first copy on, which the server makes soon after it starts.
    let moments = team.running.folders.root.path().join("data/moments");
    timeout(PATIENCE, async {
        let begun = || {
            fs::read_dir(&moments).is_ok_and(|files| {
                files
                    .flatten()
                    .any(|file| file.path().extension().is_some_and(|kind| kind == "db"))
            })
        };
        while !begun() {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await?;
    let key = key_for(&mut team.tab, &[&team.nina], None).await?;
    team.answered("echo Antes").await?;
    sleep(Duration::from_millis(20)).await;
    let moment = millis()?;
    sleep(Duration::from_millis(20)).await;
    team.answered("echo Depois").await?;
    let id = care(&mut team.tab, json!({"type": "appKeys"})).await?["keys"][0]["id"].clone();
    care(&mut team.tab, json!({"type": "removeAppKey", "id": id})).await?;
    let trust = json!({"areas": {"files": "looks"}, "apps": {}});
    team.tab
        .done(json!({"type": "setTrust", "agentId": team.nina, "trust": trust}))
        .await?;
    team.tab
        .done(json!({"type": "addRule", "text": "Nada depois das dez"}))
        .await?;

    let Team {
        running,
        mut tab,
        nina,
    } = team;
    let asked = running.server.restart_asked();
    tab.done(json!({"type": "goBack", "at": moment})).await?;
    timeout(PATIENCE, asked).await?;
    let old = running.cookie.clone();
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    let running = Running::over(folders, PING_EVERY).await?;

    // All enter again.
    let session = running.get("/session", &[("Cookie", &old)]).await?;
    assert_eq!(session.status, 401);
    let mut tab = running.tab().await?;
    let workspace = tab
        .workspace_where(|it| it["conversations"].is_array())
        .await?;
    let titles = workspace["conversations"].to_string();
    assert!(titles.contains("echo Antes"), "{titles}");
    assert!(!titles.contains("echo Depois"), "{titles}");
    // What was taken from a bot after that moment is not given back.
    let kept = tab
        .reply_to(json!({"type": "trust", "agentId": nina}), "trust")
        .await?;
    assert_eq!(kept, trust);
    let rules = tab.reply_to(json!({"type": "rules"}), "rules").await?;
    assert_eq!(rules[0]["text"], "Nada depois das dez", "{rules}");
    let moments = care(&mut tab, json!({"type": "moments"})).await?;
    assert_eq!(moments["went"]["failed"], false, "{moments}");
    let (status, ..) = ask(&running, &key, "Nina", "echo oi").await?;
    assert_eq!(status, 401, "a key taken away came back");
    running.server.shutdown().await;
    Ok(())
}
