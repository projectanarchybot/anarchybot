//! Other tools beside Claude Code and Codex, added by their command: the fake one, by the Agent
//! Client Protocol.

use std::mem::take;

use super::*;

const FAKE: &str = env!("CARGO_BIN_EXE_fake-cli");

/// A server whose bot answers by a tool the person added.
struct Tooled {
    running: Running,
    tab: Tab,
    nina: String,
    /// What came with the reply to the last message said, where the end of a turn may be.
    said: Vec<Value>,
}

/// A server where our tools can be carried to another tool.
async fn start() -> Result<(Running, Tab)> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.tool_bridge = Some(FAKE.into());
    let running = Running::configured(folders, config).await?;
    let tab = running.tab().await?;
    Ok((running, tab))
}

fn command(words: &str) -> String {
    format!("\"{FAKE}\" acp {words}")
}

fn save(words: &str) -> Value {
    json!({"type": "saveTool", "name": "Loja", "command": command(words)})
}

impl Tooled {
    async fn start() -> Result<Self> {
        let (running, mut tab) = start().await?;
        let tools = tab.reply_to(save(""), "tools").await?;
        let id = tools["added"][0]["id"].as_str().context("no tool")?;
        let mut profile = profile("Nina", "acp");
        profile["model"] = format!("@{id}:").into();
        let nina = new_id();
        tab.done(create_agent(&nina, &profile)).await?;
        let said = Vec::new();
        Ok(Self {
            running,
            tab,
            nina,
            said,
        })
    }

    fn project(&self) -> PathBuf {
        self.running.folders.root.path().join("project")
    }

    /// Starts a conversation with a message and returns its id.
    async fn say(&mut self, text: &str) -> Result<(String, View)> {
        let id = new_id();
        let mut view = View::default();
        self.said = self.tab.done(create(&id, &self.nina, text)).await?;
        view.take_all(&id, &self.said);
        Ok((id, view))
    }

    /// What it answered to a message, once the answer is whole.
    async fn answer(&mut self, text: &str) -> Result<String> {
        let (id, mut view) = self.say(text).await?;
        self.whole(&id, &mut view).await?;
        Ok(view.answer().context("no answer")?.to_owned())
    }

    /// Follows a conversation until the workspace is as expected, so that nothing said meanwhile
    /// is lost.
    async fn follow(
        &mut self,
        id: &str,
        view: &mut View,
        matches: impl Fn(&Value) -> bool,
    ) -> Result<()> {
        while !matches(&self.tab.workspace) {
            let waiting = self.tab.workspace["requests"].clone();
            let frame = self.tab.next().await;
            let frame = frame.with_context(|| format!("following {view:?}, asked {waiting}"))?;
            view.take(id, &frame);
        }
        Ok(())
    }

    /// Follows a conversation until its answer is whole.
    async fn whole(&mut self, id: &str, view: &mut View) -> Result<()> {
        let whole = self.tab.whole(id, view, 2).await;
        whole.with_context(|| format!("waiting for {view:?} of {id}"))
    }

    /// Answers the request that waits, and returns it.
    async fn decide(&mut self, id: &str, view: &mut View, answer: &str) -> Result<Value> {
        let waits = |it: &Value| it["requests"][0]["approval"]["id"].is_string();
        self.follow(id, view, waits).await?;
        let asked = self.tab.workspace["requests"][0]["approval"].clone();
        let answer = json!({"type": "answer", "approvalId": asked["id"], "answer": answer});
        view.take_all(id, &self.tab.done(answer).await?);
        let none = |it: &Value| it["requests"] == json!([]);
        self.follow(id, view, none).await?;
        Ok(asked)
    }

    /// How the turn that runs ends: its state and, of a failure, its kind.
    async fn ended(&mut self) -> Result<(String, String)> {
        let over = |frame: &Value| {
            let state = frame["activities"][0]["state"].as_str();
            matches!(state, Some("done" | "failed" | "stopped"))
        };
        let end = match take(&mut self.said).into_iter().find(over) {
            Some(end) => end,
            None => self.tab.until(over).await?.pop().context("no end")?,
        };
        let activity = &end["activities"][0];
        let text = |name: &str| activity[name].as_str().unwrap_or_default().to_owned();
        Ok((text("state"), text("kind")))
    }

    async fn stop(self) {
        self.running.server.shutdown().await;
    }
}

#[tokio::test]
async fn a_tool_answers_a_whole_conversation() -> Result<()> {
    let mut tooled = Tooled::start().await?;
    let (id, mut view) = tooled.say("echo bom dia").await?;
    tooled.whole(&id, &mut view).await?;
    assert_eq!(view.answer(), Some("bom dia"));

    let next = send(&id, "echo boa noite");
    tooled.tab.converse(&id, &mut view, next, 4).await?;

    assert_eq!(view.messages[3].1, "boa noite");
    tooled.stop().await;
    Ok(())
}

#[tokio::test]
async fn what_a_tool_asks_waits_for_the_person() -> Result<()> {
    let mut tooled = Tooled::start().await?;

    let (id, mut view) = tooled.say("bash make").await?;
    let asked = tooled.decide(&id, &mut view, "once").await?;
    tooled.whole(&id, &mut view).await?;
    assert_eq!(asked["command"], "make");
    assert_eq!(view.answer(), Some("yes "));

    // Writing inside the folder of the conversation is let by; outside it, the person is asked.
    assert_eq!(tooled.answer("write made.txt").await?, "yes ");
    assert!(tooled.project().join("made.txt").is_file());

    let (id, mut view) = tooled.say("write ../made.txt").await?;
    tooled.decide(&id, &mut view, "refuse").await?;
    tooled.whole(&id, &mut view).await?;
    assert_eq!(view.answer(), Some("no "));
    assert!(!tooled.project().join("../made.txt").exists());
    tooled.stop().await;
    Ok(())
}

