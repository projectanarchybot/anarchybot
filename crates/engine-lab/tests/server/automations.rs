//! The newer parts of the automations through the socket: what would have happened, what a run did
//! and taking it back once, and the places a person marks.

use rusqlite::Connection;

use super::{people::Joined, *};

fn automation(event: &str, agent: &str, task: &str) -> Value {
    json!({
        "id": new_id(), "name": "Aviso", "event": event,
        "steps": [{"agentId": agent, "task": task, "wait": false}],
        "ask": "outside", "on": true
    })
}

async fn past(tab: &mut Tab, automation: &Value) -> Result<Value> {
    let command = json!({"type": "automationPast", "automation": automation});
    tab.reply_to(command, "automationPast").await
}

async fn automations(tab: &mut Tab) -> Result<Value> {
    let command = json!({"type": "automations"});
    tab.reply_to(command, "automations").await
}

async fn saved(tab: &mut Tab, item: Value) -> Result<Value> {
    let command = json!({"type": "saveItem", "item": item});
    tab.reply_to(command, "item").await
}

async fn titles(tab: &mut Tab) -> Result<Vec<String>> {
    let items = tab.reply_to(json!({"type": "items"}), "items").await?;
    let items = items.as_array().context("no list")?;
    let title = |item: &Value| item["title"].as_str().map(str::to_owned);
    let mut titles: Vec<_> = items.iter().filter_map(title).collect();
    titles.sort();
    Ok(titles)
}

#[tokio::test]
async fn each_person_sees_only_their_own_past() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let nina = owner.new_agent("Nina").await?;
    let ended = automation("bot_done", &nina, "echo ok");
    let talk = new_id();
    let mut view = View::default();
    let frames = bia.done(create(&talk, &nina, "echo da Bia")).await?;
    view.take_all(&talk, &frames);
    bia.read_until(&talk, &mut view, |view| view.is_whole(2))
        .await?;

    let seen = async {
        loop {
            let found = past(&mut bia, &ended).await?;
            if found["total"] == 1 {
                return anyhow::Ok(found);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let found = timeout(PATIENCE, seen).await??;

    assert_eq!(
        (&found["would"], &found["entries"][0]["verdict"]),
        (&json!(1), &json!("would"))
    );
    assert_eq!(past(&mut owner, &ended).await?["total"], 0);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_run_is_taken_back_once_and_wakes_nothing() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let old = saved(&mut tab, json!({"kind": "task", "title": "Antiga"})).await?;
    let made =
        json!({"items": [{"kind": "task", "title": "Nova"}, {"kind": "task", "title": "Outra"}]});
    let gone = json!({"ids": [old["id"]]});
    let task = format!("all tool things_put {made} && tool things_remove {gone}");
    let automation = automation("item_made", &nina, &task);
    tab.done(json!({"type": "putAutomation", "automation": automation}))
        .await?;
    saved(&mut tab, json!({"kind": "task", "title": "Gatilho"})).await?;
    let ran = async {
        loop {
            let kept = automations(&mut tab).await?;
            if kept["list"][0]["runs"][0]["state"] == "done" {
                return anyhow::Ok(());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(PATIENCE, ran).await??;
    assert_eq!(titles(&mut tab).await?, ["Gatilho", "Nova", "Outra"]);
    let id = &automation["id"];
    let asked = json!({"type": "automationRuns", "id": id});
    let runs = tab.reply_to(asked.clone(), "automationRuns").await?;
    let entries = runs[0]["entries"].as_array().context("nothing done")?;
    assert_eq!(entries.len(), 3, "{runs}");
    // Changed by hand since, so it stays.
    let items = tab.reply_to(json!({"type": "items"}), "items").await?;
    let other = items
        .as_array()
        .and_then(|all| all.iter().find(|one| one["title"] == "Outra"))
        .context("no item")?;
    saved(
        &mut tab,
        json!({"id": other["id"], "title": "Outra, minha"}),
    )
    .await?;

    let undo = json!({"type": "undoRun", "id": id, "run": runs[0]["seq"]});
    let left = tab.reply_to(undo.clone(), "runLeft").await?;

    assert_eq!(left.as_array().map(Vec::len), Some(1), "{left}");
    assert_eq!(left[0]["back"], "changed");
    assert_eq!(
        titles(&mut tab).await?,
        ["Antiga", "Gatilho", "Outra, minha"]
    );
    let again = tab.refused(undo).await?;
    assert!(again.contains("already"), "{again}");
    let runs = tab.reply_to(asked, "automationRuns").await?;
    assert!(runs[0]["undoneAt"].is_i64(), "{runs}");
    running.server.shutdown().await;
    let database = Connection::open(running.folders.root.path().join("data/anarchy.db"))?;
    let sql = "SELECT count(*) FROM automation_runs";
    let noted: i64 = database.query_row(sql, [], |row| row.get(0))?;
    assert_eq!(noted, 1);
    Ok(())
}

#[tokio::test]
async fn places_are_of_whoever_marked_them() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let place = |latitude: f64| json!({"type": "markPlace", "name": "Casa", "latitude": latitude, "longitude": -34.9});
    bia.done(place(-8.05)).await?;
    let here =
        json!({"type": "reportPosition", "latitude": -8.05, "longitude": -34.9, "accuracy": 12.0});
    bia.done(here).await?;
    owner.refused(place(200.0)).await?;

    let of_bia = automations(&mut bia).await?["places"].clone();
    assert_eq!(of_bia[0]["name"], "Casa");
    assert_eq!(automations(&mut owner).await?["places"], json!([]));
    let removal = json!({"type": "removePlace", "id": of_bia[0]["id"]});
    owner.done(removal.clone()).await?;
    assert_eq!(automations(&mut bia).await?["places"], of_bia);
    bia.done(removal).await?;
    assert_eq!(automations(&mut bia).await?["places"], json!([]));
    running.server.shutdown().await;
    Ok(())
}
