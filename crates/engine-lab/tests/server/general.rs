//! The general settings: changing the program to a newer version, and restarting.

use std::{
    fs,
    process::Command,
    sync::{Arc, Mutex, PoisonError},
};

use anyhow::anyhow;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use engine_lab::sha256_hex;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use tokio::net::TcpListener;

use super::*;

/// The name of the package of this computer in a release.
const PACKAGE: &str = if cfg!(windows) {
    "anarchy-bot-windows-x64.zip"
} else if cfg!(target_os = "macos") {
    "anarchy-bot-macos-arm64.tar.gz"
} else if cfg!(target_arch = "aarch64") {
    "anarchy-bot-linux-arm64.tar.gz"
} else {
    "anarchy-bot-linux-x64.tar.gz"
};
const OLD: &str = "the program there is";
/// Where the files of the release of the version that runs are.
const OWN_RELEASE: &str = concat!("/download/v", env!("CARGO_PKG_VERSION"), "/");

/// How a release is wrong, or what is special about it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// The published sum is of something else.
    Sum,
    /// The package stops in the middle.
    Cut,
    /// It never comes.
    Stuck,
    /// It comes whole, and what is in it does not start. Signed by the spare key.
    Broken,
    Older,
    /// Signed by a key the program does not carry.
    Stranger,
    /// One byte of the file of the release changed after it was signed.
    Changed,
    /// The newest version is one not to be taken.
    Stopped,
}

/// A key to sign releases with, made for one test.
fn key() -> Result<Ed25519KeyPair> {
    let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .map_err(|_| anyhow!("no key was made"))?;
    Ed25519KeyPair::from_pkcs8(made.as_ref()).map_err(|_| anyhow!("the key was not read"))
}

/// The line of the public key, as `openssl pkey -pubout` writes it.
fn public(key: &Ed25519KeyPair) -> String {
    let before = [48, 42, 48, 5, 6, 3, 43, 101, 112, 3, 33, 0];
    STANDARD.encode([&before[..], key.public_key().as_ref()].concat())
}

/// A file and its signature, as a release tells them.
fn signed(told: &Value, key: &Ed25519KeyPair) -> (Vec<u8>, Vec<u8>) {
    let told = told.to_string().into_bytes();
    let signature = key.sign(&told).as_ref().to_vec();
    (told, signature)
}

