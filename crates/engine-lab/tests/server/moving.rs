//! The one file with everything, made to move to another machine.

use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use anarchy_platform::files::symlink;
use anarchy_server::{export, restore};
use flate2::read::GzDecoder;
use rusqlite::Connection;
use tar::{Archive, EntryType};

use super::*;

const SECRET: &str = "sk-only-for-this-machine-4f1c9a";
const NUMBER: &str = "AB-123456789";
const STRANGE: &str = "naïve ☂ $(touch x) 'quoted'.txt";

/// Every entry by its path: its kind, and its content or where it leads.
struct Unpacked {
    entries: HashMap<String, (EntryType, Vec<u8>)>,
    /// Everything, decompressed, to search.
    bytes: Vec<u8>,
}

impl Unpacked {
    fn of(packed: &[u8]) -> Result<Self> {
        let mut bytes = Vec::new();
        GzDecoder::new(packed).read_to_end(&mut bytes)?;
        let mut entries = HashMap::new();
        for entry in Archive::new(bytes.as_slice()).entries()? {
            let mut entry = entry?;
            let path = entry
                .path()?
                .to_string_lossy()
                .trim_end_matches('/')
                .to_owned();
            let kind = entry.header().entry_type();
            let mut content = Vec::new();
            match entry.link_name()? {
                Some(target) => content = target.to_string_lossy().into_owned().into_bytes(),
                None => {
                    entry.read_to_end(&mut content)?;
                }
            }
            ensure!(
                entries.insert(path.clone(), (kind, content)).is_none(),
                "{path} twice"
            );
        }
        Ok(Self { entries, bytes })
    }

    fn text(&self, path: &str) -> Option<&str> {
        let (_, content) = self.entries.get(path)?;
        std::str::from_utf8(content).ok()
    }

    fn database(&self) -> Result<(&str, &[u8])> {
        let found = self.entries.iter().find(|(path, _)| path.ends_with(".db"));
        let (path, (_, content)) = found.context("no database")?;
        ensure!(path.starts_with("anarchy-"), "{path}");
        Ok((path, content))
    }

    fn holds(&self, needle: &[u8]) -> bool {
        self.bytes.windows(needle.len()).any(|one| one == needle)
    }
}

/// Puts files in the folders, made as needed.
fn write(root: &Path, files: &[(&str, &str)]) -> Result<()> {
    for (path, content) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().context("a folder")?)?;
        fs::write(path, content)?;
    }
    Ok(())
}

/// A team with two projects of the same name, an agent with a folder of its own, a secret and
/// files of every kind.
async fn lived_in() -> Result<(Running, Tab)> {
    let running = Running::start().await?;
    let root = running.folders.root.path().to_owned();
    write(
        &root,
        &[
            ("a/site/index.html", "first"),
            ("a/site/.env", "KEPT=1"),
            (&format!("a/site/{STRANGE}"), "strange"),
            ("a/site/node_modules/big/index.js", "rebuilt"),
            ("a/site/target/notes.txt", "mine"),
            ("b/site/index.html", "second"),
            ("own/plan.md", "the plan"),
        ],
    )?;
    // Written with the separator of this system, which a link does not take otherwise.
    let site = root.join("a").join("site");
    symlink(&root.join("secret.txt"), &site.join("leaves"))?;
    let climbs: PathBuf = ["..", "..", "secret.txt"].iter().collect();
    symlink(&climbs, &site.join("climbs"))?;
    symlink(&site.join("index.html"), &site.join("stays"))?;
    let mut tab = running.tab().await?;
    for project in ["a/site", "b/site"] {
        let path = root.join(project);
        tab.add_project(path.to_str().context("a path")?).await?;
    }
    // The first bot somebody makes is their main one, whose folder goes by a name of its own.
    tab.new_agent("Lia").await?;
    let nina = tab.new_agent("Nina").await?;
    let mut own = profile("Nina", "claude");
    own["folder"] = root.join("own").to_str().context("a path")?.into();
    tab.done(json!({"type": "updateAgent", "agentId": nina, "profile": own}))
        .await?;
    tab.settings(json!({
        "type": "putSecret", "id": "token", "name": "TOKEN", "value": SECRET, "agentIds": [nina],
    }))
    .await?;
    let item = json!({
        "kind": "document", "title": "Passaporte",
        "data": {"number": NUMBER, "expires": "2099-01-31"},
    });
    let save = json!({"type": "saveItem", "item": item});
    let saved = tab.reply_to(save, "item").await?;
    // Changed once, so that its history holds the number too.
    let renamed = json!({"id": saved["id"], "title": "Passaporte novo"});
    tab.reply_to(json!({"type": "saveItem", "item": renamed}), "item")
        .await?;
    Ok((running, tab))
}

