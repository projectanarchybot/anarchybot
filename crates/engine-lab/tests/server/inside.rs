//! What is inside a conversation: pinned messages, a question apart, what a person chose of a
//! bot, its folders and tables, and the model changed from it.

use super::{people::Joined, *};

/// What a command told every tab, which may come before its reply or after it.
async fn telling(tab: &mut Tab, command: Value, matches: impl Fn(&Value) -> bool) -> Result<Value> {
    let mut frames = tab.done(command).await?;
    if !frames.iter().any(&matches) {
        frames = tab.until(&matches).await?;
    }
    frames
        .into_iter()
        .find(|frame| matches(frame))
        .context("not told")
}

fn pin(conversation: &str, message: &str, pinned: bool) -> Value {
    json!({"type": "pin", "conversationId": conversation, "messageId": message, "pinned": pinned})
}

#[tokio::test]
async fn what_is_pinned_is_listed_and_goes_with_its_conversation() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, view) = team.answered("echo na quinta").await?;
    let answer = view.messages[1].0.clone();

    assert_eq!(
        team.tab.refusal(pin(&id, &new_id(), true)).await?.1,
        "missing"
    );
    let pins_told = |frame: &Value| frame["type"] == "pins";
    let told = telling(&mut team.tab, pin(&id, &answer, true), pins_told).await?;
    assert_eq!(told["messageIds"], json!([answer]));
    // Twice, as after a connection that fell, it is there once.
    team.tab.done(pin(&id, &answer, true)).await?;
    let list = json!({"type": "pins", "conversationId": id});
    let pins = team.tab.reply_to(list.clone(), "pins").await?;
    assert_eq!(pins.as_array().map(Vec::len), Some(1), "{pins}");
    assert_eq!(pins[0]["text"], "na quinta");

    team.tab.done(pin(&id, &answer, false)).await?;
    let pins = team.tab.reply_to(list.clone(), "pins").await?;
    assert_eq!(pins, json!([]));

    team.tab.done(pin(&id, &answer, true)).await?;
    let remove = json!({"type": "removeConversation", "conversationId": id});
    team.tab.done(remove).await?;
    assert_eq!(
        team.tab.refusal(pin(&id, &answer, true)).await?.1,
        "missing"
    );
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_question_apart_reads_the_conversation_and_stays_out_of_it() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, _) = team.answered("echo o azul").await?;
    // Asked while the bot works, which goes on.
    team.tab.done(send(&id, "slow")).await?;

    let ask = |question: &str, apart: &str| json!({"type": "askApart", "id": apart, "conversationId": id, "text": question});
    let first = new_id();
    let one = team.tab.ask(ask("qual a cor", &first)).await?;
    let other = team.tab.ask(ask("e o tom", &new_id())).await?;
    let mut answers = HashMap::new();
    while answers.len() < 2 {
        let frame = team.tab.next().await?;
        for request in [one, other] {
            if frame["request"] == request {
                answers.insert(request, frame["aside"]["text"].clone());
            }
        }
    }
    let heard = answers[&one].as_str().context("no answer")?;
    assert!(heard.contains("qual a cor"), "{heard}");
    // Sent again, as after a connection that fell, it has the same answer and is not asked anew.
    let again = team
        .tab
        .reply_to(ask("outra coisa", &first), "aside")
        .await?;
    assert_eq!(again["text"], heard);
    let again = team.running.tab().await?;
    let listed = again.workspace["conversations"].as_array().map(Vec::len);
    assert_eq!(listed, Some(1));

    let keep = json!({"type": "keepApart", "id": first});
    let asked =
        |frame: &Value| frame["type"] == "message" && frame["message"]["text"] == "qual a cor";
    telling(&mut team.tab, keep.clone(), asked).await?;
    // Once put there, it is no longer held.
    assert_eq!(team.tab.refusal(keep).await?.1, "invalid");
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_table_takes_rows_up_to_its_limit_and_leaves_as_a_sheet() -> Result<()> {
    let mut team = Team::start().await?;
    let table = new_id();
    let put = json!({"type": "putTable", "id": table, "agentId": team.nina, "name": "Contas 🎉",
        "columns": [{"name": "Ação", "kind": "text"},
            {"name": "Valor", "kind": "money", "currency": "BRL"}]});
    team.tab.done(put).await?;
    let rows = |values: Vec<Value>| json!({"type": "putRows", "tableId": table, "rows": values});
    let odd = json!({"values": [[0, "=1+1 \"ç\""], [1, "12,50"]]});
    team.tab.done(rows(vec![odd])).await?;
    let wrong = json!({"values": [[1, "muito"]]});
    assert_eq!(team.tab.refusal(rows(vec![wrong])).await?.1, "invalid");

    let csv = json!({"type": "tableCsv", "id": table, "language": "pt"});
    let file = team.tab.reply_to(csv, "csv").await?;
    let text = file["text"].as_str().context("no text")?;
    assert!(text.contains("\"'=1+1 \"\"ç\"\"\",\"12.50\""), "{text}");

    let many = vec![json!({"values": [[0, "x"]]}); 500];
    for _ in 0..9 {
        team.tab.done(rows(many.clone())).await?;
    }
    // One row is there already, so these no longer fit, and none of them is kept.
    assert_eq!(team.tab.refusal(rows(many)).await?.1, "noRoom");
    let asked = json!({"type": "table", "id": table});
    let held = team.tab.reply_to(asked, "table").await?;
    assert_eq!(held["rows"].as_array().map(Vec::len), Some(4501));
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn folders_are_kept_as_where_they_are_and_notices_as_chosen() -> Result<()> {
    let mut team = Team::start().await?;
    let root = canonicalize(team.running.folders.root.path())?;
    let folders = |folders: &[PathBuf]| json!({"type": "setBotFolders", "agentId": team.nina, "folders": folders});
    let gone = folders(&[root.join("gone")]);
    assert_eq!(team.tab.refusal(gone).await?.1, "folder");
    let around = root.join("web").join("..").join("project");
    team.tab.done(folders(&[around])).await?;
    let about =
        |about: &str| json!({"type": "setNoticeChoice", "agentId": team.nina, "about": about});
    team.tab.done(about("waiting")).await?;

    let rules = json!({"type": "botRules", "agentId": team.nina});
    let held = team.tab.reply_to(rules.clone(), "botRules").await?;
    assert_eq!(held, json!({"folders": ["~/project"], "about": "waiting"}));

    // Gone afterwards, it is still the one the bot is kept to: nothing else opens to it.
    fs::remove_dir_all(root.join("project"))?;
    team.tab.done(about("all")).await?;
    let held = team.tab.reply_to(rules, "botRules").await?;
    assert_eq!(held, json!({"folders": ["~/project"], "about": "all"}));
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn another_program_still_knows_what_was_said() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, mut view) = team.answered("echo o azul").await?;
    let change = json!({"type": "setModel", "agentId": team.nina, "engine": "codex",
        "model": "gpt-fake", "care": "careful", "conversationId": id});
    let changes = |frame: &Value| frame["type"] == "modelChanges";
    let told = telling(&mut team.tab, change.clone(), changes).await?;
    assert_eq!(told["modelChanges"][0]["model"], "gpt-fake");
    let changed = |agent: &Value| agent["engine"] == "codex" && agent["model"] == "gpt-fake";
    team.tab
        .workspace_where(|it| {
            it["agents"]
                .as_array()
                .is_some_and(|all| all.iter().any(changed))
        })
        .await?;
    // The same again changes nothing, and nothing more is told.
    let frames = team.tab.done(change).await?;
    assert!(frames.iter().all(|frame| frame["type"] != "modelChanges"));

    let again = send(&id, "recite");
    team.tab.converse(&id, &mut view, again, 4).await?;
    let heard = &view.messages[3].1;
    assert!(heard.contains("o azul"), "{heard}");
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_a_person_does_not_see_or_use_answers_nothing_inside_it() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    // What Bia keeps to themselves.
    let dora = bia.new_agent("Dora").await?;
    let (table, conversation) = (new_id(), new_id());
    let columns = json!([{"name": "y", "kind": "text"}]);
    bia.done(
        json!({"type": "putTable", "id": table, "agentId": dora, "name": "x", "columns": columns}),
    )
    .await?;
    let said = written("echo ok");
    let create = json!({"type": "create", "conversationId": conversation, "agentIds": [dora],
        "message": said});
    bia.done(create).await?;
    let message = said["id"].as_str().context("no id")?;
    bia.done(pin(&conversation, message, true)).await?;

    for asked in [
        json!({"type": "table", "id": table}),
        json!({"type": "removeRows", "tableId": table, "ids": [1]}),
    ] {
        assert_eq!(owner.refusal(asked.clone()).await?.1, "missing", "{asked}");
    }
    // Not even how many are pinned.
    let pins = json!({"type": "pins", "conversationId": conversation});
    assert_eq!(owner.reply_to(pins, "pins").await?, json!([]));
    let tables = json!({"type": "tables", "agentId": dora});
    assert_eq!(owner.reply_to(tables, "tables").await?, json!([]));

    // A bot of the owner that Bia does not use is not changed from anywhere.
    let nina = owner.new_agent("Nina").await?;
    owner
        .done(json!({"type": "setBotPeople", "agentId": nina, "audience": "mine", "people": []}))
        .await?;
    let model = json!({"type": "setModel", "agentId": nina, "engine": "claude", "model": "haiku", "care": "fast"});
    assert_eq!(bia.refusal(model).await?.1, "missing");
    running.server.shutdown().await;
    Ok(())
}