/// A page of releases of this machine, with one release.
struct Releases {
    address: String,
    /// The key of the list of the store, apart from those of the releases.
    list: Ed25519KeyPair,
    /// The public keys the program is to take as ours.
    keys: String,
    main: Ed25519KeyPair,
    /// What `stable.json` says, to be told again in another way.
    told: Value,
    /// The file of the release and its signature, as served now.
    file: Served,
    /// `test.json` and its signature, once there is one.
    tried: Arc<Mutex<Option<Signed>>>,
    /// Other files, by their path.
    others: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

/// A file of a release and its signature.
type Signed = (Vec<u8>, Vec<u8>);
type Served = Arc<Mutex<Signed>>;

fn now_told<T: Clone>(served: &Mutex<T>) -> T {
    served
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

impl Releases {
    async fn serving(flaw: Flaw) -> Result<Self> {
        let folder = tempfile::tempdir()?;
        let program = format!("anarchy-bot{}", std::env::consts::EXE_SUFFIX);
        fs::write(folder.path().join(&program), "not a program")?;
        // Every system we run on has one that writes its own kind of package.
        let packed = Command::new("tar")
            .args(["-a", "-cf", PACKAGE, &program])
            .current_dir(folder.path())
            .status()?;
        ensure!(packed.success(), "could not pack");
        let package = fs::read(folder.path().join(PACKAGE))?;
        let sum = match flaw {
            Flaw::Sum => "0".repeat(64),
            _ => sha256_hex(&package),
        };

        let (main, spare, stranger) = (key()?, key()?, key()?);
        let version = if flaw == Flaw::Older {
            "0.0.0"
        } else {
            "99.0.0"
        };
        let stopped: &[&str] = match flaw {
            Flaw::Stopped => &["99.0.0"],
            _ => &[],
        };
        let told = json!({
            "channel": "stable",
            "version": version,
            "serial": 7,
            "share": 100,
            "stopped": stopped,
            "packages": [{"name": PACKAGE, "size": package.len(), "sha256": sum}],
        });
        let signer = match flaw {
            Flaw::Broken => &spare,
            Flaw::Stranger => &stranger,
            _ => &main,
        };
        let mut file = signed(&told, signer);
        if flaw == Flaw::Changed {
            // Still a file that reads well, of another number.
            let serial = String::from_utf8(file.0)?.replace("\"serial\":7", "\"serial\":8");
            file.0 = serial.into_bytes();
        }
        let file = Arc::new(Mutex::new(file));
        let tried = Arc::new(Mutex::new(None::<Signed>));
        let others = Arc::new(Mutex::new(HashMap::<String, Vec<u8>>::new()));

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = format!("http://{}", listener.local_addr()?);
        let (served, served_tried) = (Arc::clone(&file), Arc::clone(&tried));
        let served_others = Arc::clone(&others);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let served = Arc::clone(&served);
                let tried = Arc::clone(&served_tried);
                let others = Arc::clone(&served_others);
                let package = package.clone();
                tokio::spawn(async move {
                    let mut asked = [0; 4096];
                    let read = socket.read(&mut asked).await?;
                    let asked = String::from_utf8_lossy(&asked[..read]);
                    let path = asked.split(' ').nth(1).unwrap_or_default();
                    let (told, signature) = now_told(&served);
                    let tried = now_told(&tried);
                    let is_package = path.ends_with(PACKAGE);
                    let other = now_told(&others).remove(path);
                    let body = match path {
                        _ if other.is_some() => other,
                        // What was not put there, of the release of the version that runs.
                        _ if path.starts_with(OWN_RELEASE) => None,
                        "/latest/download/stable.json" => Some(told),
                        "/latest/download/stable.json.sig" => Some(signature),
                        "/latest/download/test.json" => tried.map(|(told, _)| told),
                        "/latest/download/test.json.sig" => tried.map(|(_, signature)| signature),
                        _ => Some(package),
                    };
                    let Some(body) = body else {
                        let head = "HTTP/1.1 404 Not Found\r\nConnection: close\r\n\
                                    Content-Length: 0\r\n\r\n";
                        socket.write_all(head.as_bytes()).await?;
                        return socket.shutdown().await;
                    };
                    if is_package && flaw == Flaw::Stuck {
                        std::future::pending::<()>().await;
                    }
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    );
                    socket.write_all(head.as_bytes()).await?;
                    let sent = match is_package && flaw == Flaw::Cut {
                        true => body.len() / 2,
                        false => body.len(),
                    };
                    socket.write_all(&body[..sent]).await?;
                    socket.shutdown().await
                });
            }
        });
        Ok(Self {
            address,
            list: key()?,
            keys: format!("{}\n{}\n", public(&main), public(&spare)),
            main,
            told,
            file,
            tried,
            others,
        })
    }

    /// The release as it is told, with `change` made to it, well signed.
    fn changed(&self, change: impl FnOnce(&mut Value)) -> (Vec<u8>, Vec<u8>) {
        let mut told = self.told.clone();
        change(&mut told);
        signed(&told, &self.main)
    }

    /// Serves from now on the release with `change` made to it.
    fn tells(&self, change: impl FnOnce(&mut Value)) {
        *self.file.lock().unwrap_or_else(PoisonError::into_inner) = self.changed(change);
    }

    /// Keeps the app of the version that runs beside its signed file, both as given.
    fn keeps_the_app(&self, sum: &str, app: &[u8], signer: &Ed25519KeyPair) {
        let version = env!("CARGO_PKG_VERSION");
        let mut told = self.told.clone();
        told["version"] = json!(version);
        told["changes"] = json!({"pt": [{"icon": "shield", "title": "Consertos", "text": "t"}]});
        told["packages"] = json!([{"name": "anarchy-bot.apk", "size": app.len(), "sha256": sum}]);
        let (told, signature) = signed(&told, signer);

        let files = [
            ("stable.json", told),
            ("stable.json.sig", signature),
            ("anarchy-bot.apk", app.to_vec()),
        ];
        let mut others = self.others.lock().unwrap_or_else(PoisonError::into_inner);
        others.extend(
            files
                .into_iter()
                .map(|(name, content)| (format!("{OWN_RELEASE}{name}"), content)),
        );
    }

    /// Serves once the list of the store made by `change`, signed by `signer`.
    fn keeps_the_list(&self, signer: &Ed25519KeyPair, serial: u64, change: Value) {
        let mut list = json!({
            "list": "store", "format": 1, "version": env!("CARGO_PKG_VERSION"), "serial": serial,
            "services": [{"key": "todoist", "name": "Todoist", "subject": "tasks",
                "address": "https://ai.todoist.net/mcp", "enters": "browser",
                "site": "https://todoist.com"}],
        });
        if let (Some(list), Some(change)) = (list.as_object_mut(), change.as_object()) {
            list.extend(change.clone());
        }
        let (list, signature) = signed(&list, signer);
        let files = [
            ("store-list.json", list),
            ("store-list.json.sig", signature),
        ];
        let mut others = self.others.lock().unwrap_or_else(PoisonError::into_inner);
        others.extend(
            files
                .into_iter()
                .map(|(name, content)| (format!("/latest/download/{name}"), content)),
        );
    }

    /// Serves `test.json` too, of this version.
    fn tries(&self, version: &str) {
        let tried = self.changed(|told| {
            told["channel"] = json!("test");
            told["version"] = json!(version);
        });
        *self.tried.lock().unwrap_or_else(PoisonError::into_inner) = Some(tried);
    }
}

