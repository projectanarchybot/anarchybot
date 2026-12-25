//! How the server is, and what it says when it was not well: after a fall, to the address that
//! waits for it, to who keeps it by numbers and to who saw an error.

use rusqlite::Connection;
use tokio::time::sleep;

use super::{
    between::Process,
    care::care,
    notices::{away, subscribe},
    *,
};

async fn checkup(tab: &mut Tab) -> Result<Value> {
    care(tab, json!({"type": "checkup"})).await
}

#[tokio::test]
async fn after_being_killed_it_says_once_from_when_to_when_it_was_away() -> Result<()> {
    let (fake, mut team) = away().await?;
    team.tab.settings(subscribe(&fake.endpoint("ok"))).await?;
    let Running {
        server, folders, ..
    } = team.running;
    server.shutdown().await;
    let folders = Process::over(folders).await?.kill().await?;

    let running = Running::over(folders, PING_EVERY).await?;

    fake.first_push("ok").await?;
    let mut tab = running.tab().await?;
    let fall = checkup(&mut tab).await?["server"]["fall"].clone();
    let (from, to) = (fall["from"].as_i64(), fall["to"].as_i64());
    assert!(from.is_some() && from <= to, "{fall}");

    // A stop that was asked for is not a fall.
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    let running = Running::over(folders, PING_EVERY).await?;
    let mut tab = running.tab().await?;
    assert_eq!(checkup(&mut tab).await?["server"]["fall"], fall);
    assert_eq!(fake.pushed("ok").len(), 1);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_address_that_waits_is_called_with_nothing_and_is_never_inside() -> Result<()> {
    let (fake, mut team) = away().await?;
    let set = |address: Value| json!({"type": "setAwayAddress", "address": address});
    for inside in [
        "http://127.0.0.1:1/a",
        "http://localhost/a",
        "http://192.168.0.1/a",
        "file:///etc/passwd",
    ] {
        team.tab.refused(set(json!(inside))).await?;
    }

    let address = format!("{}/ping", fake.origin());
    let told = care(&mut team.tab, set(json!(address))).await?;

    assert_eq!(told["server"]["away"], json!(address));
    let came_with = fake.called("ping", 1).await?.to_string();
    assert!(
        !came_with.contains("cookie") && !came_with.contains("authorization"),
        "{came_with}"
    );
    let told = care(&mut team.tab, set(Value::Null)).await?;
    assert!(told["server"]["away"].is_null(), "{told}");
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn tidying_waits_for_the_bots_and_keeps_what_was_said() -> Result<()> {
    let mut team = Team::start().await?;
    let tidy = json!({"type": "repair", "check": "tidy"});
    let id = new_id();
    let mut view = View::default();
    let began = team.tab.done(create(&id, &team.nina, "nap 2000")).await?;
    view.take_all(&id, &began);

    // What is told of the answer meanwhile is kept too.
    let frames = team.tab.answered(tidy.clone()).await?;
    view.take_all(&id, &frames);

    let reply = frames.last().context("no reply")?;
    assert_eq!(reply["reason"], "busy", "{reply}");
    team.tab
        .read_until(&id, &mut view, |view| {
            view.messages.len() == 2 && !view.messages[1].2
        })
        .await?;
    // The turn is put away a moment after the answer closes.
    timeout(PATIENCE, async {
        loop {
            let frames = team.tab.answered(tidy.clone()).await?;
            if frames.last().is_some_and(|reply| reply["error"].is_null()) {
                return anyhow::Ok(());
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await??;
    let (_, after) = team.answered("echo depois").await?;
    assert_eq!(after.messages.len(), 2);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn numbers_for_a_program_come_only_when_on_and_with_their_key() -> Result<()> {
    let mut team = Team::start().await?;
    let set = |on: bool| json!({"type": "setFigures", "on": on});
    assert_eq!(team.running.get("/figures", &[]).await?.status, 404);

    let made = care(&mut team.tab, set(true)).await?;
    let key = made["key"].as_str().context("no key")?;
    let bearer = format!("Bearer {key}");
    let authorized = [("Authorization", bearer.as_str())];
    team.tab.done(json!({"type": "rules"})).await?;
    team.tab.done(json!({"type": "rules"})).await?;

    let wrong = [("Authorization", "Bearer wrong")];
    assert_eq!(team.running.get("/figures", &wrong).await?.status, 401);
    assert_eq!(team.running.get("/figures", &[]).await?.status, 401);
    let numbers = team.running.get("/figures", &authorized).await?;
    assert_eq!(numbers.status, 200);
    for line in [
        "anarchy_turns_running 0",
        "anarchy_command_seconds_count{kind=\"rules\"}",
        "quantile=\"0.99\"",
    ] {
        assert!(numbers.body.contains(line), "{}", numbers.body);
    }
    care(&mut team.tab, set(false)).await?;
    let gone = team.running.get("/figures", &authorized).await?;
    assert_eq!(gone.status, 404);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_error_has_a_code_that_the_report_carries_with_no_name_of_anything() -> Result<()> {
    let mut team = Team::start().await?;
    let root = team.running.folders.root.path().to_owned();
    // Something only the server is at fault for.
    Connection::open(root.join("data/anarchy.db"))?
        .execute_batch("ALTER TABLE rules RENAME TO gone")?;

    let frames = team.tab.answered(json!({"type": "rules"})).await?;

    let reply = frames.last().context("no reply")?;
    assert_eq!(reply["reason"], "server", "{reply}");
    let code = reply["code"].as_str().context("no code")?;
    assert_eq!(code.len(), 6, "{code}");
    let report = care(&mut team.tab, json!({"type": "report"})).await?;
    let text = report["text"].as_str().context("no report")?;
    assert!(text.contains(code), "{text}");
    let folder = root.file_name().context("no name")?.to_string_lossy();
    assert!(!text.contains(folder.as_ref()), "{text}");
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_numbers_of_the_server_and_the_room_of_each_bot_are_told() -> Result<()> {
    let mut team = Team::start().await?;
    team.answered("echo oi").await?;

    let server = checkup(&mut team.tab).await?["server"].clone();

    assert!(server["since"].as_i64() > Some(0), "{server}");
    assert_eq!(server["working"], 0, "{server}");
    assert!(server["room"][1].as_u64() > Some(0), "{server}");
    let space = care(&mut team.tab, json!({"type": "space"})).await?;
    assert_eq!(space["bots"][0]["agentId"], json!(team.nina), "{space}");
    assert!(space["bots"][0]["bytes"].as_u64() > Some(0), "{space}");
    team.running.server.shutdown().await;
    Ok(())
}
