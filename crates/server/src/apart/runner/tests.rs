//! The two sides together, on one machine and as one user: what is proved about the account
//! itself is proved by the try of the installer on Windows.

use anarchy_platform::Listed;
use anyhow::{Result, ensure};
use tempfile::TempDir;
use tokio::io::{AsyncWriteExt, duplex};

use super::{super::relay, *};

async fn serving() -> Result<(Settings, TempDir)> {
    let home = tempfile::tempdir()?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let settings = |port| Settings {
        port,
        key: vec![7; 32],
        home: home.path().to_owned(),
    };
    let port = listener.local_addr()?.port();
    tokio::spawn(serve(listener, settings(port)));
    Ok((settings(port), home))
}

/// A call of the server, answered.
async fn called() -> Result<(TcpStream, TempDir)> {
    let (settings, home) = serving().await?;
    Ok((relay::call(&settings).await?, home))
}

/// The one of the two that is for this system.
fn here<T>(windows: T, unix: T) -> T {
    if cfg!(windows) { windows } else { unix }
}

/// A shell of the system running `line`.
fn shell(line: &str, cwd: &Path) -> Request {
    let (program, option) = here(("cmd.exe", "/c"), ("/bin/sh", "-c"));
    Request {
        role: Role::Run,
        args: vec![program.into(), option.into(), line.into()],
        env: env::vars_os().filter(|(name, _)| name == "PATH").collect(),
        cwd: cwd.to_owned(),
        caller: 1,
        size: (0, 0),
    }
}

#[tokio::test]
async fn what_it_says_and_how_it_ends_come_back() -> Result<()> {
    let (stream, home) = called().await?;
    let line = here(
        "echo said& echo wrong 1>&2& exit 3",
        "echo said; echo wrong >&2; exit 3",
    );
    let (mut output, mut errors) = (Vec::new(), Vec::new());

    let request = shell(line, home.path());
    let code = relay::pass(stream, &request, &b""[..], &mut output, &mut errors).await?;

    assert_eq!(code, 3);
    assert_eq!(String::from_utf8_lossy(&output).trim(), "said");
    assert_eq!(String::from_utf8_lossy(&errors).trim(), "wrong");
    Ok(())
}

#[tokio::test]
async fn what_is_typed_reaches_it_and_its_end_ends_it() -> Result<()> {
    let (stream, home) = called().await?;
    let line = here("findstr .", "cat");
    let (mut keyboard, typed) = duplex(1024);
    keyboard.write_all(b"typed\n").await?;
    drop(keyboard);
    let mut output = Vec::new();

    let request = shell(line, home.path());
    let code = relay::pass(stream, &request, typed, &mut output, tokio::io::sink()).await?;

    assert_eq!(code, 0);
    assert_eq!(String::from_utf8_lossy(&output).trim(), "typed");
    Ok(())
}

#[tokio::test]
async fn a_program_that_is_not_there_is_told_as_missing() -> Result<()> {
    let (stream, home) = called().await?;
    let mut request = shell("", home.path());
    request.args = vec![home.path().join("nothing").into()];

    let code = relay::pass(
        stream,
        &request,
        &b""[..],
        tokio::io::sink(),
        tokio::io::sink(),
    );

    assert_eq!(code.await?, MISSING);
    Ok(())
}

#[tokio::test]
async fn who_has_another_key_runs_nothing() -> Result<()> {
    let (mut settings, _home) = serving().await?;
    settings.key = vec![8; 32];

    ensure!(relay::call(&settings).await.is_err());
    Ok(())
}

#[test]
fn what_runs_for_the_server_is_listed_below_who_stands_for_it() {
    let listed = |pid, parent| Listed {
        pid,
        parent,
        group: None,
        seconds: 1,
        command: "claude".to_owned(),
    };

    let said = told(
        vec![listed(20, 5), listed(21, 20)],
        &HashMap::from([(20, 9)]),
    );

    let parents: Vec<_> = said
        .lines()
        .filter_map(Listed::parse)
        .map(|one| (one.pid, one.parent))
        .collect();
    assert_eq!(parents, [(20, 9), (21, 20)]);
}