/// A server whose program is a file of its folders, and whose releases are these.
async fn updating(releases: &Releases) -> Result<(Running, Tab, PathBuf)> {
    updating_over(Folders::new()?, releases).await
}

async fn updating_over(folders: Folders, releases: &Releases) -> Result<(Running, Tab, PathBuf)> {
    updating_with(folders, releases, None).await
}

async fn updating_with(
    folders: Folders,
    releases: &Releases,
    updater: Option<PathBuf>,
) -> Result<(Running, Tab, PathBuf)> {
    let program = folders
        .root
        .path()
        .join(format!("anarchy-bot{}", std::env::consts::EXE_SUFFIX));
    fs::write(&program, OLD)?;
    let mut config = folders.config(PING_EVERY);
    config.updates = Updates {
        program: Some(program.clone()),
        releases: Some(releases.address.clone()),
        keys: Some(releases.keys.clone()),
        list_keys: Some(public(&releases.list)),
        contained: false,
        managed: updater.is_some(),
        updater,
        in_volume: false,
        packaged: None,
        warning: None,
    };
    let running = Running::configured(folders, config).await?;
    let tab = running.tab().await?;
    Ok((running, tab, program))
}

impl Tab {
    /// The general settings a command answers with.
    async fn general(&mut self, command: Value) -> Result<Value> {
        let frames = self.done(command).await?;
        Ok(frames.last().context("no reply")?["general"].clone())
    }

