//! Choosing folders, and tabs that look at different projects.

use std::fs;

use super::*;

impl Tab {
    /// The reply of a command that must be accepted.
    pub(super) async fn reply(&mut self, command: Value) -> Result<Value> {
        let mut frames = self.done(command).await?;
        frames.pop().context("no reply")
    }

    async fn folders(&mut self, path: &str) -> Result<Value> {
        let command = json!({"type": "folders", "path": path});
        Ok(self.reply(command).await?["folders"].take())
    }

    pub(super) async fn add_project(&mut self, path: &str) -> Result<String> {
        let command = json!({"type": "addProject", "path": path});
        let reply = self.reply(command).await?;
        Ok(reply["projectId"].as_str().context("no id")?.to_owned())
    }

    async fn switch(&mut self, project: &str) -> Result<Value> {
        let command = json!({"type": "project", "projectId": project});
        self.done(command).await?;
        ensure!(self.workspace["project"]["id"] == project, "not switched");
        Ok(self.workspace.clone())
    }
}

fn names(folders: &Value) -> Vec<&str> {
    let folders = folders["folders"].as_array().into_iter().flatten();
    folders.filter_map(|one| one["name"].as_str()).collect()
}

#[tokio::test]
async fn folders_are_listed_by_what_was_typed() -> Result<()> {
    let running = Running::start().await?;
    let code = running.folders.root.path().join("code");
    for folder in ["alpha/.git", "beta", ".hidden", "many"] {
        fs::create_dir_all(code.join(folder))?;
    }
    fs::write(code.join("also-a-file"), "secret words")?;
    for n in 0..120 {
        fs::create_dir(code.join(format!("many/{n:03}")))?;
    }
    let mut tab = running.tab().await?;

    let listed = tab.folders("~/code/").await?;
    assert_eq!(listed["path"], "~/code");
    assert_eq!(names(&listed), ["alpha", "beta", "many"]);
    assert_eq!(listed["folders"][0]["git"], true);
    assert_eq!(listed["folders"][0]["path"], "~/code/alpha");
    assert_eq!(names(&tab.folders("~/code/b").await?), ["beta"]);
    assert_eq!(names(&tab.folders("~/code/.h").await?), [".hidden"]);
    assert_eq!(names(&tab.folders("~/code/many/").await?).len(), 100);
    assert!(names(&tab.folders("~/code/nothing/").await?).is_empty());
    assert!(!tab.folders("~/code/").await?.to_string().contains("secret"));
    let relative = json!({"type": "folders", "path": "code/"});
    assert!(tab.refused(relative).await?.contains("folder"));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn each_tab_looks_at_its_own_project() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    fs::create_dir(running.folders.root.path().join("other"))?;
    let first = tab.workspace["project"]["id"]
        .as_str()
        .context("no project")?
        .to_owned();
    assert_eq!(tab.workspace["project"]["path"], "~/project");

    let other = tab.add_project("~/other").await?;
    assert_eq!(tab.add_project("~/other").await?, other);
    let listed = tab.folders("~/oth").await?;
    assert_eq!(listed["folders"][0]["projectId"], other.as_str());
    let mut second = running.tab().await?;
    let workspace = second.switch(&other).await?;
    assert_eq!(workspace["projects"].as_array().map(Vec::len), Some(2));

    let id = new_id();
    second.done(create(&id, &nina, "echo oi")).await?;
    let has_one = |it: &Value| it["conversations"][0]["id"] == id.as_str();
    second.workspace_where(has_one).await?;
    let counted = |it: &Value| it["projects"][0]["conversations"] == 1;
    let seen = tab.workspace_where(counted).await?;
    assert_eq!(seen["project"]["id"], first.as_str());
    assert_eq!(seen["conversations"], json!([]));

    // A tab says where it was, and one that does not gets the one used last.
    for (start, expected) in [
        (
            json!({"type": "start", "open": [], "projectId": first}),
            &first,
        ),
        (json!({"type": "start", "open": []}), &other),
        (
            json!({"type": "start", "open": [], "projectId": "gone"}),
            &other,
        ),
    ] {
        let back = running.tab_with(start).await?;
        assert_eq!(back.workspace["project"]["id"], expected.as_str());
    }
    let missing = json!({"type": "addProject", "path": "~/missing"});
    assert!(tab.refused(missing).await?.contains("folder"));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_agent_is_made_once_and_shows_its_profile() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let id = new_id();
    let mut wanted = profile("Nina", "claude");
    wanted["folder"] = "~/project".into();

    tab.done(create_agent(&id, &wanted)).await?;
    tab.done(create_agent(&id, &wanted)).await?;
    let command = json!({"type": "profile", "agentId": id});
    let shown = tab.reply(command).await?;

    assert_eq!(shown["profile"], wanted);
    let listed = |it: &Value| it["agents"].as_array().map(Vec::len) == Some(1);
    let workspace = tab.workspace_where(listed).await?;
    assert_eq!(workspace["agents"][0]["model"], "fake");
    assert_eq!(workspace["agents"][0]["freeSince"], Value::Null);
    assert_eq!(
        workspace["models"]["claude"],
        json!(["opus", "sonnet", "haiku"])
    );
    let learned = |it: &Value| it["models"]["codex"] == json!(["fake-codex"]);
    tab.workspace_where(learned).await?;

    let mut view = View::default();
    let conversation = new_id();
    let command = create(&conversation, &id, "echo oi");
    tab.converse(&conversation, &mut view, command, 2).await?;
    let free = |it: &Value| it["agents"][0]["freeSince"].is_i64();
    tab.workspace_where(free).await?;
    let nobody = json!({"type": "profile", "agentId": "nobody"});
    assert!(tab.refused(nobody).await?.contains("agent"));
    running.server.shutdown().await;
    Ok(())
}
