//! The terminals of the person: who reaches them, what their shells carry and what they leave.

use std::{fs, net::TcpListener, path::Path};

use engine_lab::until_stopped;
use tokio::time::sleep;

use super::*;

/// What is typed to the shell of each system for the same ends.
#[cfg(unix)]
mod typed {
    pub(super) const ENTER: &str = "\n";
    pub(super) const WHERE_AM_I: &str = "pwd -P";
    /// The variables, and what else it was started with.
    pub(super) const WHAT_IT_HAS: &str = "env; ls -l /proc/$$/fd";
    pub(super) const HOW_BIG: &str = "sleep 0.2; stty size";
    pub(super) const NOTHING: &str = "true";
    pub(super) const A_JOB: &str = "sleep 300 & echo shell=$$; echo job=$!";
    /// A lot of output, then a file, then a word.
    pub(super) const FLOOD: &str =
        "head -c 1000000 /dev/zero | tr '\\0' a; touch written; echo fin''ished";
    pub(super) const A_MOMENT: &str = "sleep 0.5";
}

#[cfg(windows)]
mod typed {
    pub(super) const ENTER: &str = "\r";
    pub(super) const WHERE_AM_I: &str = "(Get-Location).Path";
    pub(super) const WHAT_IT_HAS: &str =
        "Get-ChildItem env: | ForEach-Object { $_.Name + '=' + $_.Value }";
    pub(super) const HOW_BIG: &str = "Start-Sleep -Milliseconds 200; \
        \"$($Host.UI.RawUI.WindowSize.Height) $($Host.UI.RawUI.WindowSize.Width)\"";
    pub(super) const NOTHING: &str = "$null";
    /// A program with a window of its own, out of reach of the console.
    pub(super) const A_JOB: &str = "$job = Start-Process -PassThru -WindowStyle Hidden ping \
        -ArgumentList '-n', '300', '127.0.0.1'; echo \"shell=$PID\"; echo \"job=$($job.Id)\"";
    /// Written at once: by a pipeline, line after line, it takes this shell many seconds on a busy
    /// computer.
    pub(super) const FLOOD: &str = "[Console]::Write(('a' * 100 + [char]10) * 10000); \
        New-Item written -ItemType File | Out-Null; echo fin''ished";
    pub(super) const A_MOMENT: &str = "Start-Sleep -Milliseconds 500";
}

/// The most output the server gives a browser that says it showed none, and the most it keeps.
const MOST_HELD: usize = 256 * 1024;

/// The socket of one terminal.
struct Line {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// Everything that came after what was kept.
    came: Vec<u8>,
    kept: Vec<u8>,
}

impl Running {
    pub(super) fn line_request(
        &self,
        id: &str,
        cookie: &str,
        origin: &str,
    ) -> Result<http::Request<()>> {
        let mut request = format!("ws://{}/terminal/{id}", self.host).into_client_request()?;
        for (name, value) in [("cookie", cookie), ("origin", origin)] {
            if !value.is_empty() {
                request.headers_mut().insert(name, value.parse()?);
            }
        }
        Ok(request)
    }

    async fn line_of(&self, id: &str, cookie: &str) -> Result<Line> {
        let origin = format!("http://{}", self.host);
        let (socket, _) = connect_async(self.line_request(id, cookie, &origin)?).await?;
        let mut line = Line {
            socket,
            came: Vec::new(),
            kept: Vec::new(),
        };
        line.kept = line.piece().await?.context("closed before what is kept")?;
        Ok(line)
    }

    async fn line(&self, id: &str) -> Result<Line> {
        self.line_of(id, &self.cookie).await
    }

    /// A server that people reach by an address of the web.
    pub(super) async fn public() -> Result<Self> {
        Self::public_over(Folders::new()?).await
    }

    /// The same over what a run before left.
    pub(super) async fn public_over(folders: Folders) -> Result<Self> {
        let mut config = folders.config(PING_EVERY);
        // Said ahead, as the printed link names the public address.
        config.port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
            .local_addr()?
            .port();
        config.address = Some("https://anarchy.example".to_owned());
        Self::configured(folders, config).await
    }
}