    /// The program, once it is busy with nothing.
    async fn settled(&mut self) -> Result<Value> {
        timeout(PATIENCE, async {
            loop {
                let general = self.general(json!({"type": "general"})).await?;
                if general["program"]["busy"].is_null() {
                    return Ok(general["program"].clone());
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await?
    }
}

/// Asks for an update from these releases, and returns the program as told once it settled,
/// having checked that nothing of it was changed.
async fn left_as_it_was(flaw: Flaw) -> Result<Value> {
    let releases = Releases::serving(flaw).await?;
    let (running, mut tab, program) = updating(&releases).await?;

    tab.done(json!({"type": "updateProgram"})).await?;
    let told = tab.settled().await?;

    assert_eq!(fs::read_to_string(&program)?, OLD);
    running.server.shutdown().await;
    Ok(told)
}

#[tokio::test]
async fn what_does_not_come_as_published_or_does_not_start_changes_nothing() -> Result<()> {
    for (flaw, problem) in [
        (Flaw::Sum, "checksum"),
        (Flaw::Stranger, "checksum"),
        (Flaw::Changed, "checksum"),
        (Flaw::Cut, "unreachable"),
        (Flaw::Broken, "start"),
    ] {
        assert_eq!(left_as_it_was(flaw).await?["problem"], problem);
    }
    Ok(())
}

#[tokio::test]
async fn an_older_release_or_a_stopped_one_is_not_taken() -> Result<()> {
    for flaw in [Flaw::Older, Flaw::Stopped] {
        let told = left_as_it_was(flaw).await?;

        assert!(
            told["latest"].is_null() && told["problem"].is_null(),
            "{told}"
        );
        assert!(told["lookedAt"].is_i64());
    }
    Ok(())
}

#[tokio::test]
async fn the_list_of_the_store_is_taken_only_signed_by_its_own_key() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, mut tab, _) = updating(&releases).await?;
    let out = |settings: &Value| settings["store"]["gone"].clone();

    // The key of the releases does not sign the list, and an older number is not taken again.
    for (signer, serial, gone) in [
        (&releases.main, 5, Value::Null),
        (&releases.list, 5, json!(["notion"])),
        (&releases.list, 4, json!(["notion"])),
    ] {
        let change = match serial {
            5 => json!({"left": ["notion"]}),
            _ => json!({"down": ["todoist"]}),
        };
        releases.keeps_the_list(signer, serial, change);
        tab.looked().await?;
        let settings = tab.settings(json!({"type": "settings"})).await?;
        assert_eq!(out(&settings), gone, "{settings}");
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_file_of_a_lower_number_than_one_seen_is_refused() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, mut tab, program) = updating(&releases).await?;
    tab.done(json!({"type": "lookProgram"})).await?;
    assert_eq!(tab.settled().await?["latest"], "99.0.0");

    releases.tells(|told| told["serial"] = json!(6));
    tab.done(json!({"type": "lookProgram"})).await?;

    assert_eq!(tab.settled().await?["problem"], "checksum");
    assert_eq!(fs::read_to_string(&program)?, OLD);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn two_who_ask_to_update_at_once_get_one_update() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, mut tab, _) = updating(&releases).await?;
    let mut other = running.tab().await?;

    let told = tab.general(json!({"type": "updateProgram"})).await?;
    let refusal = other.refusal(json!({"type": "updateProgram"})).await?;

    assert_eq!(told["program"]["busy"], "updating");
    assert_eq!(refusal.1, "busy");
    running.server.shutdown().await;
    Ok(())
}

/// Catches a server on a machine that may not write its program, which only said to type a
/// command: it has to ask by an empty file, copy the data and wait to be told no bot is in the way
/// before the system changes the program, and say what the system says went wrong.
#[tokio::test]
async fn a_server_that_may_not_write_its_program_asks_the_system_to_change_it() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let folders = Folders::new()?;
    let data = folders.root.path().join("data");
    let system = folders.root.path().join("system");
    fs::create_dir(&system)?;
    let (running, mut tab, program) =
        updating_with(folders, &releases, Some(system.clone())).await?;
    let [wanted, go] = ["wanted", "go"].map(|name| data.join("update").join(name));
    let appears = async |file: &Path| {
        timeout(PATIENCE, async {
            while !file.exists() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
    };

    let told = tab.general(json!({"type": "updateProgram"})).await?;
    assert_eq!(told["program"]["contained"], false, "{told}");
    appears(&wanted).await?;
    assert_eq!(fs::metadata(&wanted)?.len(), 0);
    assert!(!go.exists());
    fs::write(system.join("result"), "ready 99.0.0")?;
    appears(&go).await?;
    assert!(fs::read_dir(data.join("backups"))?.next().is_some());
    fs::write(system.join("result"), "failed checksum")?;

    assert_eq!(tab.settled().await?["problem"], "checksum");
    running.server.shutdown().await;
    assert_eq!(fs::read_to_string(&program)?, OLD);
    Ok(())
}

#[tokio::test]
async fn a_restart_waits_for_the_bots_unless_it_is_wanted_at_once() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let asked = running.server.restart_asked();
    tokio::pin!(asked);
    tab.done(create(&new_id(), &nina, "use bash make")).await?;
    tab.workspace_where(|it| it["requests"][0]["approval"]["command"] == "make")
        .await?;
    // One waits for the person, and another talks on: only that one is waited for.
    let talking = new_id();
    tab.done(create(&talking, &nina, "slow")).await?;
    tab.until(|frame| frame["type"] == "text" && frame["conversationId"] == talking.as_str())
        .await?;

    let told = tab
        .general(json!({"type": "restart", "atOnce": false}))
        .await?;

    assert_eq!(told["atWork"].as_array().map(Vec::len), Some(1), "{told}");
    assert_eq!(told["atWork"][0]["agentId"], nina.as_str());
    assert_eq!(told["program"]["busy"], "restarting");
    let early = timeout(Duration::from_secs(1), &mut asked).await;
    assert!(early.is_err(), "did not wait");
    tab.done(json!({"type": "restart", "atOnce": true})).await?;
    timeout(PATIENCE, asked).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn who_else_is_there_is_warned_before_a_restart_and_may_ask_for_more_time() -> Result<()> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.updates.warning = Some(Duration::from_secs(60));
    let running = Running::configured(folders, config).await?;
    let mut owner = running.tab().await?;
    let (mut bia, _) = running.member(&mut owner, "Bia").await?;
    let asked = running.server.restart_asked();
    tokio::pin!(asked);

    owner
        .done(json!({"type": "restart", "atOnce": false}))
        .await?;
    let told = bia
        .workspace_where(|it| it["restarting"]["at"].is_i64())
        .await?;
    let at = told["restarting"]["at"].as_i64().context("no time")?;
    bia.done(json!({"type": "postponeRestart"})).await?;
    bia.workspace_where(|it| {
        let later = it["restarting"]["at"].as_i64();
        later.is_some_and(|later| later >= at + 10 * 60 * 1000)
    })
    .await?;
    let early = timeout(Duration::from_secs(1), &mut asked).await;
    assert!(early.is_err(), "did not wait");

    owner
        .done(json!({"type": "restart", "atOnce": true}))
        .await?;
    timeout(PATIENCE, asked).await?;
    running.server.shutdown().await;
    Ok(())
}

/// A server that starts remembering this of new versions, in the file it keeps it in.
async fn remembering(releases: &Releases, file: &str, content: &Value) -> Result<(Running, Tab)> {
    let folders = Folders::new()?;
    let kept = folders.root.path().join("data/update");
    fs::create_dir_all(&kept)?;
    fs::write(kept.join(file), content.to_string())?;
    let (running, tab, _) = updating_over(folders, releases).await?;
    Ok((running, tab))
}

impl Tab {
    /// Picks the hour and the kind of versions, and returns the program once it settled.
    async fn set_updates(&mut self, at_night: bool, test: bool) -> Result<Value> {
        self.done(json!({"type": "setUpdates", "atNight": at_night, "test": test}))
            .await?;
        self.settled().await
    }

