//! Updating over what a person has: the program that was out, then the new one on the same folder,
//! then back. The programs are real ones, started as a person starts them, which the Package
//! workflow gives in two variables.

use std::{ffi::OsStr, process::Stdio};

use tokio::{
    io::{AsyncBufReadExt as _, BufReader, Lines},
    process::{Child, ChildStdout, Command},
};

use super::{
    people::{accept, invite},
    routines,
    versions::says,
    *,
};

/// The computer of the person: the folders that stay when the program changes.
struct Machine {
    root: TempDir,
}

/// A program of these folders, running.
struct Served<'a> {
    machine: &'a Machine,
    program: PathBuf,
    child: Child,
    /// Kept open, so that the program is never left writing to nobody.
    _said: Lines<BufReader<ChildStdout>>,
    host: String,
    cookie: String,
}

/// What was put there whose id is needed to ask for it again.
struct Made {
    conversation: String,
    file: String,
}

fn given(variable: &str) -> Result<PathBuf> {
    let program = std::env::var_os(variable);
    Ok(program
        .with_context(|| format!("say the program in {variable}"))?
        .into())
}

impl Machine {
    fn new() -> Result<Self> {
        let root = tempfile::tempdir()?;
        fs::create_dir(root.path().join("project"))?;
        for tool in ["claude", "codex"] {
            let fake = Path::new(env!("CARGO_BIN_EXE_fake-cli"));
            install_fake(fake, root.path(), tool)?;
        }
        Ok(Self { root })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    /// `program`, at home in these folders.
    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .env("HOME", self.root.path())
            .current_dir(self.root.path());
        command
    }

    /// Runs what `program` does with the data and ends.
    async fn run(&self, program: &Path, args: &[&OsStr]) -> Result<()> {
        let status = self
            .command(program)
            .args(args)
            .arg("--data")
            .arg(self.path("data"))
            .status()
            .await?;
        ensure!(status.success(), "{args:?} ended with {status}");
        Ok(())
    }

    /// Makes a backup, as the program does before it changes itself, and says which it is.
    async fn backed_up(&self, program: &Path) -> Result<PathBuf> {
        let backups = || -> Vec<PathBuf> {
            let entries = fs::read_dir(self.path("data/backups"));
            let entries = entries.into_iter().flatten().flatten();
            entries.map(|entry| entry.path()).collect()
        };
        let before = backups();
        // Two of the same moment would have one name.
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.run(program, &["backup".as_ref()]).await?;
        // Beside it is the folder of the files of that moment.
        let made = backups()
            .into_iter()
            .find(|one| !before.contains(one) && one.extension() == Some("db".as_ref()));
        made.context("no backup was made")
    }

    /// Starts `program` over these folders and enters by the link it prints.
    async fn serve(&self, program: &Path) -> Result<Served<'_>> {
        let port = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
            .local_addr()?
            .port();
        let mut command = self.command(program);
        command.arg("--port").arg(port.to_string());
        for (option, name) in [
            ("--data", "data"),
            ("--project", "project"),
            ("--claude", "claude"),
            ("--codex", "codex"),
        ] {
            command.arg(option).arg(self.path(name));
        }
        let mut child = command.stdout(Stdio::piped()).kill_on_drop(true).spawn()?;
        let said = child.stdout.take().context("nothing is read of it")?;
        let mut said = BufReader::new(said).lines();
        let link = timeout(PATIENCE, said.next_line()).await??;
        let link = link.context("it ended without a link")?;
        let (_, path) = link.split_once("/enter").context("no link")?;
        let host = format!("127.0.0.1:{port}");
        let cookie = entered(&host, &format!("/enter{path}")).await?;
        Ok(Served {
            machine: self,
            program: program.to_owned(),
            child,
            _said: said,
            host,
            cookie,
        })
    }
}

/// Of each item of a list, what stays the same from one program to the next.
fn kept(list: &Value, fields: &[&str]) -> Result<Value> {
    let items = list.as_array().context("no list")?;
    ensure!(!items.is_empty(), "nothing is there: {fields:?}");
    let items = items.iter().map(|item| {
        let fields = fields
            .iter()
            .map(|name| ((*name).to_owned(), item[*name].clone()));
        Value::Object(fields.collect())
    });
    Ok(items.collect())
}

