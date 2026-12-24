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
    /// The public keys the program is to take as ours.
    keys: String,
    main: Ed25519KeyPair,
    /// What `stable.json` says, to be told again in another way.
    told: Value,
    /// The file of the release and its signature, as served now.
    file: Arc<Mutex<(Vec<u8>, Vec<u8>)>>,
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

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = format!("http://{}", listener.local_addr()?);
        let served = Arc::clone(&file);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let served = Arc::clone(&served);
                let package = package.clone();
                tokio::spawn(async move {
                    let mut asked = [0; 4096];
                    let read = socket.read(&mut asked).await?;
                    let asked = String::from_utf8_lossy(&asked[..read]);
                    let path = asked.split(' ').nth(1).unwrap_or_default();
                    let (told, signature) = served
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    let is_package = path.ends_with(PACKAGE);
                    let body = match path {
                        "/latest/download/stable.json" => told,
                        "/latest/download/stable.json.sig" => signature,
                        _ => package,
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
            keys: format!("{}\n{}\n", public(&main), public(&spare)),
            main,
            told,
            file,
        })
    }

    /// Serves from now on the same release under another number, well signed.
    fn numbered(&self, serial: u64) {
        let mut told = self.told.clone();
        told["serial"] = json!(serial);
        *self.file.lock().unwrap_or_else(PoisonError::into_inner) = signed(&told, &self.main);
    }
}

/// A server whose program is a file of its folders, and whose releases are these.
async fn updating(releases: &Releases) -> Result<(Running, Tab, PathBuf)> {
    let folders = Folders::new()?;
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
        contained: false,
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
async fn a_file_of_a_lower_number_than_one_seen_is_refused() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, mut tab, program) = updating(&releases).await?;
    tab.done(json!({"type": "lookProgram"})).await?;
    assert_eq!(tab.settled().await?["latest"], "99.0.0");

    releases.numbered(6);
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