    /// The program after a look the person asked for.
    async fn looked(&mut self) -> Result<Value> {
        self.done(json!({"type": "lookProgram"})).await?;
        self.settled().await
    }
}

#[tokio::test]
async fn the_hour_and_the_kind_of_versions_are_kept_over_a_restart() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (mut running, mut tab, _) = updating(&releases).await?;
    let told = tab.settled().await?;
    assert_eq!(
        (&told["atNight"], &told["test"]),
        (&json!(false), &json!(false))
    );

    for (at_night, test) in [(true, true), (true, false), (false, true), (false, false)] {
        tab.set_updates(at_night, test).await?;
        let Running {
            server, folders, ..
        } = running;
        server.shutdown().await;
        (running, tab, _) = updating_over(folders, &releases).await?;

        let told = tab.settled().await?;

        assert_eq!(
            (&told["atNight"], &told["test"]),
            (&json!(at_night), &json!(test))
        );
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn it_is_heard_of_by_itself_only_when_the_share_reaches_the_number_drawn() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let draws = json!({"draws": {"99.0.1": 1, "99.0.2": 50, "99.0.3": 100}});
    let (running, mut tab) = remembering(&releases, "state.json", &draws).await?;

    // With no `test.json`, changing the kind of versions looks by itself at the stable ones.
    let mut test = false;
    for (version, share, heard) in [
        ("99.0.1", 0, false),
        ("99.0.1", 1, true),
        ("99.0.2", 49, false),
        ("99.0.2", 50, true),
        ("99.0.3", 99, false),
        ("99.0.3", 100, true),
    ] {
        releases.tells(|told| {
            told["version"] = json!(version);
            told["share"] = json!(share);
        });
        test = !test;

        let told = tab.set_updates(false, test).await?;

        assert_eq!(
            told["latest"] == version,
            heard,
            "{version} at {share}: {told}"
        );
    }
    releases.tells(|told| {
        told["version"] = json!("99.0.4");
        told["share"] = json!(0);
    });
    assert_eq!(tab.looked().await?["latest"], "99.0.4", "asked for");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn one_gone_back_from_is_heard_of_only_when_asked_for_and_the_next_one_by_itself()
-> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let went = json!({"version": "99.0.0"});
    let (running, mut tab) = remembering(&releases, "went-back.json", &went).await?;

    let told = tab.set_updates(false, true).await?;
    assert!(told["latest"].is_null(), "{told}");
    assert_eq!(told["wentBack"]["version"], "99.0.0");

    assert_eq!(tab.looked().await?["latest"], "99.0.0");

    releases.tells(|told| told["version"] = json!("99.0.1"));
    assert_eq!(tab.set_updates(false, false).await?["latest"], "99.0.1");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_stopped_version_is_not_heard_of_and_one_already_shown_is_said_to_be_stopped()
-> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, mut tab, _) = updating(&releases).await?;
    let stop = |told: &mut Value| told["stopped"] = json!(["99.0.0"]);

