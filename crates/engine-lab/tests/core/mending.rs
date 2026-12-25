//! Mending and taking away what was said, explaining a request again, and old conversations that
//! leave by themselves: on the database, on the files and on what the engines keep.

use std::{fs, path::Path};

use anarchy_core::{Event, Request};
use anarchy_store::{
    AgentId, Answer, Approval, Attachment, ConversationId, Engine, Filters, MessageId, PersonId,
    StoreError, Versions,
};
use anyhow::{Context, Result, bail, ensure};
use engine_lab::{Team, events_until, request};
use rusqlite::{Connection, params};
use tempfile::TempDir;

use super::{
    ENGINES, ask, asked_of_person, conversations::attach, converse_and_wait, fake, joined,
    messages, team_of_one, until_done,
};

const DAY: i64 = 24 * 60 * 60 * 1000;

/// A team that keeps what Claude Code keeps in a folder of the test.
async fn recording(engine: Engine) -> Result<(Team, TempDir, AgentId)> {
    let home = tempfile::tempdir()?;
    let claude = home.path().to_owned();
    let team = Team::start_with(fake(), 4, |settings| settings.claude_home = Some(claude)).await?;
    let nina = team.agent("Nina", engine).await?;
    Ok((team, home, nina))
}

/// Whether any file under `folder` has `word` in it.
fn kept_in(folder: &Path, word: &str) -> Result<bool> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    for entry in entries {
        let path = entry?.path();
        let found = if path.is_dir() {
            kept_in(&path, word)?
        } else {
            fs::read(&path).is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(word))
        };
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether any engine keeps `word` in what it wrote on disk.
fn engines_keep(team: &Team, claude: &TempDir, word: &str) -> Result<bool> {
    let codex = team.database().with_file_name("codex").join("sessions");
    Ok(kept_in(&claude.path().join("projects"), word)? || kept_in(&codex, word)?)
}