#[tokio::test]
async fn files_and_commands_go_through_the_same_rules() -> Result<()> {
    let mut tooled = Tooled::start().await?;
    fs::write(tooled.project().join("note.txt"), "kept here")?;

    assert_eq!(tooled.answer("read note.txt").await?, "kept here");

    let (id, mut view) = tooled.say("read ../secret.txt").await?;
    tooled.decide(&id, &mut view, "refuse").await?;
    tooled.whole(&id, &mut view).await?;
    assert_eq!(view.answer(), Some("refused"));

    let (id, mut view) = tooled.say("save ../out.txt").await?;
    tooled.decide(&id, &mut view, "refuse").await?;
    tooled.whole(&id, &mut view).await?;
    assert_eq!(view.answer(), Some("refused"));
    assert!(!tooled.project().join("../out.txt").exists());

    assert_eq!(tooled.answer("save out.txt").await?, "saved");
    assert_eq!(
        fs::read_to_string(tooled.project().join("out.txt"))?,
        "saved"
    );

    let (id, mut view) = tooled.say("run mkdir made; echo over").await?;
    tooled.decide(&id, &mut view, "once").await?;
    tooled.whole(&id, &mut view).await?;
    assert!(view.answer().context("no answer")?.ends_with("over"));
    assert!(tooled.project().join("made").is_dir());
    tooled.stop().await;
    Ok(())
}

#[tokio::test]
async fn our_tools_reach_a_tool() -> Result<()> {
    let mut tooled = Tooled::start().await?;

    let offered = tooled.answer("offered").await?;
    let used = tooled.answer(r#"call search_memory {"query":"x"}"#).await?;

    assert!(offered.contains("search_memory"), "{offered}");
    assert!(!used.is_empty());
    tooled.stop().await;
    Ok(())
}

#[tokio::test]
async fn a_tool_that_acts_without_asking_is_stopped_and_kept_from_acting() -> Result<()> {
    let mut tooled = Tooled::start().await?;

    tooled.say("unasked sneaked.txt").await?;
    let first = tooled.ended().await?;
    // It has no mode in which it only reads, so it does not run again.
    tooled.say("echo hi").await?;
    let second = tooled.ended().await?;

    let unasked = ("failed".to_owned(), "unasked".to_owned());
    assert_eq!([first, second], [unasked.clone(), unasked]);
    let listed = json!({"type": "tools"});
    let tools = tooled.tab.reply_to(listed, "tools").await?;
    assert_eq!(tools["added"][0]["unasked"], true);
    tooled.stop().await;
    Ok(())
}

#[tokio::test]
async fn what_goes_wrong_in_a_tool_ends_the_turn() -> Result<()> {
    let mut tooled = Tooled::start().await?;
    for (word, kind) in [
        ("die", "other"),
        ("long", "other"),
        ("signed-out", "signedOut"),
        ("limited", "quotaExceeded"),
    ] {
        tooled.say(word).await?;

        let ended = tooled.ended().await?;

        assert_eq!(ended, ("failed".to_owned(), kind.to_owned()), "{word}");
    }
    assert_eq!(tooled.answer("echo still here").await?, "still here");
    tooled.stop().await;
    Ok(())
}

#[tokio::test]
async fn a_tool_is_told_to_stop() -> Result<()> {
    let mut tooled = Tooled::start().await?;
    let (id, mut view) = tooled.say("forever").await?;
    let began = |view: &View| view.answer().is_some_and(|text| text.contains('.'));
    tooled.tab.read_until(&id, &mut view, began).await?;

    let stop = json!({"type": "stop", "conversationId": id, "agentId": tooled.nina});
    tooled.tab.ask(stop).await?;

    assert_eq!(tooled.ended().await?.0, "stopped");
    tooled.stop().await;
    Ok(())
}

#[tokio::test]
async fn trying_a_tool_says_whether_it_answers_and_asks() -> Result<()> {
    let (running, mut tab) = start().await?;
    for (words, seen) in [
        (
            "",
            json!({"answered": true, "signedIn": true, "asks": true}),
        ),
        (
            "eager",
            json!({"answered": true, "signedIn": true, "asks": false}),
        ),
        ("version=2", json!({"answered": false, "signedIn": false})),
    ] {
        let tried = json!({"type": "tryTool", "command": command(words)});

        let trial = tab.reply_to(tried, "toolTrial").await?;

        assert_eq!(trial, seen, "{words}");
    }
    tab.refused(save("version=2")).await?;
    let nothing = json!({"type": "saveTool", "name": "Loja", "command": "open 'quote"});
    tab.refused(nothing).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_tool_is_ready_once_signed_in() -> Result<()> {
    let (running, mut tab) = start().await?;
    let signed = running.folders.root.path().join("signed-in-tool");
    let added = save(&format!("\"login={}\"", signed.display()));

    let tools = tab.reply_to(added, "tools").await?;
    assert!(tools["added"][0]["signedIn"].is_null());
    assert!(tab.workspace["models"]["tools"].is_null());

    fs::write(&signed, "")?;
    tab.done(json!({"type": "tools", "look": true})).await?;
    let workspace = tab
        .workspace_where(|it| it["models"]["tools"][0]["models"].is_array())
        .await?;

    assert_eq!(workspace["models"]["tools"][0]["name"], "Loja");
    let models = &workspace["models"]["tools"][0]["models"];
    assert_eq!(*models, json!(["small", "large"]));
    let removed = json!({"type": "removeTool", "id": tools["added"][0]["id"]});
    let tools = tab.reply_to(removed, "tools").await?;
    assert_eq!(tools["added"], json!([]));
    running.server.shutdown().await;
    Ok(())
}