    releases.tells(stop);
    let told = tab.looked().await?;
    assert!(
        told["latest"].is_null() && told["stopped"].is_null(),
        "{told}"
    );

    releases.tells(|_| {});
    assert_eq!(tab.looked().await?["latest"], "99.0.0");

    releases.tells(stop);
    let told = tab.looked().await?;
    assert!(told["latest"].is_null(), "{told}");
    assert_eq!(told["stopped"], "99.0.0");

    releases.tells(|told| {
        stop(told);
        told["version"] = json!("99.0.1");
    });
    let told = tab.looked().await?;
    assert_eq!(told["latest"], "99.0.1");
    assert!(told["stopped"].is_null(), "{told}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_test_versions_are_heard_of_only_by_who_asks_for_them() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    releases.tries("99.1.0");
    let (running, mut tab, _) = updating(&releases).await?;

    assert_eq!(tab.looked().await?["latest"], "99.0.0");
    assert_eq!(tab.set_updates(false, true).await?["latest"], "99.1.0");
    assert_eq!(tab.set_updates(false, false).await?["latest"], "99.0.0");

    releases.tells(|told| told["version"] = json!("99.2.0"));
    assert_eq!(tab.set_updates(false, true).await?["latest"], "99.2.0");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_words_on_what_changed_come_with_the_newer_version() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, mut tab, _) = updating(&releases).await?;
    let item = json!({"icon": "calendar", "title": "Horários", "text": "O bot avisa antes."});
    releases.tells(|told| told["changes"] = json!({"pt": [item.clone()], "en": [item.clone()]}));