impl Served<'_> {
    async fn tab(&self, open: Value) -> Result<Tab> {
        let tab = Tab::open(&self.host, &self.cookie).await?;
        tab.begun(json!({"type": "start", "open": open})).await
    }

    /// Ends the program in order, as `anarchy-bot stop` does.
    async fn stop(mut self) -> Result<()> {
        self.machine.run(&self.program, &["stop".as_ref()]).await?;
        timeout(PATIENCE, self.child.wait()).await??;
        Ok(())
    }

    async fn download(&self, file: &str) -> Result<String> {
        let headers = [("Cookie", self.cookie.as_str())];
        let path = format!("/files/{file}");
        let answer = exchange(&self.host, "GET", &path, &headers, b"").await?;
        ensure!(answer.status == 200, "the file answered {}", answer.status);
        Ok(answer.body)
    }

    /// Puts in what a person has: a bot, a conversation with a file, a routine, a flow, a secret,
    /// people with roles and a setting.
    async fn fill(&self) -> Result<Made> {
        let mut tab = self.tab(json!([])).await?;
        let nina = tab.new_agent("Nina").await?;

        let conversation = new_id();
        let origin = format!("http://{}", self.host);
        let headers = [
            ("Origin", origin.as_str()),
            ("Cookie", self.cookie.as_str()),
        ];
        let path = format!("/files?conversation={conversation}&name=nota.txt");
        let answer = exchange(&self.host, "POST", &path, &headers, b"first note").await?;
        ensure!(
            answer.status == 201,
            "the file was refused: {}",
            answer.status
        );
        let file: Value = serde_json::from_str(&answer.body)?;
        let file = file["id"].as_str().context("no id")?.to_owned();
        let mut view = View::default();
        let first = create(&conversation, &nina, "files");
        tab.converse(&conversation, &mut view, first, 2).await?;
        ensure!(view.answer() == Some("[first note]."), "{view:?}");

        let steps = json!([{"agentId": nina, "task": "recite", "wait": false}]);
        for command in [
            routines::put(&new_id(), &nina, true),
            json!({"type": "putFlow", "id": new_id(), "name": "Bolos", "steps": steps}),
            json!({"type": "putSecret", "id": "one", "name": "GitHub",
                "value": "token-value-that-is-long-9876", "agentIds": [nina]}),
            json!({"type": "setTimeZone", "zone": "America/Sao_Paulo"}),
        ] {
            tab.done(command).await?;
        }
        for (name, role) in [("Bia", "member"), ("Caio", "viewer")] {
            let token = Running::token(&mut tab, invite(name, role)).await?;
            let joined = accept(&self.host, &token, name, "").await?;
            ensure!(
                joined.status == 204,
                "{name} did not get in: {}",
                joined.status
            );
        }
        Ok(Made { conversation, file })
    }

    /// All that was put there, as the program tells it now.
    async fn held(&self, made: &Made) -> Result<Value> {
        let mut tab = self.tab(json!([{"id": made.conversation}])).await?;
        let frames = tab.until(|frame| frame["type"] == "conversation").await?;
        let conversation = frames.last().context("no conversation")?["conversation"].clone();
        let workspace = tab.workspace.clone();
        let mut told = serde_json::Map::new();
        for query in ["routines", "flows", "settings", "people", "general"] {
            let reply = tab.reply_to(json!({"type": query}), query).await?;
            told.insert(query.to_owned(), reply);
        }
        let zone = told["general"]["time"]["fixed"].clone();
        ensure!(zone.is_string(), "no time zone: {}", told["general"]);
        Ok(json!({
            "agents": kept(&workspace["agents"], &["id", "name", "role", "engine"])?,
            "conversations": kept(&workspace["conversations"], &["id", "title"])?,
            "messages": kept(&conversation["messages"], &["id", "text"])?,
            "file": self.download(&made.file).await?,
            "routines": kept(&told["routines"]["list"], &["id", "name", "agentId", "task", "on", "when"])?,
            "flows": kept(&told["flows"], &["id", "name", "steps"])?,
            "secrets": kept(&told["settings"]["secrets"], &["id", "name", "agentIds"])?,
            "people": kept(&told["people"]["people"], &["name", "role"])?,
            "zone": zone,
        }))
    }

    /// Goes on with the conversation, which the bot answers.
    async fn works(&self, made: &Made) -> Result<()> {
        let mut tab = self.tab(json!([{"id": made.conversation}])).await?;
        let frames = tab.until(|frame| frame["type"] == "conversation").await?;
        let mut view = View::default();
        view.take_all(&made.conversation, &frames);
        let next = send(&made.conversation, "echo ainda aqui");
        tab.converse(&made.conversation, &mut view, next, 4).await
    }
}

#[tokio::test]
#[ignore = "run by the Package workflow, with the program that was out and the new one"]
async fn what_a_person_has_goes_to_the_new_program_and_back() -> Result<()> {
    let old = given("ANARCHY_JUMP_OLD")?;
    let new = given("ANARCHY_JUMP_NEW")?;
    let machine = Machine::new()?;

    let served = machine.serve(&old).await?;
    let made = served.fill().await?;
    let before = served.held(&made).await?;
    served.stop().await?;
    let backup = machine.backed_up(&old).await?;

    let served = machine.serve(&new).await?;
    let after = served.held(&made).await?;
    ensure!(
        says(&after, &before),
        "something was lost:\n{before}\n{after}"
    );
    served.works(&made).await?;
    served.stop().await?;

    let restore = [OsStr::new("restore"), backup.as_os_str()];
    machine.run(&old, &restore).await?;
    let served = machine.serve(&old).await?;
    assert_eq!(served.held(&made).await?, before);
    served.stop().await
}