/// The bytes of a download. Asked in HTTP/1.0, they come as they are, to the end.
pub(super) async fn download(running: &Running, path: &str) -> Result<(u16, String, Vec<u8>)> {
    download_as(running, path, &running.cookie).await
}

/// [`download`], for another browser.
pub(super) async fn download_as(
    running: &Running,
    path: &str,
    cookie: &str,
) -> Result<(u16, String, Vec<u8>)> {
    let request = format!(
        "GET {path} HTTP/1.0\r\nHost: {}\r\nCookie: {cookie}\r\n\r\n",
        running.host
    );
    let mut socket = TcpStream::connect(&running.host).await?;
    socket.write_all(request.as_bytes()).await?;
    let mut answer = Vec::new();
    timeout(PATIENCE, socket.read_to_end(&mut answer)).await??;
    let end = answer.windows(4).position(|one| one == b"\r\n\r\n");
    let end = end.context("not an answer")?;
    let head = String::from_utf8_lossy(&answer[..end]).to_lowercase();
    let status = head.split(' ').nth(1).context("no status")?.parse()?;
    Ok((status, head, answer.split_off(end + 4)))
}

fn column(database: &Path, sql: &str) -> Result<Vec<String>> {
    let connection = Connection::open(database)?;
    let mut query = connection.prepare(sql)?;
    let found = query.query_map([], |row| row.get(0))?;
    Ok(found.collect::<Result<_, _>>()?)
}

