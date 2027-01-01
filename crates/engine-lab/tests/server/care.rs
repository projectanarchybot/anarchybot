//! What keeps the server well: keys of other programs, and going back to a moment.

use std::time::{SystemTime, UNIX_EPOCH};

use tokio::time::sleep;

use super::{moving::download, *};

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
    let old = running.cookie.clone();
    let back = json!({"type": "goBack", "at": moment});
    let running = started_again(running, &mut tab, back).await?;

    // All enter again.
    let session = running.get("/session", &[("Cookie", &old)]).await?;
    assert_eq!(session.status, 401);
    let mut tab = running.tab().await?;
    only_what_was_said_before(&mut tab).await?;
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

/// A tool no bot uses and that was never signed in is no problem to tell of.
#[tokio::test]
async fn the_repair_says_how_each_thing_stands_and_leaves_what_is_fine() -> Result<()> {
    let Team {
        running, mut tab, ..
    } = Team::start().await?;

    // Nina runs on Claude, and nobody signed in yet.
    let run = repaired(&mut tab).await?;
    assert_eq!(state_of(&run, "claude").as_deref(), Some("needs"), "{run}");
    assert_eq!(state_of(&run, "codex"), None, "{run}");

    fs::write(running.folders.root.path().join("claude.signed-in"), "")?;
    let run = repaired(&mut tab).await?;
    assert_eq!(state_of(&run, "database").as_deref(), Some("fine"), "{run}");
    assert_eq!(state_of(&run, "claude").as_deref(), Some("fine"), "{run}");
    assert_ne!(state_of(&run, "copy").as_deref(), Some("needs"), "{run}");
    // Nothing is looked at of what this server does not have.
    for absent in ["codex", "internet", "clock", "certificate"] {
        assert_eq!(state_of(&run, absent), None, "{run}");
    }
    assert!(run["tookMs"].is_u64(), "{run}");
    running.server.shutdown().await;
    Ok(())
}

/// Runs the repair to its end.
async fn repaired(tab: &mut Tab) -> Result<Value> {
    let mut run = care(tab, json!({"type": "fix"})).await?;
    timeout(PATIENCE, async {
        while run["running"] == true {
            sleep(Duration::from_millis(50)).await;
            run = care(tab, json!({"type": "fixing"})).await?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    Ok(run)
}

/// How a part of the server stands in a repair, if it was looked at.
fn state_of(run: &Value, part: &str) -> Option<String> {
    let found = run["found"].as_array()?;
    let one = found.iter().find(|one| one["part"] == part)?;
    Some(one["state"].as_str().unwrap_or_default().to_owned())
}

/// Asks what makes the server start again, and gives the one that started.
async fn started_again(running: Running, tab: &mut Tab, command: Value) -> Result<Running> {
    let asked = running.server.restart_asked();
    tab.done(command).await?;
    timeout(PATIENCE, asked).await?;
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    Running::over(folders, PING_EVERY).await
}

/// Of the two said, the one before the point gone back to is there, and the one after is not.
async fn only_what_was_said_before(tab: &mut Tab) -> Result<()> {
    let workspace = tab
        .workspace_where(|it| it["conversations"].is_array())
        .await?;
    let titles = workspace["conversations"].to_string();
    assert!(titles.contains("echo Antes"), "{titles}");
    assert!(!titles.contains("echo Depois"), "{titles}");
    Ok(())
}

#[tokio::test]
async fn a_locked_copy_is_taken_out_brought_back_and_gone_back_to() -> Result<()> {
    let mut team = Team::start().await?;
    team.answered("echo Antes").await?;
    let password = "uma senha guardada";
    let question = json!({"type": "downloadCopy", "password": password});
    let given = care(&mut team.tab, question).await?;
    let address = given["address"].as_str().context("no address")?;
    let (status, head, copy) = download(&team.running, address).await?;
    assert_eq!(status, 200, "{head}");
    assert!(head.contains(".anbcopy\""), "{head}");
    team.answered("echo Depois").await?;

    let sent = team.running.changing("POST", "/own-copy", &copy).await?;
    assert_eq!(sent.status, 201);
    let wrong = json!({"type": "openCopy", "password": "outra"});
    let shut = care(&mut team.tab, wrong).await?;
    assert_eq!(shut["why"], "wrongPassword", "{shut}");
    let right = json!({"type": "openCopy", "password": password});
    let ahead = care(&mut team.tab, right).await?;
    assert!(ahead["messages"].as_i64() > Some(0), "{ahead}");

    let Team {
        running, mut tab, ..
    } = team;
    let back = json!({"type": "goBackOpened"});
    let running = started_again(running, &mut tab, back).await?;
    let mut tab = running.tab().await?;
    only_what_was_said_before(&mut tab).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn looking_after_itself_is_asked_and_kept_over_the_wire() -> Result<()> {
    let Team { mut tab, .. } = Team::start().await?;

    let off = care(&mut tab, json!({"type": "careAlone"})).await?;
    assert_eq!(off, json!({"on": false, "space": false}));
    let on = care(
        &mut tab,
        json!({"type": "setCareAlone", "on": true, "space": true}),
    )
    .await?;
    assert_eq!(on, json!({"on": true, "space": true}));
    let tools = care(&mut tab, json!({"type": "toolsInDay"})).await?;
    assert_eq!(tools["on"], true);
    // A card that was never prepared cannot be touched.
    tab.refused(json!({"type": "answerCard", "id": "none", "yes": true}))
        .await?;
    Ok(())
}