/// Waits until no engine keeps `word`: what goes is deleted without being waited for.
async fn forgotten(team: &Team, claude: &TempDir, word: &str) -> Result<()> {
    for _ in 0..200 {
        if !engines_keep(team, claude, word)? {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    bail!("an engine still keeps {word}")
}

/// How many rows of the database have `word` in any of these columns.
fn rows_with(team: &Team, word: &str) -> Result<i64> {
    let database = Connection::open(team.database())?;
    let sql = "SELECT (SELECT count(*) FROM messages WHERE instr(text, ?1))
        + (SELECT count(*) FROM sessions WHERE instr(ifnull(summary, ''), ?1)
            OR instr(ifnull(recap, ''), ?1))
        + (SELECT count(*) FROM quotes WHERE instr(piece, ?1))
        + (SELECT count(*) FROM steps WHERE instr(target, ?1))
        + (SELECT count(*) FROM message_words WHERE message_words MATCH ?1)";
    Ok(database.query_row(sql, [word], |row| row.get(0))?)
}

async fn found(team: &Team, word: &str) -> Result<usize> {
    let owner = Some(PersonId::owner());
    let found = team
        .core
        .search(word, None, owner, Filters::default())
        .await?;
    Ok(found.len())
}

/// The message the person wrote last.
async fn mine(team: &Team, id: &ConversationId) -> Result<MessageId> {
    let said = messages(team, id).await?;
    let last = said.iter().rev().find(|one| one.agent_id.is_none());
    Ok(last.context("nothing was said")?.id.clone())
}

async fn texts(team: &Team, id: &ConversationId) -> Result<Vec<String>> {
    let said = messages(team, id).await?;
    Ok(said.into_iter().map(|one| one.text).collect())
}

async fn mend(team: &Team, id: &ConversationId, agent: &AgentId, text: &str) -> Result<()> {
    let of = mine(team, id).await?;
    let mut events = team.core.watch();
    team.core.mend(id.clone(), of, request(text)).await?;
    until_done(&mut events, id, agent).await
}

#[tokio::test]
async fn a_mended_message_leaves_nothing_of_what_it_said_where_a_bot_reads() -> Result<()> {
    for engine in ENGINES {
        let (team, claude, nina) = recording(engine).await?;
        let id = converse_and_wait(&team, &nina, "echo oi").await?;
        let before = ask(&team, &id, &nina, "session").await?;
        ask(&team, &id, &nina, "echo girassol").await?;
        ensure!(
            engines_keep(&team, &claude, "girassol")?,
            "nothing to delete"
        );

        mend(&team, &id, &nina, "echo margarida").await?;

        let said = texts(&team, &id).await?;
        // A session anew answers, and the imitated engine repeats all it was told: what stands
        // on the screen, with the mended words.
        let [.., mended, told] = said.as_slice() else {
            bail!("{said:?}");
        };
        ensure!(mended == "echo margarida", "{said:?}");
        ensure!(
            told.contains("echo oi") && told.contains("echo margarida"),
            "{told}"
        );
        ensure!(
            said.iter().all(|text| !text.contains("girassol")),
            "{said:?}"
        );
        let mended = messages(&team, &id).await?;
        let versions = mended.iter().find_map(|one| one.versions);
        assert_eq!(versions, Some(Versions { at: 2, of: 2 }));
        assert_eq!(found(&team, "girassol").await?, 0);
        assert!(found(&team, "margarida").await? > 0);
        forgotten(&team, &claude, "girassol").await?;
        // A session of its own, told only of what is on the screen.
        let after = ask(&team, &id, &nina, "session").await?;
        // The id is the last word of what each engine tells of its session.
        ensure!(
            after.split_whitespace().last() != before.split_whitespace().last(),
            "the session went on: {after}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn what_was_said_before_comes_back_with_the_arrows_after_a_restart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo girassol").await?;
    mend(&team, &id, &nina, "echo margarida").await?;
    let team = team.restart().await?;
    let message = mine(&team, &id).await?;

    team.core
        .show_version(id.clone(), message, 1, PersonId::owner())
        .await?;

    assert_eq!(texts(&team, &id).await?, ["echo girassol", "girassol"]);
    assert_eq!(found(&team, "margarida").await?, 0);
    let answer = ask(&team, &id, &nina, "echo e agora").await?;
    // Told of the version on the screen, and of no other.
    ensure!(
        answer.contains("echo girassol") && answer.contains("echo e agora"),
        "{answer}"
    );
    ensure!(!answer.contains("margarida"), "{answer}");
    // Something was said after it: the arrows stay where they were.
    let first = messages(&team, &id)
        .await?
        .first()
        .context("gone")?
        .id
        .clone();
    let shown = team
        .core
        .show_version(id.clone(), first, 2, PersonId::owner())
        .await;
    assert!(shown.is_err(), "a version changed under what came after");
    Ok(())
}

#[tokio::test]
async fn mending_is_for_who_wrote_and_waits_for_a_request_to_be_answered() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let of = mine(&team, &id).await?;
    let bia = joined(&team, "Bia").await?;
    let other = Request {
        by: Some(bia),
        ..request("echo não")
    };
    assert!(team.core.mend(id.clone(), of, other).await.is_err());

    let mut events = team.core.watch();
    team.send(&id, "use bash make").await?;
    let asked = asked_of_person(&mut events).await?;
    let of = mine(&team, &id).await?;
    let mended = team.core.mend(id.clone(), of, request("echo depois")).await;
    assert!(mended.is_err(), "mended while a request waited");
    team.core.answer(asked.id, Answer::Refuse).await?;
    Ok(())
}

#[tokio::test]
async fn an_erased_message_is_gone_everywhere_and_the_rest_stays() -> Result<()> {
    for engine in ENGINES {
        let (team, claude, nina) = recording(engine).await?;
        let other = converse_and_wait(&team, &nina, "echo girassol de outra").await?;
        let kept_file = attach(&team, &other).await?;
        team.send(&other, "echo com o arquivo").await?;
        let id = converse_and_wait(&team, &nina, "echo oi").await?;
        let file = attach(&team, &id).await?;
        ask(&team, &id, &nina, "echo tulipa").await?;
        // What it said before is taken away with it.
        mend(&team, &id, &nina, "echo tulipa de novo").await?;

        let of = mine(&team, &id).await?;
        team.core
            .erase(id.clone(), of, None, PersonId::owner())
            .await?;

        assert_eq!(texts(&team, &id).await?, ["echo oi", "oi"]);
        assert_eq!(rows_with(&team, "tulipa")?, 0);
        assert_eq!(found(&team, "tulipa").await?, 0);
        assert!(!file.exists(), "the file stayed");
        forgotten(&team, &claude, "tulipa").await?;
        // Nothing of another conversation went.
        assert!(kept_file.exists());
        let said = texts(&team, &other).await?;
        ensure!(
            said.iter().any(|text| text.contains("girassol")),
            "{said:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn one_file_goes_alone_with_the_answer_and_the_message_stays() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let file = attach(&team, &id).await?;
    ask(&team, &id, &nina, "echo veja").await?;
    mend(&team, &id, &nina, "echo veja bem").await?;
    let opened = team.core.open(id.clone(), 50).await?;
    let Attachment { id: taken, .. } = opened.attachments.first().context("no file")?.clone();

    let of = mine(&team, &id).await?;
    team.core
        .erase(id.clone(), of, Some(taken), PersonId::owner())
        .await?;

    assert_eq!(texts(&team, &id).await?, ["echo oi", "oi", "echo veja bem"]);
    assert!(!file.exists(), "the file stayed");
    let left = team.core.open(id.clone(), 50).await?.attachments;
    assert!(left.is_empty(), "{left:?}");
    Ok(())
}

#[tokio::test]
async fn only_who_wrote_it_or_owns_the_conversation_takes_it_away() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo da Marina").await?;
    let owners = mine(&team, &id).await?;
    let bia = joined(&team, "Bia").await?;
    let said = Request {
        by: Some(bia.clone()),
        ..request("echo da Bia")
    };
    let mut events = team.core.watch();
    team.core.send(id.clone(), said).await?;
    until_done(&mut events, &id, &nina).await?;
    let bias = mine(&team, &id).await?;

    let taken = team
        .core
        .erase(id.clone(), owners.clone(), None, bia.clone())
        .await;
    ensure!(taken.is_err(), "taken away by who may not");
    team.core.erase(id.clone(), bias, None, bia).await?;
    assert_eq!(texts(&team, &id).await?, ["echo da Marina", "da Marina"]);

    // The last one that was said takes the conversation with it.
    team.core
        .erase(id.clone(), owners, None, PersonId::owner())
        .await?;
    let opened = team.core.open(id, 50).await;
    ensure!(
        matches!(
            &opened,
            Err(anarchy_core::CoreError::Store(StoreError::Removed))
        ),
        "{opened:?}"
    );
    Ok(())
}

async fn request_of(team: &Team, id: &ConversationId) -> Result<Approval> {
    let said = messages(team, id).await?;
    let approval = said.into_iter().rev().find_map(|one| one.approval);
    approval.context("no request")
}

#[tokio::test]
async fn a_request_is_explained_twice_at_most_and_stays_the_same() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let mut events = team.core.watch();
        let id = team.converse(&[&nina], "use bash make").await?;
        let asked = asked_of_person(&mut events).await?;

        for times in 1..=2 {
            let mut events = team.core.watch();
            team.core.explain(asked.id.clone()).await?;
            events_until(&mut events, |event| matches!(event, Event::Approval { .. })).await?;
            let now = request_of(&team, &id).await?;
            assert_eq!(now.explained.len(), times);
            assert_eq!(
                (&now.command, now.answer, &now.expires_at),
                (&asked.command, None, &asked.expires_at)
            );
        }
        assert!(team.core.explain(asked.id.clone()).await.is_err());
        team.core.answer(asked.id, Answer::Refuse).await?;
        until_done(&mut events, &id, &nina).await?;
    }
    Ok(())
}

/// Makes a conversation look as old as `days`.
fn aged(team: &Team, id: &ConversationId, days: i64) -> Result<()> {
    let database = Connection::open(team.database())?;
    database.execute(
        "UPDATE conversations SET updated_at = updated_at - ?2 WHERE id = ?1",
        params![id.as_str(), days * DAY],
    )?;
    Ok(())
}

async fn left(team: &Team, id: &ConversationId) -> Result<bool> {
    let opened = team.core.open(id.clone(), 50).await;
    Ok(match opened {
        Ok(_) => false,
        Err(anarchy_core::CoreError::Store(StoreError::Removed)) => true,
        Err(error) => return Err(error.into()),
    })
}

#[tokio::test]
async fn old_conversations_are_told_of_a_week_before_and_only_then_leave() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let old = converse_and_wait(&team, &nina, "echo velha").await?;
    let asking = converse_and_wait(&team, &nina, "echo ainda pede").await?;
    let mut events = team.core.watch();
    team.send(&asking, "use bash make").await?;
    asked_of_person(&mut events).await?;
    let recent = converse_and_wait(&team, &nina, "echo nova").await?;
    for id in [&old, &asking] {
        aged(&team, id, 400)?;
    }
    let owner = PersonId::owner();
    let off = team.core.leaving(owner.clone()).await?;
    assert_eq!((off.months, off.conversations.len()), (None, 0));
    assert!(team.core.leave_old(owner.clone(), Some(1)).await.is_err());

    let told = team.core.leave_old(owner.clone(), Some(12)).await?;

    let listed: Vec<_> = told
        .conversations
        .iter()
        .map(|one| &one.conversation_id)
        .collect();
    assert_eq!(listed, [&old]);
    ensure!(!left(&team, &old).await?, "it left without the week");
    let kept = team.core.keep_old(owner.clone(), old.clone()).await?;
    assert!(kept.conversations.is_empty(), "{kept:?}");

    // Told again once it is old again, and gone when its time comes.
    let database = team.database();
    Connection::open(&database)?.execute(
        "UPDATE conversations SET kept_at = NULL WHERE id = ?1",
        [old.as_str()],
    )?;
    team.core.leave_old(owner.clone(), Some(12)).await?;
    Connection::open(&database)?.execute(
        "UPDATE conversations SET leaves_at = 1 WHERE leaves_at IS NOT NULL",
        [],
    )?;
    let team = team.restart().await?;
    for _ in 0..200 {
        if left(&team, &old).await? {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    ensure!(left(&team, &old).await?, "it did not leave");
    ensure!(!left(&team, &asking).await? && !left(&team, &recent).await?);
    Ok(())
}
