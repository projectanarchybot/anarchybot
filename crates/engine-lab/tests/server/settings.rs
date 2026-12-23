//! Accounts, API keys and secrets.

use std::fs;

use engine_lab::FakeMcp;

use super::*;

const KEY: &str = "sk-test-0123456789abcdef";

impl Tab {
    /// The settings a command answers with.
    pub(super) async fn settings(&mut self, command: Value) -> Result<Value> {
        let request = self.ask(command).await?;
        self.settings_of(request).await
    }

    async fn settings_of(&mut self, request: u64) -> Result<Value> {
        let mut frames = self.until(|frame| frame["request"] == request).await?;
        let mut reply = frames.pop().context("no reply")?;
        ensure!(reply["error"].is_null(), "refused: {reply}");
        Ok(reply["settings"].take())
    }
}

impl Team {
    /// What an agent of each engine says about the key it was given.
    async fn keys_in_use(&mut self, agents: [&str; 2]) -> Result<[String; 2]> {
        let mut said = [String::new(), String::new()];
        for (agent, said) in agents.into_iter().zip(&mut said) {
            let id = new_id();
            let mut view = View::default();
            let command = create(&id, agent, "key");
            self.tab.converse(&id, &mut view, command, 2).await?;
            view.answer().context("no answer")?.clone_into(said);
        }
        Ok(said)
    }
}

/// Whether the bytes of `text` are anywhere in the data folder.
fn kept_in_clear(running: &Running, text: &str) -> Result<bool> {
    let mut found = false;
    for entry in fs::read_dir(running.folders.root.path().join("data"))? {
        let path = entry?.path();
        // Neither holds what was stored, and Windows refuses to read what a lock is held on.
        let locks = path
            .extension()
            .is_some_and(|extension| extension == "lock" || extension == "db-shm");
        if path.is_file() && !locks {
            let bytes = fs::read(path)?;
            found |= bytes
                .windows(text.len())
                .any(|part| part == text.as_bytes());
        }
    }
    Ok(found)
}

