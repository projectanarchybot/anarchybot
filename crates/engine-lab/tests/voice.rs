//! The voice program's side of a call, with the imitated engine.

use std::{path::Path, process::Stdio, time::Duration};

use anarchy_voice::{Client, Heard, Language};
use anyhow::{Context, Result};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

const PROGRAM: &str = env!("CARGO_BIN_EXE_fake-voice");
/// A tenth of a second of what is heard.
const FRAME: usize = 3_200;

fn client(data: &Path) -> Client {
    Client::new(PROGRAM.into(), data.to_owned())
}

#[tokio::test]
async fn hears_as_the_person_speaks_until_the_microphone_is_let_go() -> Result<()> {
    let data = tempfile::tempdir()?;
    let client = client(data.path());
    let (microphone, mut listening) = client.listen(Language::Pt).await?;
    let loud: Vec<u8> = 2_000_i16.to_le_bytes().repeat(FRAME / 2);
    for _ in 0..4 {
        microphone.feed(loud.clone());
    }
    for _ in 0..7 {
        microphone.feed(vec![0; FRAME]);
    }
    let mut heard = Vec::new();
    for _ in 0..3 {
        let next = timeout(Duration::from_secs(10), listening.next()).await?;
        heard.push(next.context("the program stopped")??);
    }
    assert_eq!(
        heard,
        [
            Heard::Partial("Lembra de pagar".to_owned()),
            Heard::Speech,
            Heard::Said("Lembra de pagar a conta de luz sexta.".to_owned()),
        ]
    );
    drop(microphone);
    let after = timeout(Duration::from_secs(10), listening.next()).await?;
    assert!(after.is_none(), "{after:?}");
    Ok(())
}

/// Half a frame and a client that goes away end the program, which waits for nothing else.
#[tokio::test]
async fn ends_when_who_asked_goes_away_in_the_middle_of_a_frame() -> Result<()> {
    let data = tempfile::tempdir()?;
    let mut program = Command::new(PROGRAM)
        .arg("--data")
        .arg(data.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = program.stdin.take().context("no input")?;
    let asked = concat!(
        r#"{"id":1,"ask":{"type":"listen","language":"pt"}}"#,
        "\n",
        r#"{"id":2,"ask":{"type":"frames","of":1,"bytes":3200}}"#,
        "\n",
    );
    input.write_all(asked.as_bytes()).await?;
    input.write_all(&[0; FRAME / 2]).await?;
    drop(input);
    let ended = timeout(Duration::from_secs(10), program.wait()).await??;
    assert!(ended.success(), "{ended}");
    let mut told = String::new();
    let mut output = program.stdout.take().context("no output")?;
    output.read_to_string(&mut told).await?;
    assert!(!told.contains("said"), "{told}");
    Ok(())
}