impl Running {
    /// Another browser, entered with the code, with a tab open.
    pub(super) async fn second_browser(&self) -> Result<(String, Tab)> {
        let cookie = self.another_browser().await?;
        let tab = self.connect_as(&cookie).await?;
        let tab = tab.begun(json!({"type": "start", "open": []})).await?;
        Ok((cookie, tab))
    }
}

/// A server with one terminal open, and its socket.
struct Open {
    running: Running,
    tab: Tab,
    id: String,
    line: Line,
}

impl Open {
    async fn start() -> Result<Self> {
        let running = Running::start().await?;
        let mut tab = running.tab().await?;
        let id = tab.open_terminal().await?;
        let line = running.line(&id).await?;
        Ok(Self {
            running,
            tab,
            id,
            line,
        })
    }
}

impl Line {
    /// The next output, or nothing once the server closed.
    async fn piece(&mut self) -> Result<Option<Vec<u8>>> {
        loop {
            match timeout(PATIENCE, self.socket.next()).await? {
                Some(Ok(Message::Binary(bytes))) => return Ok(Some(bytes.into())),
                Some(Ok(Message::Close(_)) | Err(_)) | None => return Ok(None),
                Some(Ok(_)) => {}
            }
        }
    }

    async fn type_in(&mut self, command: &str) -> Result<()> {
        let typed = format!("{command}{}", typed::ENTER).into_bytes();
        Ok(self.socket.send(Message::Binary(typed.into())).await?)
    }

    async fn showed(&mut self, bytes: usize) -> Result<()> {
        let said = bytes.to_string().into();
        Ok(self.socket.send(Message::Text(said)).await?)
    }

    /// Reads, saying it showed it all, until `text` is in the output.
    async fn until_shown(&mut self, text: &str) -> Result<String> {
        loop {
            let seen = String::from_utf8_lossy(&self.came).into_owned();
            if seen.contains(text) {
                return Ok(seen);
            }
            let piece = self.piece().await?;
            let piece = piece.with_context(|| format!("closed: {seen}"))?;
            self.showed(piece.len()).await?;
            self.came.extend(piece);
        }
    }

    /// Runs a command and gives back all it wrote. The mark is written in two parts, so that the
    /// echo of what is typed is not taken for it.
    async fn run(&mut self, command: &str) -> Result<String> {
        self.came.clear();
        self.type_in(&format!("{command}; echo do''ne")).await?;
        self.until_shown("done").await
    }

    async fn closed(&mut self) -> Result<()> {
        while self.piece().await?.is_some() {}
        Ok(())
    }

    /// Goes away the way a browser does, after all that was typed. A socket merely dropped with
    /// output unread is reset, and what was typed last is lost with it.
    async fn leave(mut self) -> Result<()> {
        self.socket.close(None).await?;
        self.closed().await
    }
}

impl Tab {
    /// Ends, as the settings do, the session of the other browser.
    pub(super) async fn end_the_other_session(&mut self) -> Result<()> {
        let settings = self.settings(json!({"type": "settings"})).await?;
        let sessions = settings["sessions"].as_array().context("no sessions")?;
        let other = sessions.iter().find(|one| one["current"] != true);
        let id = other.context("no other session")?["id"].clone();
        self.settings(json!({"type": "endSession", "id": id}))
            .await?;
        Ok(())
    }

    pub(super) async fn open_terminal(&mut self) -> Result<String> {
        let frames = self
            .done(json!({"type": "openTerminal", "cols": 200, "rows": 24}))
            .await?;
        let reply = frames.last().context("no reply")?;
        let opened = reply["terminals"]["opened"].as_str();
        Ok(opened.context("nothing was opened")?.to_owned())
    }

    async fn terminals(&mut self) -> Result<Value> {
        let mut frames = self.done(json!({"type": "terminals"})).await?;
        let mut reply = frames.pop().context("no reply")?;
        Ok(reply["terminals"].take())
    }
}

/// The number that follows `name=` in what a shell wrote.
fn number(written: &str, name: &str) -> Result<u32> {
    let name = format!("{name}=");
    let found = written.split(&name).skip(1).find_map(|after| {
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    });
    found.with_context(|| format!("no {name} in {written}"))
}

/// A shell and a job of its own, which an interactive shell puts in another group.
async fn with_a_job(line: &mut Line) -> Result<[u32; 2]> {
    let written = line.run(typed::A_JOB).await?;
    Ok([number(&written, "shell")?, number(&written, "job")?])
}

