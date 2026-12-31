//! What a person takes with them, and the record of who entered, over a real socket.

use std::{io::Write as _, time::Instant};

use rusqlite::Connection;

use super::{moving::download_as, *};

/// How many messages make the account big.
const MANY: usize = 50_000;

#[tokio::test]
async fn a_member_takes_their_data_once_in_one_file() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let cookie = running.joined(&mut owner, "Bia", "member").await?;
    let (mut bia, _) = running.greeted(&cookie).await?;

    let address = bia.reply_to(json!({"type": "takeOwnData"}), "link").await?;
    let address = address.as_str().context("no address")?.to_owned();

    // The address is of the browser that asked, and of no other.
    let (status, _, _) = download_as(&running, &address, &running.cookie).await?;
    assert_eq!(status, 404);
    let (status, head, body) = download_as(&running, &address, &cookie).await?;
    assert_eq!(status, 200);
    assert!(head.contains("application/zip"), "{head}");
    assert!(body.starts_with(b"PK"), "not a zip");
    let (status, _, _) = download_as(&running, &address, &cookie).await?;
    assert_eq!(status, 404);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn it_was_not_me_ends_what_the_line_let_in() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let cookie = running.joined(&mut owner, "Bia", "member").await?;
    let (mut bia, me) = running.greeted(&cookie).await?;

    let lines = owner
        .reply_to(json!({"type": "entries"}), "entries")
        .await?;
    let line = lines
        .as_array()
        .context("no lines")?
        .iter()
        .find(|line| line["personId"] == me["id"] && line["kind"] == "invited")
        .context("coming in was not kept")?;
    assert_eq!(line["open"], true);

    // Bia sees their own lines and nobody else's.
    let own = bia.reply_to(json!({"type": "entries"}), "entries").await?;
    let own = own.as_array().context("no lines")?;
    assert!(
        own.iter().all(|line| line["personId"] == me["id"]),
        "{own:?}"
    );

    owner
        .done(json!({"type": "disownEntry", "id": line["id"]}))
        .await?;
    running.is_out(&mut bia, &cookie).await?;
    running.server.shutdown().await;
    Ok(())
}

/// Says in the output how long the file of a big account takes, which is where it is measured.
#[tokio::test]
async fn the_file_of_a_big_account_is_written_as_it_goes() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let nina = owner.new_agent("Nina").await?;
    let conversation = new_id();
    let mut view = View::default();
    let asked = create(&conversation, &nina, "echo oi");
    owner.converse(&conversation, &mut view, asked, 2).await?;
    let database = running.folders.root.path().join("data/anarchy.db");
    Connection::open(&database)?.execute(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?2)
         INSERT INTO messages (id, conversation_id, at, text)
         SELECT printf('10000000-0000-4000-8000-%012d', i), ?1, i,
             'uma linha como as que a gente escreve, numero ' || i FROM n",
        rusqlite::params![conversation, MANY],
    )?;

    let address = owner
        .reply_to(json!({"type": "takeOwnData"}), "link")
        .await?;
    let address = address.as_str().context("no address")?;
    let began = Instant::now();
    let (status, _, body) = download_as(&running, address, &running.cookie).await?;

    assert_eq!(status, 200);
    // Written directly, so that it shows in the output of a test that passes.
    writeln!(
        std::io::stderr(),
        "own data of {MANY} messages: {} bytes in {:?}",
        body.len(),
        began.elapsed()
    )?;
    running.server.shutdown().await;
    Ok(())
}
