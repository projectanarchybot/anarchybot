//! Attached files: the one path of HTTP for their bytes, and what the agents get of them.

use std::{fs, path::Path, path::PathBuf};

use super::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really an image";
const MOST: usize = 25 * 1024 * 1024;

impl Running {
    fn origin(&self) -> String {
        format!("http://{}", self.host)
    }

    async fn upload(&self, conversation: &str, name: &str, bytes: &[u8]) -> Result<Answer> {
        let path = format!("/files?conversation={conversation}&name={name}");
        self.changing("POST", &path, bytes).await
    }

    /// Uploads and returns the attachment the server made.
    async fn attached(&self, conversation: &str, name: &str, bytes: &[u8]) -> Result<Value> {
        let answer = self.upload(conversation, name, bytes).await?;
        ensure!(answer.status == 201, "refused: {}", answer.status);
        Ok(serde_json::from_str(&answer.body)?)
    }

    async fn download(&self, id: &Value) -> Result<Answer> {
        let id = id.as_str().context("no id")?;
        let headers = [("Cookie", self.cookie.as_str())];
        self.get(&format!("/files/{id}"), &headers).await
    }

    fn kept(&self) -> Vec<PathBuf> {
        files_under(&self.folders.root.path().join("data/files"))
    }
}

fn files_under(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                files_under(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

#[tokio::test]
async fn a_file_is_kept_told_and_given_back_without_running() -> Result<()> {
    let running = Running::start().await?;
    let conversation = new_id();

    let image = running.attached(&conversation, "a%20foto.png", PNG).await?;
    let drawing = running
        .attached(&conversation, "..%2F..%2Fx.png", b"<svg onload=alert(1)>")
        .await?;

    assert_eq!(image["name"], "a foto.png");
    assert_eq!(image["kind"], "image");
    assert_eq!(image["bytes"], PNG.len());
    assert_eq!(drawing["name"], "../../x.png");
    assert_eq!(drawing["kind"], "text");
    let folder = running
        .folders
        .root
        .path()
        .join("data/files")
        .join(&conversation);
    assert!(
        running
            .kept()
            .iter()
            .all(|file| file.parent() == Some(&folder))
    );
    assert_eq!(running.kept().len(), 2);

    let shown = running.download(&image["id"]).await?;
    assert_eq!(shown.status, 200);
    assert!(
        shown.head.contains("content-type: image/png"),
        "{}",
        shown.head
    );
    assert!(shown.head.contains("content-disposition: inline"));
    assert!(shown.head.contains("x-content-type-options: nosniff"));
    let kept = running.download(&drawing["id"]).await?;
    assert_eq!(kept.body, "<svg onload=alert(1)>");
    for expected in [
        "content-type: application/octet-stream",
        "content-disposition: attachment; filename*=utf-8''%2e%2e%2f",
        "content-security-policy: default-src 'none'; sandbox",
        "x-content-type-options: nosniff",
    ] {
        assert!(kept.head.contains(expected), "{}", kept.head);
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_video_is_shown_in_place_and_given_from_where_it_is_asked() -> Result<()> {
    let running = Running::start().await?;
    let video = b"\0\0\0\x18ftypisom0123456789";
    let kept = running.attached(&new_id(), "ferias.mp4", video).await?;
    let id = kept["id"].as_str().context("no id")?;
    let headers = [
        ("Cookie", running.cookie.as_str()),
        ("Range", "bytes=12-15"),
    ];

    let part = running.get(&format!("/files/{id}"), &headers).await?;

    assert_eq!(part.status, 206);
    assert_eq!(part.body, "0123");
    for expected in [
        "content-type: video/mp4",
        "content-disposition: inline",
        "content-range: bytes 12-15/22",
    ] {
        assert!(part.head.contains(expected), "{}", part.head);
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn files_need_the_session_and_the_page_of_the_server() -> Result<()> {
    let running = Running::start().await?;
    let conversation = new_id();
    let id = running.attached(&conversation, "a", b"a").await?["id"].take();
    let path = format!("/files?conversation={conversation}&name=b");
    let origin = running.origin();
    let cookie = running.cookie.as_str();

    for (headers, expected) in [
        (vec![("Origin", origin.as_str())], 401),
        (vec![("Cookie", cookie)], 403),
        (
            vec![("Cookie", cookie), ("Origin", "http://evil.test")],
            403,
        ),
        (
            vec![
                ("Cookie", cookie),
                ("Origin", &origin),
                ("Host", "evil.test"),
            ],
            403,
        ),
    ] {
        let answer = running.request("POST", &path, &headers, "b").await?;
        assert_eq!(answer.status, expected, "{headers:?}");
    }
    let download = format!("/files/{}", id.as_str().context("no id")?);
    assert_eq!(running.get(&download, &[]).await?.status, 401);
    assert_eq!(
        running
            .get("/files/unknown", &[("Cookie", cookie)])
            .await?
            .status,
        404
    );
    let bad = running.upload("..%2F..", "a", b"a").await?;
    assert_eq!(bad.status, 400);
    assert_eq!(running.kept().len(), 1);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_document_sent_keeps_its_file_across_a_removal_undone() -> Result<()> {
    let Team {
        running, mut tab, ..
    } = Team::start().await?;
    let origin = running.origin();
    let cookie = [("Cookie", running.cookie.as_str())];
    let headers = [("Origin", origin.as_str()), cookie[0]];
    let path = "/documents?name=carro.pdf";
    let sent = running.request("POST", path, &headers, b"%PDF-1.4").await?;
    ensure!(sent.status == 201, "refused: {}", sent.status);
    let item: Value = serde_json::from_str(&sent.body)?;
    assert_eq!(item["title"], "carro");
    let id = item["id"].as_str().context("no id")?;
    let files = tab
        .reply_to(json!({"type": "documentFiles"}), "documentFiles")
        .await?;
    assert_eq!(files[0]["name"], "carro.pdf");

    let path = format!("/documents/{id}");
    assert_eq!(running.get(&path, &[]).await?.status, 401);
    assert_eq!(running.get(&path, &cookie).await?.status, 200);
    tab.done(json!({"type": "removeItem", "id": id})).await?;
    assert_eq!(running.get(&path, &cookie).await?.status, 404);
    tab.done(json!({"type": "undoItem", "id": id})).await?;
    let back = running.get(&path, &cookie).await?;
    assert_eq!((back.status, back.body.as_str()), (200, "%PDF-1.4"));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_is_too_big_or_cut_leaves_nothing() -> Result<()> {
    let running = Running::start().await?;
    // The owner lets in less than the program does, so that the limit is reached soon.
    let chosen = json!({"type": "setLargestFile", "bytes": MOST});
    running.tab().await?.answered(chosen).await?;
    let conversation = new_id();
    let head = |framing: &str| {
        format!(
            "POST /files?conversation={conversation}&name=big HTTP/1.1\r\nHost: {}\r\n\
             Origin: {}\r\nCookie: {}\r\nConnection: close\r\n{framing}\r\n\r\n",
            running.host,
            running.origin(),
            running.cookie,
        )
    };

    // Declared too big: refused before a byte of it.
    let mut declared = TcpStream::connect(&running.host).await?;
    let framing = format!("Content-Length: {}", MOST + 1);
    declared.write_all(head(&framing).as_bytes()).await?;
    let mut answer = [0; 12];
    timeout(PATIENCE, declared.read_exact(&mut answer)).await??;
    assert_eq!(&answer, b"HTTP/1.1 413");

    // Not declared: refused once it grows past the limit, which may cut the connection.
    let mut unsaid = TcpStream::connect(&running.host).await?;
    unsaid
        .write_all(head("Transfer-Encoding: chunked").as_bytes())
        .await?;
    let piece = [
        format!("{:x}\r\n", 1024 * 1024).into_bytes(),
        vec![b'a'; 1024 * 1024],
    ]
    .concat();
    for _ in 0..=MOST / (1024 * 1024) {
        if unsaid.write_all(&piece).await.is_err() || unsaid.write_all(b"\r\n").await.is_err() {
            break;
        }
    }

    // Cut halfway.
    let mut cut = TcpStream::connect(&running.host).await?;
    cut.write_all(head("Content-Length: 1000").as_bytes())
        .await?;
    cut.write_all(b"only this").await?;
    drop(cut);
    drop(unsaid);

    for _ in 0..200 {
        if running.kept().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(running.kept(), Vec::<PathBuf>::new());
    running.server.shutdown().await;
    Ok(())
}

/// Sends a message and returns what the agent answered to it.
async fn heard(
    tab: &mut Tab,
    conversation: &str,
    view: &mut View,
    command: Value,
) -> Result<String> {
    let messages = view.messages.len() + 2;
    tab.converse(conversation, view, command, messages).await?;
    Ok(view.messages.last().context("no answer")?.1.clone())
}

#[tokio::test]
async fn agents_read_the_files_that_are_new_to_them() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let conversation = new_id();
    // It gets there before the conversation does.
    running
        .attached(&conversation, "nota.txt", b"first note")
        .await?;

    let mut view = View::default();
    let first = create(&conversation, &nina, "files");
    let answer = heard(&mut tab, &conversation, &mut view, first).await?;
    assert_eq!(answer, "[first note].");

    let second = running
        .attached(&conversation, "outra.txt", b"second note")
        .await?;
    tab.until(|frame| frame["type"] == "attachments").await?;
    // Files and turns are told apart by the millisecond.
    tokio::time::sleep(Duration::from_millis(5)).await;
    for expected in ["[second note].", "."] {
        let again = send(&conversation, "files");
        assert_eq!(
            heard(&mut tab, &conversation, &mut view, again).await?,
            expected
        );
    }

    let remove = json!({"type": "removeAttachment", "conversationId": conversation,
        "id": second["id"]});
    // The news of it may come before the reply or after.
    tab.ask(remove).await?;
    let frames = tab.until(|frame| frame["type"] == "attachments").await?;
    let told = frames.last().context("not told")?;
    assert_eq!(told["attachments"].as_array().map(Vec::len), Some(1));
    assert_eq!(running.kept().len(), 1);
    assert_eq!(running.download(&second["id"]).await?.status, 404);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_files_of_a_message_are_saved_at_once_and_only_by_who_reaches_them() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let conversation = new_id();
    running
        .attached(&conversation, "nota.txt", b"first note")
        .await?;
    let second = running
        .attached(&conversation, "Nota.txt", b"second note")
        .await?;
    let first = create(&conversation, &nina, "files");
    let message = first["message"]["id"].as_str().context("no id")?.to_owned();
    let mut view = View::default();
    heard(&mut tab, &conversation, &mut view, first).await?;

    let path = format!("/files-of/{conversation}/{message}");
    let cookie = [("Cookie", running.cookie.as_str())];
    let saved = running.get(&path, &cookie).await?;
    assert_eq!(saved.status, 200);
    for expected in [
        "content-type: application/zip",
        "content-disposition: attachment",
        "x-content-type-options: nosniff",
    ] {
        assert!(saved.head.contains(expected), "{}", saved.head);
    }
    // Stored as they are, so both the names and the words are read in it.
    for expected in ["nota.txt", "first note", "Nota (2).txt", "second note"] {
        assert!(saved.body.contains(expected), "{expected}");
    }

    assert_eq!(running.get(&path, &[]).await?.status, 401);
    let elsewhere = format!("/files-of/{}/{message}", new_id());
    for nothing in [elsewhere, format!("/files-of/{conversation}/{}", new_id())] {
        assert_eq!(
            running.get(&nothing, &cookie).await?.status,
            404,
            "{nothing}"
        );
    }
    // One removed waits in the bin, and is not of what is saved any more.
    let remove = json!({"type": "removeAttachment", "conversationId": conversation,
        "id": second["id"]});
    tab.ask(remove).await?;
    // Told once it is done.
    tab.until(|frame| frame["type"] == "attachments" && frame["attachments"][1].is_null())
        .await?;
    let saved = running.get(&path, &cookie).await?;
    assert!(saved.body.contains("first note"), "{}", saved.body);
    assert!(!saved.body.contains("second note"), "{}", saved.body);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn changes_reach_the_screen_and_open_whole() -> Result<()> {
    let folders = Folders::new()?;
    let project = folders.root.path().join("project");
    fs::write(project.join("a.txt"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n")?;
    engine_lab::repository(&project)?;
    let running = Running::over(folders, PING_EVERY).await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    let conversation = new_id();

    let command = create(&conversation, &nina, "sh echo 10 >> a.txt");
    heard(&mut tab, &conversation, &mut View::default(), command).await?;
    let told = tab.until(|frame| frame["type"] == "changes").await?;
    let changes = &told.last().context("no changes")?["changes"];
    assert_eq!(changes["agentId"], nina.as_str());
    assert_eq!(changes["branch"], "main");
    assert_eq!(changes["files"][0]["path"], "a.txt");
    assert_eq!(changes["files"][0]["added"], 1);
    assert_eq!(changes["files"][0]["lines"][3]["kind"], "added");

    let whole = json!({"type": "wholeFile", "conversationId": conversation, "path": "a.txt"});
    let reply = tab.done(whole).await?.pop().context("no reply")?;
    assert_eq!(reply["lines"].as_array().map(Vec::len), Some(10));
    let other = json!({"type": "wholeFile", "conversationId": conversation, "path": "../x"});
    assert_eq!(tab.refusal(other).await?.1, "missing");

    let mut again = running.tab().await?;
    let open = json!({"type": "open", "conversationId": conversation});
    let frames = again.done(open).await?;
    let shown = frames
        .iter()
        .find(|frame| frame["type"] == "conversation")
        .context("not shown")?;
    assert_eq!(
        shown["conversation"]["changes"]["files"][0]["path"],
        "a.txt"
    );
    running.server.shutdown().await;
    Ok(())
}

#[cfg(target_os = "linux")]
const PIECES: usize = 8 * 1024 * 1024;

impl Running {
    pub(super) async fn changing(&self, method: &str, path: &str, bytes: &[u8]) -> Result<Answer> {
        let origin = self.origin();
        let headers = [
            ("Origin", origin.as_str()),
            ("Cookie", self.cookie.as_str()),
        ];
        self.request(method, path, &headers, bytes).await
    }

    /// Begins to send a document of `bytes` in pieces and returns where its pieces go.
    async fn begun(&self, name: &str, bytes: usize) -> Result<String> {
        let path = format!("/uploads?name={name}&bytes={bytes}");
        let answer = self.changing("POST", &path, b"").await?;
        ensure!(answer.status == 201, "refused: {}", answer.status);
        let sending: Value = serde_json::from_str(&answer.body)?;
        Ok(format!(
            "/uploads/{}",
            sending["id"].as_str().context("no id")?
        ))
    }

    async fn received(&self, upload: &str) -> Result<u64> {
        let answer = self
            .get(upload, &[("Cookie", self.cookie.as_str())])
            .await?;
        let sending: Value = serde_json::from_str(&answer.body)?;
        sending["received"].as_u64().context("nothing told")
    }
}

#[tokio::test]
async fn a_file_sent_in_pieces_goes_on_from_where_it_stopped() -> Result<()> {
    let running = Running::start().await?;
    let upload = running.begun("aviso.txt", 10).await?;
    let first = running
        .changing("PUT", &format!("{upload}?at=0"), b"bom ")
        .await?;
    assert_eq!(first.status, 204);
    assert_eq!(running.received(&upload).await?, 4);
    // One that begins elsewhere is not written, and one past the end neither.
    let elsewhere = running
        .changing("PUT", &format!("{upload}?at=0"), b"bom ")
        .await?;
    assert_eq!(elsewhere.status, 409);
    let early = running
        .changing("POST", &format!("{upload}/done"), b"")
        .await?;
    assert_ne!(early.status, 201);

    running
        .changing("PUT", &format!("{upload}?at=4"), b"dia !!")
        .await?;
    let done = running
        .changing("POST", &format!("{upload}/done"), b"")
        .await?;
    assert_eq!(done.status, 201);
    let item: Value = serde_json::from_str(&done.body)?;
    let path = format!("/documents/{}", item["id"].as_str().context("no id")?);
    let back = running
        .get(&path, &[("Cookie", running.cookie.as_str())])
        .await?;
    assert_eq!(back.body, "bom dia !!");

    let given_up = running.begun("outro.txt", 10).await?;
    let cancelled = running.changing("DELETE", &given_up, b"").await?;
    assert_eq!(cancelled.status, 204);
    assert!(running.received(&given_up).await.is_err());
    running.server.shutdown().await;
    Ok(())
}

/// The memory this process holds, in bytes. Only Linux tells it in a file.
#[cfg(target_os = "linux")]
fn resident() -> Result<u64> {
    let status = fs::read_to_string("/proc/self/status")?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .context("no memory told")?;
    let kilobytes: u64 = line.trim().trim_end_matches(" kB").parse()?;
    Ok(kilobytes * 1024)
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_file_of_1_gb_does_not_stay_in_the_memory_of_the_server() -> Result<()> {
    const WHOLE: usize = 1024 * 1024 * 1024;
    let running = Running::start().await?;
    let upload = running.begun("video.bin", WHOLE).await?;
    let piece = vec![7; PIECES];
    let before = resident()?;
    let mut most = before;
    for at in (0..WHOLE).step_by(PIECES) {
        let sent = running
            .changing("PUT", &format!("{upload}?at={at}"), &piece)
            .await?;
        assert_eq!(sent.status, 204);
        most = most.max(resident()?);
    }
    let done = running
        .changing("POST", &format!("{upload}/done"), b"")
        .await?;
    assert_eq!(done.status, 201);
    // Other tests share the process: holding the file would still go far past this.
    let grown = most.max(resident()?).saturating_sub(before);
    assert!(grown < 512 * 1024 * 1024, "grew {grown} bytes");
    running.server.shutdown().await;
    Ok(())
}
