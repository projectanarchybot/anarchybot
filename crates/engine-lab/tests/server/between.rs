//! One server asking another: two processes of the program itself, where one links the other with
//! the key it made.

use std::process::Stdio;

use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
};

use super::{
    care::{care, key_for},
    *,
};

/// The program people run, which the tests of this package do not build by themselves.
pub(super) fn program_itself() -> Result<PathBuf> {
    let program = Path::new(env!("CARGO_BIN_EXE_fake-cli"))
        .with_file_name(format!("anarchy-bot{}", std::env::consts::EXE_SUFFIX));
    ensure!(
        program.is_file(),
        "build it first: cargo build --bin anarchy-bot"
    );
    Ok(program)
}

/// The program as a person runs it, over folders of its own. It ends when this is dropped.
pub(super) struct Process {
    host: String,
    tab: Tab,
    program: Child,
    folders: Folders,
}

impl Process {
    async fn start() -> Result<Self> {
        Self::over(Folders::new()?).await
    }

    /// Ends the program with no goodbye, as a fall does.
    pub(super) async fn kill(mut self) -> Result<Folders> {
        self.program.kill().await?;
        Ok(self.folders)
    }

    pub(super) async fn over(folders: Folders) -> Result<Self> {
        let root = folders.root.path();
        let mut command = Command::new(program_itself()?);
        for (option, value) in [
            ("--data", "data"),
            ("--project", "project"),
            ("--web", "web"),
            ("--claude", "claude"),
            ("--codex", "codex"),
        ] {
            command.arg(option).arg(root.join(value));
        }
        let mut program = command
            .args(["--port", "0"])
            .env("HOME", root)
            .env("USERPROFILE", root)
            .current_dir(root)
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let said = program.stdout.take().context("nothing to read")?;
        let mut lines = BufReader::new(said).lines();
        let link = timeout(PATIENCE, async {
            while let Some(line) = lines.next_line().await? {
                if let Some(link) = line.strip_prefix("Open ") {
                    return Ok(link.to_owned());
                }
            }
            bail!("it ended without a link")
        })
        .await??;
        let (address, path) = link
            .split_once("/enter")
            .context("the link does not enter")?;
        let host = address.strip_prefix("http://").context("not local")?;
        let cookie = entered(host, &format!("/enter{path}")).await?;
        let tab = Tab::open(host, &cookie)
            .await?
            .begun(json!({"type": "start", "open": []}))
            .await?;
        Ok(Self {
            host: host.to_owned(),
            tab,
            program,
            folders,
        })
    }

    /// What `agent` answers when told to use the other server with these words.
    async fn told(&mut self, agent: &str, asked: &Value) -> Result<String> {
        let conversation = new_id();
        let mut view = View::default();
        let command = create(&conversation, agent, &format!("tool casa_ask {asked}"));
        self.tab
            .converse(&conversation, &mut view, command, 2)
            .await?;
        Ok(view.messages.last().context("no answer")?.1.clone())
    }
}

#[tokio::test]
async fn a_server_asks_another_with_the_key_it_made() -> Result<()> {
    let mut home = Process::start().await?;
    let nina = home.tab.new_agent("Nina").await?;
    home.tab.new_agent("Rui").await?;
    let key = key_for(&mut home.tab, &[&nina], None).await?;

    let mut shop = Process::start().await?;
    let connector = new_id();
    let address = format!("http://{}/mcp", home.host);
    shop.tab
        .done(
            json!({"type": "putConnector", "id": connector, "name": "Casa",
            "address": address, "key": key, "on": true}),
        )
        .await?;
    let asker = new_id();
    let mut profile = profile("Lia", "claude");
    profile["autonomy"] = json!("act");
    profile["tools"]["connectors"] = json!([connector]);
    shop.tab.done(create_agent(&asker, &profile)).await?;

    let answer = shop
        .told(
            &asker,
            &json!({"bot": "Nina", "message": "echo Resumo pronto"}),
        )
        .await?;
    assert_eq!(answer, "ok: Resumo pronto");

    // A bot that is not of the key, and a change.
    let other = shop
        .told(&asker, &json!({"bot": "Rui", "message": "echo oi"}))
        .await?;
    assert!(other.contains("may not ask"), "{other}");
    let change = shop
        .told(&asker, &json!({"bot": "Nina", "message": "use bash make"}))
        .await?;
    assert!(change.contains("Refused"), "{change}");

    let id = care(&mut home.tab, json!({"type": "appKeys"})).await?["keys"][0]["id"].clone();
    care(&mut home.tab, json!({"type": "removeAppKey", "id": id})).await?;
    let after = shop
        .told(&asker, &json!({"bot": "Nina", "message": "echo Depois"}))
        .await?;
    assert!(
        after.starts_with("error:") && !after.contains("Depois"),
        "{after}"
    );
    Ok(())
}