#[tokio::test]
async fn a_shell_of_the_project_with_nothing_of_the_server() -> Result<()> {
    let Open {
        running,
        mut tab,
        id,
        mut line,
    } = Open::start().await?;

    let folder = canonicalize(&running.folders.root.path().join("project"))?;
    let written = line.run(typed::WHERE_AM_I).await?;
    assert!(written.contains(&folder.display().to_string()), "{written}");
    // Cargo gives this program variables of its own, which stand for those of the server.
    let written = line.run(typed::WHAT_IT_HAS).await?;
    let data = running.folders.root.path().join("data");
    assert!(!written.contains("CARGO"), "{written}");
    assert!(!written.contains(&data.display().to_string()), "{written}");
    tab.done(json!({"type": "resizeTerminal", "id": id, "cols": 100, "rows": 30}))
        .await?;
    line.run(typed::HOW_BIG).await?;
    line.until_shown("30 100").await?;

    // A reload reads again what was shown.
    drop(line);
    let again = running.line(&id).await?;
    let kept = String::from_utf8_lossy(&again.kept);
    assert!(kept.contains("30 100"), "{kept}");
    assert_eq!(tab.terminals().await?["list"], json!([id]));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn only_the_browser_that_opened_it_reaches_it() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let id = tab.open_terminal().await?;
    let origin = format!("http://{}", running.host);
    let other = running.another_browser().await?;

    for (cookie, origin, terminal) in [
        ("", origin.as_str(), id.as_str()),
        ("anarchy=0", &origin, &id),
        (&running.cookie, "", &id),
        (&running.cookie, "http://evil.example", &id),
        (&running.cookie, "http://127.0.0.1:1", &id),
        (&running.cookie, &origin, "unknown"),
        (&other, &origin, &id),
    ] {
        let request = running.line_request(terminal, cookie, origin)?;
        assert!(connect_async(request).await.is_err(), "{cookie} {origin}");
    }
    let mut theirs = running
        .connect_as(&other)
        .await?
        .begun(json!({"type": "start", "open": []}))
        .await?;
    assert_eq!(theirs.terminals().await?["list"], json!([]));
    theirs
        .refused(json!({"type": "resizeTerminal", "id": id, "cols": 10, "rows": 10}))
        .await?;
    theirs
        .done(json!({"type": "closeTerminal", "id": id}))
        .await?;

    assert_eq!(tab.terminals().await?["list"], json!([id]));
    running.line(&id).await?.run(typed::NOTHING).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn closing_leaves_nothing_behind() -> Result<()> {
    let Open {
        running,
        mut tab,
        id,
        mut line,
    } = Open::start().await?;
    let processes = with_a_job(&mut line).await?;

    tab.done(json!({"type": "closeTerminal", "id": id})).await?;

    line.closed().await?;
    until_stopped(&processes).await?;
    // One whose shell ends by itself leaves the list, and takes its jobs along.
    let id = tab.open_terminal().await?;
    let mut line = running.line(&id).await?;
    let processes = with_a_job(&mut line).await?;
    line.type_in("exit").await?;
    line.closed().await?;
    until_stopped(&processes).await?;
    assert_eq!(tab.terminals().await?["list"], json!([]));

    let id = tab.open_terminal().await?;
    let processes = with_a_job(&mut running.line(&id).await?).await?;
    running.server.shutdown().await;
    until_stopped(&processes).await
}

#[tokio::test]
async fn an_ended_session_loses_its_terminals() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let (other, mut theirs) = running.second_browser().await?;
    let id = theirs.open_terminal().await?;
    let mut line = running.line_of(&id, &other).await?;
    let processes = with_a_job(&mut line).await?;

    tab.end_the_other_session().await?;

    line.closed().await?;
    until_stopped(&processes).await?;
    assert!(running.line_of(&id, &other).await.is_err());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn there_are_at_most_eight() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let mut ids = Vec::new();
    for _ in 0..8 {
        ids.push(tab.open_terminal().await?);
    }
    let more = json!({"type": "openTerminal", "cols": 80, "rows": 24});

    assert_eq!(tab.refusal(more.clone()).await?.1, "manyTerminals");

    tab.done(json!({"type": "closeTerminal", "id": ids[0]}))
        .await?;
    tab.done(more).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn output_nobody_takes_stops_the_program_that_writes_it() -> Result<()> {
    let Open {
        running,
        id,
        mut line,
        ..
    } = Open::start().await?;
    let done = running.folders.root.path().join("project/written");
    line.type_in(typed::FLOOD).await?;
    let mut held = Vec::new();
    while let Ok(piece) = timeout(Duration::from_secs(1), line.piece()).await {
        held.push(piece?.context("closed")?.len());
    }

    let held: usize = held.iter().sum();
    assert!(held <= MOST_HELD, "{held}");
    assert!(
        !Path::new(&done).exists(),
        "it wrote on with nobody reading"
    );
    // What is shown makes room, and the program goes on.
    line.showed(held).await?;
    line.until_shown("finished")
        .await
        .context("with room again, it did not finish")?;
    assert!(done.exists());

    // With nobody there at all, it goes on, and only the end of it is kept.
    fs::remove_file(&done)?;
    line.type_in(&format!("{}; {}", typed::A_MOMENT, typed::FLOOD))
        .await?;
    line.leave().await?;
    timeout(PATIENCE, async {
        while !done.exists() {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .context("with nobody reading, it did not go on")?;
    let kept = running.line(&id).await?.kept;
    assert!(kept.len() <= MOST_HELD, "{}", kept.len());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn turned_off_there_is_none() -> Result<()> {
    let Open {
        running,
        mut tab,
        mut line,
        ..
    } = Open::start().await?;
    let processes = with_a_job(&mut line).await?;

    let settings = tab
        .settings(json!({"type": "setTerminal", "on": false}))
        .await?;

    assert_eq!(
        settings["terminal"],
        json!({"on": false, "needsCode": false})
    );
    line.closed().await?;
    until_stopped(&processes).await?;
    let open = json!({"type": "openTerminal", "cols": 80, "rows": 24});
    assert_eq!(tab.refusal(open.clone()).await?.1, "terminalOff");
    tab.settings(json!({"type": "setTerminal", "on": true}))
        .await?;
    tab.done(open).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn away_from_this_machine_it_takes_the_code() -> Result<()> {
    let running = Running::public().await?;
    let mut tab = running.tab().await?;
    let settings = tab.settings(json!({"type": "settings"})).await?;
    assert_eq!(
        settings["terminal"],
        json!({"on": false, "needsCode": true})
    );
    let open = json!({"type": "openTerminal", "cols": 80, "rows": 24});
    assert_eq!(tab.refusal(open.clone()).await?.1, "terminalOff");
    let on = |code: Option<&str>| match code {
        Some(code) => json!({"type": "setTerminal", "on": true, "code": code}),
        None => json!({"type": "setTerminal", "on": true}),
    };
    let right = running.server.code();
    let wrong = if right == "000000" {
        "000001"
    } else {
        "000000"
    };

    assert_eq!(tab.refusal(on(None)).await?.1, "wrongCode");
    assert_eq!(tab.refusal(on(Some(wrong))).await?.1, "wrongCode");
    let settings = tab.settings(on(Some(&right))).await?;
    assert_eq!(settings["terminal"]["on"], true);
    tab.done(open).await?;

    // Wrong codes lock, as at the door, and then not even the right one is looked at.
    tab.settings(json!({"type": "setTerminal", "on": false}))
        .await?;
    let mut reasons = Vec::new();
    for _ in 0..10 {
        reasons.push(tab.refusal(on(Some(wrong))).await?.1);
    }
    assert!(reasons.contains(&"tooManyTries".to_owned()), "{reasons:?}");
    assert_eq!(
        tab.refusal(on(Some(&running.server.code()))).await?.1,
        "tooManyTries"
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_code_the_browser_was_shown_turns_nothing_on() -> Result<()> {
    let running = Running::public().await?;
    let mut tab = running.tab().await?;
    let frames = tab.done(json!({"type": "newCode"})).await?;
    let code = frames.last().context("no reply")?["code"].clone();
    let code = code.as_str().context("no code")?;

    let refused = tab
        .refusal(json!({"type": "setTerminal", "on": true, "code": code}))
        .await?;

    assert_eq!(refused.1, "codeShown");
    running.server.shutdown().await;
    Ok(())
}