    let told = tab.looked().await?;

    assert_eq!(told["changes"]["version"], "99.0.0");
    assert_eq!(told["changes"]["pt"], json!([item]));
    running.server.shutdown().await;
    Ok(())
}

/// A server whose release has the app, and the releases it asks, which serve while they are held.
async fn with_the_app(app: &[u8]) -> Result<(Releases, Running)> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    releases.keeps_the_app(&sha256_hex(app), app, &releases.main);
    let (running, _, _) = updating(&releases).await?;
    Ok((releases, running))
}

#[tokio::test]
async fn the_app_of_this_version_is_told_and_handed_only_to_who_entered() -> Result<()> {
    let app = b"the app of the phone";
    let (_releases, running) = with_the_app(app).await?;
    let cookie = [("Cookie", running.cookie.as_str())];

    assert_eq!(running.get("/app/android", &[]).await?.status, 401);
    let told = running.get("/app/android", &cookie).await?;
    let handed = running.get("/app/android/apk", &cookie).await?;

    let told: Value = serde_json::from_str(&told.body)?;
    assert_eq!(told["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(told["bytes"], app.len());
    assert_eq!(told["changes"]["pt"][0]["title"], "Consertos");
    assert_eq!((handed.status, handed.body.as_bytes()), (200, &app[..]));
    running.server.shutdown().await;
    Ok(())
}

/// Catches a code that opens another package than this version's, one offered where the release has
/// no app, and the question answered to who did not enter.
#[tokio::test]
async fn the_code_to_install_opens_the_package_of_this_version_and_is_offered_only_when_there_is_one()
-> Result<()> {
    const ASKED: &str = "/app/android/install";
    let (_releases, running) = with_the_app(b"the app of the phone").await?;
    let cookie = [("Cookie", running.cookie.as_str())];

    assert_eq!(running.get(ASKED, &[]).await?.status, 401);
    let told: Value = serde_json::from_str(&running.get(ASKED, &cookie).await?.body)?;

    let package = format!("/download/v{}/anarchy-bot.apk", env!("CARGO_PKG_VERSION"));
    let opens = told["android"]["open"].as_str().context("no code")?;
    assert!(opens.ends_with(&package), "{opens}");
    assert!(told["android"]["side"].as_i64() > Some(0), "{told}");
    // A computer of no account has no site to install from on an iPhone.
    assert_eq!(told.get("iphone"), None);
    running.server.shutdown().await;

    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, _, _) = updating(&releases).await?;
    let cookie = [("Cookie", running.cookie.as_str())];
    assert_eq!(running.get(ASKED, &cookie).await?.body, "{}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_app_that_is_not_what_was_signed_is_never_handed() -> Result<()> {
    let app = b"the app of the phone";
    for (sum, stranger, refused) in [
        ("0".repeat(64), false, "/app/android/apk"),
        (sha256_hex(app), true, "/app/android"),
    ] {
        let releases = Releases::serving(Flaw::Stuck).await?;
        let other = key()?;
        let signer = if stranger { &other } else { &releases.main };
        releases.keeps_the_app(&sum, app, signer);
        let (running, _, _) = updating(&releases).await?;
        let cookie = [("Cookie", running.cookie.as_str())];

        assert_eq!(
            running.get(refused, &cookie).await?.status,
            502,
            "{refused}"
        );
        running.server.shutdown().await;
    }
    Ok(())
}

#[tokio::test]
async fn a_release_with_no_app_offers_none() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, _, _) = updating(&releases).await?;
    let cookie = [("Cookie", running.cookie.as_str())];

    assert_eq!(running.get("/app/android", &cookie).await?.status, 404);
    running.server.shutdown().await;
    Ok(())
}