#[tokio::test]
async fn everything_goes_in_one_file_and_nothing_that_only_works_here() -> Result<()> {
    let (running, mut tab) = lived_in().await?;
    let root = running.folders.root.path().to_owned();
    let database = root.join("data/anarchy.db");
    let sealed: Vec<u8> =
        Connection::open(&database)?
            .query_row("SELECT value FROM secrets", [], |row| row.get(0))?;
    let before = column(&database, "SELECT path FROM projects ORDER BY path")?;
    let number = column(&database, "SELECT data ->> '$.number.value' FROM items")?;
    let number = number.first().context("nothing sealed")?.clone();

    let told = tab
        .reply_to(json!({"type": "exportPlan"}), "exportPlan")
        .await?;
    let address = tab.reply_to(json!({"type": "export"}), "link").await?;
    let address = address.as_str().context("no address")?;
    let (status, head, packed) = download(&running, address).await?;
    let again = download(&running, address).await?.0;

    assert_eq!((status, again), (200, 404), "{head}");
    assert!(head.contains("content-disposition: attachment; filename=\"anarchy-"));
    assert_eq!(told["needsCode"], false);
    assert_eq!(told["typedAgain"]["secrets"], json!(["TOKEN"]));
    assert_eq!(told["typedAgain"]["items"], json!(["Passaporte novo"]));
    assert_eq!((&told["links"], &told["rebuilt"]), (&json!(2), &json!(1)));
    let unpacked = Unpacked::of(&packed)?;
    for (path, content) in [
        ("projects/site/index.html", "first"),
        ("projects/site/.env", "KEPT=1"),
        ("projects/site/target/notes.txt", "mine"),
        ("projects/site-2/index.html", "second"),
        ("projects/own/plan.md", "the plan"),
        (&format!("projects/site/{STRANGE}"), "strange"),
    ] {
        assert_eq!(unpacked.text(path), Some(content), "{path}");
    }
    assert_eq!(
        unpacked.entries.get("projects/site/stays"),
        Some(&(EntryType::Symlink, b"index.html".to_vec()))
    );
    for path in [
        "projects/site/leaves",
        "projects/site/climbs",
        "projects/site/node_modules",
    ] {
        assert!(!unpacked.entries.contains_key(path), "{path}");
    }
    let key = fs::read(root.join("data/vault.key"))?;
    let kept = [SECRET, NUMBER, &number].map(str::as_bytes);
    for left in kept
        .into_iter()
        .chain([&sealed[..], &key, b"not for the browser"])
    {
        assert!(!unpacked.holds(left), "{}", String::from_utf8_lossy(left));
    }

    let (name, content) = unpacked.database()?;
    let moved = root.join(name);
    fs::write(&moved, content)?;
    let there = root.join("there");
    restore(&there, None, &moved)?;
    let there = there.join("anarchy.db");
    assert_eq!(
        column(&there, "SELECT path FROM projects ORDER BY path")?,
        ["/projects/project", "/projects/site", "/projects/site-2"]
    );
    assert_eq!(
        column(&there, "SELECT folder FROM agents WHERE name = 'Nina'")?,
        ["/projects/own"]
    );
    assert_eq!(column(&there, "SELECT name FROM secrets")?, ["TOKEN"]);
    for data in [
        "SELECT data FROM items",
        "SELECT before -> '$.data' FROM item_changes WHERE before IS NOT NULL",
    ] {
        assert_eq!(
            column(&there, data)?,
            [r#"{"expires":"2099-01-31"}"#],
            "{data}"
        );
    }
    for gone in [
        "SELECT id FROM browsers",
        "SELECT name FROM secrets WHERE length(value) > 0",
        "SELECT session FROM sessions",
    ] {
        assert!(column(&there, gone)?.is_empty(), "{gone}");
    }
    // What is here stays as it was.
    assert_eq!(
        column(&database, "SELECT path FROM projects ORDER BY path")?,
        before
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_command_writes_the_same_file_and_never_over_another() -> Result<()> {
    let (running, tab) = lived_in().await?;
    drop(tab);
    let root = running.folders.root.path().to_owned();
    write(&root, &[("extra/note.md", "also this")])?;
    // As left by a process that died while making one.
    write(&root, &[("data/moving-left.db", "a whole database")])?;
    let into = root.join("a/site/move.tar.gz");
    let data = root.join("data");
    let extra = root.join("extra");

    let mut told = 0;
    export(&data, None, Some(&extra), &into, |plan| told = plan.files)?;
    let again = export(&data, None, None, &into, |_| {});

    assert!(again.is_err(), "wrote over a file");
    assert!(told > 0);
    let unpacked = Unpacked::of(&fs::read(&into)?)?;
    assert_eq!(unpacked.text("projects/extra/note.md"), Some("also this"));
    assert!(!unpacked.entries.contains_key("projects/site/move.tar.gz"));
    running.server.shutdown().await;
    let running = Running::over(running.folders, PING_EVERY).await?;
    // No copy of the database is left behind.
    let left: Vec<PathBuf> = fs::read_dir(&data)?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.to_string_lossy().contains("moving-"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn from_outside_the_download_takes_the_code() -> Result<()> {
    let running = Running::public().await?;
    let mut tab = running.tab().await?;

    let (_, reason) = tab
        .refusal(json!({"type": "export", "code": "not it"}))
        .await?;
    let code = running.server.code();
    let address = tab
        .reply_to(json!({"type": "export", "code": code}), "link")
        .await?;

    assert_eq!(reason, "wrongCode");
    assert!(
        address
            .as_str()
            .is_some_and(|it| it.starts_with("/export/"))
    );
    running.server.shutdown().await;
    Ok(())
}