#[tokio::test]
async fn the_tools_say_how_they_stand_and_sign_in() -> Result<()> {
    let running = Running::start().await?;
    running.folders.uninstall("codex")?;
    let mut tab = running.tab().await?;

    let settings = tab.settings(json!({"type": "settings"})).await?;

    let claude = json!({"engine": "claude", "installed": true, "version": "9.9.9"});
    let codex = json!({"engine": "codex", "installed": false});
    assert_eq!(settings["engines"], json!([claude, codex]));
    assert_eq!(settings["connectors"], json!([]));
    let settings = tab
        .settings(json!({"type": "connect", "engine": "claude"}))
        .await?;
    assert_eq!(settings["engines"][0]["account"], "login");
    assert!(!settings.to_string().contains("example.com"));
    let missing = json!({"type": "connect", "engine": "codex"});
    assert!(tab.refused(missing).await?.contains("not installed"));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn one_sign_in_at_a_time_and_the_tab_goes_on() -> Result<()> {
    let running = Running::start().await?;
    let hold = running.folders.root.path().join("codex.hold");
    fs::write(&hold, "")?;
    let mut tab = running.tab().await?;
    let connect = json!({"type": "connect", "engine": "codex"});

    let first = tab.ask(connect.clone()).await?;
    let second = tab.refused(connect).await?;
    // Something else is answered while the sign-in is open.
    tab.settings(json!({"type": "settings"})).await?;
    fs::remove_file(hold)?;
    let settings = tab.settings_of(first).await?;

    assert!(second.contains("already"), "{second}");
    assert_eq!(settings["engines"][1]["account"], "login");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_key_reaches_the_tools_and_is_never_shown() -> Result<()> {
    let mut team = Team::start().await?;
    let nina = team.nina.clone();
    let ivo = new_id();
    team.tab
        .done(create_agent(&ivo, &profile("Ivo", "codex")))
        .await?;
    let agents = [nina.as_str(), ivo.as_str()];
    assert_eq!(team.keys_in_use(agents).await?, ["none", "none"]);

    for engine in ["claude", "codex"] {
        let command = json!({"type": "setKey", "engine": engine, "key": KEY});
        let settings = team.tab.settings(command).await?;
        assert!(!settings.to_string().contains(KEY));
    }
    let settings = team.tab.settings(json!({"type": "settings"})).await?;
    for engine in 0..2 {
        assert_eq!(settings["engines"][engine]["account"], "key");
        assert_eq!(settings["engines"][engine]["keyEnd"], "cdef");
    }
    assert_eq!(team.keys_in_use(agents).await?, ["cdef", "cdef"]);
    assert!(!kept_in_clear(&team.running, KEY)?);
    for bad in ["", "two words"] {
        let command = json!({"type": "setKey", "engine": "claude", "key": bad});
        assert!(team.tab.refused(command).await?.contains("key"));
    }

    // Kept across a restart, and gone when removed.
    let Team { running, tab, .. } = team;
    drop(tab);
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    let running = Running::over(folders, PING_EVERY).await?;
    let tab = running.tab().await?;
    let mut team = Team {
        running,
        tab,
        nina: nina.clone(),
    };
    let agents = [nina.as_str(), ivo.as_str()];
    assert_eq!(team.keys_in_use(agents).await?, ["cdef", "cdef"]);
    for engine in ["claude", "codex"] {
        let command = json!({"type": "setKey", "engine": engine});
        team.tab.settings(command).await?;
    }
    assert_eq!(team.keys_in_use(agents).await?, ["none", "none"]);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn secrets_are_kept_hidden() -> Result<()> {
    let Team {
        running, mut tab, ..
    } = Team::start().await?;
    // Not the first bot, which is the main one of the owner and stays.
    let ivo = tab.new_agent("Ivo").await?;
    let long = "token-value-that-is-long-9876";
    let put = |id: &str, name: &str, value: Option<&str>| {
        json!({
            "type": "putSecret", "id": id, "name": name, "value": value, "agentIds": [ivo],
        })
    };

    tab.settings(put("one", "GitHub", Some(long))).await?;
    tab.settings(put("two", "Short", Some("abc"))).await?;
    let settings = tab.settings(put("one", "Forge", None)).await?;

    assert_eq!(
        settings["secrets"],
        json!([
            {"id": "one", "name": "Forge", "end": "9876", "agentIds": [ivo]},
            {"id": "two", "name": "Short", "end": "", "agentIds": [ivo]},
        ])
    );
    assert!(!settings.to_string().contains(long));
    assert!(!kept_in_clear(&running, long)?);
    let empty = tab.refused(put("three", "New", None)).await?;
    assert!(empty.contains("secret"), "{empty}");
    let unnamed = tab.refused(put("three", " ", Some("abc"))).await?;
    assert!(unnamed.contains("name"), "{unnamed}");
    let nobody = json!({
        "type": "putSecret", "id": "three", "name": "New", "value": "abc",
        "agentIds": ["nobody"],
    });
    tab.refused(nobody).await?;

    tab.done(json!({"type": "removeAgent", "agentId": ivo}))
        .await?;
    let settings = tab
        .settings(json!({"type": "removeSecret", "id": "two"}))
        .await?;
    assert_eq!(
        settings["secrets"],
        json!([{"id": "one", "name": "Forge", "end": "9876", "agentIds": []}])
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn connectors_are_checked_listed_and_removed() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let key = "chave-do-conector-9876";
    let put = |name: &str, address: &str, key: Option<&str>| {
        json!({
            "type": "putConnector", "id": "crm", "name": name, "address": address,
            "key": key, "on": true,
        })
    };

    let (_, reason) = tab.refusal(put("Crm", &mcp.address("moved"), None)).await?;
    assert_eq!(reason, "offline");
    let settings = tab
        .settings(put("Crm", &mcp.address("json"), Some(key)))
        .await?;

    let shown = json!({
        "id": "crm", "name": "Crm", "address": mcp.address("json"), "on": true, "tools": 2,
    });
    assert_eq!(settings["connectors"], json!([shown]));
    assert!(!kept_in_clear(&running, key)?);
    let locked = tab
        .settings(put("Crm", &mcp.address("locked"), None))
        .await?;
    assert_eq!(locked["connectors"][0]["error"], "refused");
    let settings = tab
        .settings(json!({"type": "removeConnector", "id": "crm"}))
        .await?;
    assert_eq!(settings["connectors"], json!([]));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn accounts_are_added_chosen_and_removed() -> Result<()> {
    let mut team = Team::start().await?;
    let put = json!({
        "type": "putAccount", "id": "work", "engine": "codex", "name": "Work", "key": KEY,
    });
    let settings = team.tab.settings(put).await?;
    assert!(!settings.to_string().contains(KEY));
    assert!(!kept_in_clear(&team.running, KEY)?);

    let used = json!({"type": "useAccount", "id": "work"});
    let settings = team.tab.settings(used).await?;
    assert_eq!(settings["engines"][1]["keyEnd"], "cdef");
    let chosen = json!({"type": "setAccountChoices", "autoSwitch": false, "autoWait": true});
    let settings = team.tab.settings(chosen).await?;
    assert_eq!(
        settings["choices"],
        json!({"autoSwitch": false, "autoWait": true})
    );

    let removed = json!({"type": "removeAccount", "id": "work"});
    let settings = team.tab.settings(removed).await?;
    assert!(!settings["accounts"].to_string().contains("work"));
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn where_only_keys_are_taken_no_login_is_offered() -> Result<()> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.keys_only = true;
    let running = Running::configured(folders, config).await?;
    let mut tab = running.tab().await?;

    let settings = tab.settings(json!({"type": "settings"})).await?;
    let accounts = settings["accounts"].as_array().context("no accounts")?;
    assert!(accounts.iter().all(|one| one["command"].is_null()));
    let connect = json!({"type": "connect", "engine": "claude"});
    assert!(tab.settings(connect).await.is_err());
    running.server.shutdown().await;
    Ok(())
}