/// A server a package of the system installed, whose installer is `opener`.
#[cfg(target_os = "linux")]
async fn of_a_package(releases: &Releases, opener: &str) -> Result<(Running, Tab, PathBuf)> {
    use anarchy_server::Packaged;
    use std::os::unix::fs::PermissionsExt as _;

    // A newer release, with the package of the system, which is what is asked for.
    releases.tells(|told| {
        told["version"] = json!("99.0.0");
        told["packages"][0]["name"] = json!(PACKAGE.replace(".tar.gz", ".deb"));
    });
    let folders = Folders::new()?;
    let root = folders.root.path().to_owned();
    let program = root.join("anarchy-bot");
    fs::write(&program, OLD)?;
    let script = root.join("installer");
    fs::write(&script, format!("#!/bin/sh\n{opener}\n"))?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755))?;
    let mut config = folders.config(PING_EVERY);
    config.updates = Updates {
        program: Some(program),
        releases: Some(releases.address.clone()),
        keys: Some(releases.keys.clone()),
        list_keys: Some(public(&releases.list)),
        packaged: Some(Packaged {
            kind: "deb",
            downloads: Some(root.join("Downloads")),
            opener: Some(script),
        }),
        // Who is there is warned before a start, which the test does not wait for.
        warning: Some(Duration::ZERO),
        ..Updates::default()
    };
    let running = Running::configured(folders, config).await?;
    let tab = running.tab().await?;
    Ok((running, tab, root))
}

/// The program is never written over by itself where the system's package manager does that.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_package_of_the_system_is_given_to_its_installer_and_writes_nothing() -> Result<()> {
    let releases = Releases::serving(Flaw::Older).await?;
    let opener = r#"echo "$1" >"$(dirname "$0")/opened""#;
    let (running, mut tab, root) = of_a_package(&releases, opener).await?;

    tab.done(json!({"type": "updateProgram"})).await?;
    let told = tab.settled().await?;

    let package = root
        .join("Downloads")
        .join(PACKAGE.replace(".tar.gz", ".deb"));
    assert_eq!(told["packaged"], json!(true), "{told}");
    assert!(told["problem"].is_null(), "{told}");
    assert_eq!(
        fs::read_to_string(root.join("opened"))?.trim(),
        package.to_string_lossy()
    );
    assert!(package.is_file());
    assert_eq!(fs::read_to_string(root.join("anarchy-bot"))?, OLD);
    running.server.shutdown().await;
    Ok(())
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn an_installer_that_does_not_open_is_said() -> Result<()> {
    let releases = Releases::serving(Flaw::Older).await?;
    let (running, mut tab, _) = of_a_package(&releases, "exit 1").await?;

    tab.done(json!({"type": "updateProgram"})).await?;
    let told = tab.settled().await?;

    assert_eq!(told["problem"], json!("installer"), "{told}");
    running.server.shutdown().await;
    Ok(())
}

/// Written over by the package manager, the server starts again in what is there now.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_program_written_over_by_its_package_is_started_again() -> Result<()> {
    let releases = Releases::serving(Flaw::Older).await?;
    let (running, _tab, root) = of_a_package(&releases, "exit 0").await?;

    // Once the one that watches has seen the program as it was.
    tokio::time::sleep(Duration::from_secs(1)).await;
    fs::write(root.join("anarchy-bot"), "the program of a newer package")?;

    timeout(PATIENCE * 2, running.server.restart_asked()).await?;
    running.server.shutdown().await;
    Ok(())
}
