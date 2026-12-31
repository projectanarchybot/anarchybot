//! An answer reported to who takes care of the server, and somebody leaving it.

use anarchy_core::now;
use anarchy_server::ReportsSetting;
use rusqlite::Connection;

use super::{
    people::person,
    usage_map::{Receiver, body_of},
    *,
};

fn report(conversation: &str, message: &str, note: &str) -> Value {
    json!({"type": "reportAnswer", "conversationId": conversation, "messageId": message,
        "reason": "wrong", "note": note})
}

async fn reports(owner: &mut Tab) -> Result<Vec<Value>> {
    let found = owner
        .reply_to(json!({"type": "answerReports"}), "answerReports")
        .await?;
    Ok(found.as_array().context("no list")?.clone())
}

#[tokio::test]
async fn a_guest_reports_an_answer_to_who_takes_care_of_the_server() -> Result<()> {
    let (running, mut owner, nina) = with_nina().await?;
    let group = new_id();
    let mut view = View::default();
    owner
        .converse(&group, &mut view, create(&group, &nina, "echo girassol"), 2)
        .await?;
    let (asked, answer) = (view.messages[0].0.clone(), view.messages[1].0.clone());

    let (_, mut rui, _) = running.guest_in(&mut owner, &group).await?;
    // What a person wrote is no answer of a bot.
    let (_, reason) = rui.refusal(report(&group, &asked, "")).await?;
    assert_eq!(reason, "missing");
    rui.done(report(&group, &answer, " it is not so ")).await?;

    let found = reports(&mut owner).await?;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["by"], "Rui");
    assert_eq!(found[0]["bot"], "Nina");
    assert_eq!(found[0]["reason"], "wrong");
    assert_eq!(found[0]["note"], "it is not so");
    let text = found[0]["text"].as_str().context("no text")?;
    assert!(text.contains("girassol"), "{text}");

    // A word somebody hides is out of here as it is everywhere.
    let hide = json!({"type": "setHiddenWord", "word": "girassol", "hide": true});
    owner.done(hide).await?;
    let found = reports(&mut owner).await?;
    let text = found[0]["text"].as_str().context("no text")?;
    assert!(!text.contains("girassol"), "{text}");

    // Reported again, it is still one, with what was said last.
    rui.done(report(&group, &answer, "")).await?;
    let found = reports(&mut owner).await?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["note"], "");
    let close = json!({"type": "closeAnswerReport", "id": found[0]["id"]});
    assert_eq!(owner.reply_to(close, "answerReports").await?, json!([]));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn somebody_leaves_the_server_and_the_owner_cannot() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let cookie = running.joined(&mut owner, "Bia", "member").await?;
    let (mut bia, _) = running.greeted(&cookie).await?;
    let erase = json!({"type": "eraseAccount"});
    let (_, reason) = owner.refusal(erase.clone()).await?;
    assert_eq!(reason, "invalid");

    // Who is of the house has days to come back, and only reads meanwhile.
    let asked = bia.reply_to(erase, "ownData").await?;
    assert!(asked["leavesAt"].is_i64(), "{asked}");
    while bia.next().await.is_ok() {}
    let (mut bia, me) = running.greeted(&cookie).await?;
    assert_eq!(me["role"], "viewer");
    let (_, reason) = bia.refusal(json!({"type": "newCode"})).await?;
    assert_eq!(reason, "role");

    let stayed = bia.reply_to(json!({"type": "stay"}), "ownData").await?;
    assert_eq!(stayed["leavesAt"], Value::Null);
    while bia.next().await.is_ok() {}
    let (_, me) = running.greeted(&cookie).await?;
    assert_eq!(me["role"], "member");
    assert!(person(&mut owner, "Bia").await.is_ok());
    running.server.shutdown().await;
    Ok(())
}

const DAY: i64 = 24 * 60 * 60 * 1000;
const MINUTE: i64 = 60 * 1000;

/// A server that sends what is reported on to `receiver`, when there is one.
async fn sending(receiver: Option<&Receiver>, off: bool) -> Result<(Running, Tab, String)> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.maker = receiver.map(|receiver| receiver.address.clone());
    config.reports = ReportsSetting {
        off,
        look_every: Some(Duration::from_millis(50)),
    };
    let running = Running::configured(folders, config).await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    Ok((running, tab, nina))
}

/// A new conversation of this text, and the id of the answer to it.
async fn answered(tab: &mut Tab, nina: &str, text: &str) -> Result<(String, String)> {
    let id = new_id();
    let mut view = View::default();
    tab.converse(
        &id,
        &mut view,
        create(&id, nina, &format!("echo {text}")),
        2,
    )
    .await?;
    Ok((id, view.messages[1].0.clone()))
}

/// The same, with the answer reported.
async fn reported(tab: &mut Tab, nina: &str, text: &str) -> Result<()> {
    let (conversation, answer) = answered(tab, nina, text).await?;
    tab.done(report(&conversation, &answer, "")).await?;
    Ok(())
}

/// A server that sends on to a receiver that takes nothing.
async fn refused_all() -> Result<(Receiver, Running, Tab, String)> {
    let receiver = Receiver::listening().await?;
    receiver.answers(500);
    let (running, tab, nina) = sending(Some(&receiver), false).await?;
    Ok((receiver, running, tab, nina))
}

async fn onward(tab: &mut Tab) -> Result<bool> {
    let told = tab
        .reply_to(json!({"type": "reportsOnward"}), "reportsOnward")
        .await?;
    told.as_bool().context("not a yes or no")
}

impl Folders {
    fn number(&self, sql: &str) -> Result<i64> {
        let database = Connection::open(self.root.path().join("data/anarchy.db"))?;
        Ok(database.query_row(sql, [], |row| row.get(0))?)
    }

    fn waiting(&self) -> Result<i64> {
        self.number("SELECT count(*) FROM reports_out")
    }

    async fn waits(&self, count: i64) -> Result<()> {
        timeout(PATIENCE, async {
            while self.waiting()? != count {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            anyhow::Ok(())
        })
        .await
        .with_context(|| format!("never {count} waiting"))?
    }

    /// Waits until that many tries of the one that waits were noted as failed.
    async fn tried(&self, tries: i64) -> Result<()> {
        timeout(PATIENCE, async {
            while self.number("SELECT tries FROM reports_out")? != tries {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            anyhow::Ok(())
        })
        .await
        .with_context(|| format!("never tried {tries} times"))?
    }

    /// Makes the next try of what waits due now.
    fn due_now(&self) -> Result<()> {
        self.settings("UPDATE reports_out SET next_at = ?1", 0)
    }
}

#[tokio::test]
async fn with_nowhere_to_send_on_nothing_is_kept() -> Result<()> {
    let mut receiver = Receiver::listening().await?;
    // No place at all, and a place that whoever installs it turned off.
    for (place, off) in [(None, false), (Some(&receiver), true)] {
        let (running, mut tab, nina) = sending(place, off).await?;
        let (conversation, answer) = answered(&mut tab, &nina, "girassol").await?;

        assert!(!onward(&mut tab).await?);
        tab.done(report(&conversation, &answer, "so")).await?;

        assert_eq!(running.folders.waiting()?, 0);
        assert_eq!(reports(&mut tab).await?.len(), 1);
        running.server.shutdown().await;
    }
    receiver.quiet().await?;
    Ok(())
}

#[tokio::test]
async fn exactly_this_goes_on_and_the_answer_only_with_the_tick() -> Result<()> {
    let mut receiver = Receiver::listening().await?;
    let (running, mut tab, nina) = sending(Some(&receiver), false).await?;
    let (conversation, answer) = answered(&mut tab, &nina, "o girassol abriu").await?;
    let hide = json!({"type": "setHiddenWord", "word": "girassol", "hide": true});
    tab.done(hide).await?;
    assert!(onward(&mut tab).await?);

    tab.done(report(&conversation, &answer, " nada de girassol "))
        .await?;

    let asked = receiver.asked().await?;
    ensure!(asked.starts_with("POST /report HTTP/1.1\r\n"), "{asked}");
    ensure!(!asked.to_lowercase().contains("cookie"), "{asked}");
    let sent = body_of(&asked)?;
    let id = sent["id"].as_str().context("no id")?;
    ensure!(id.len() == 32, "{id}");
    let note = sent["note"].as_str().context("no note")?;
    ensure!(!note.contains("girassol"), "{note}");
    let expected = json!({
        "id": id,
        "version": env!("CARGO_PKG_VERSION"),
        "system": std::env::consts::OS,
        "app": "web",
        "reason": "wrong",
        "note": note,
    });
    assert_eq!(sent, expected);
    running.folders.waits(0).await?;
    // The same answer reported again is no new report.
    tab.done(report(&conversation, &answer, "outra vez"))
        .await?;
    receiver.quiet().await?;

    // With the tick, from the app of a phone, the answer goes without what is hidden.
    let (conversation, answer) = answered(&mut tab, &nina, "o girassol fechou").await?;
    running
        .folders
        .settings("UPDATE browsers SET name = 'anarchy · Android' WHERE ?1", 1)?;
    let mut with_answer = report(&conversation, &answer, "");
    with_answer["answer"] = json!(true);
    tab.done(with_answer).await?;

    let next = body_of(&receiver.asked().await?)?;
    ensure!(next["id"] != id, "the same id twice");
    assert_eq!(next["app"], "android");
    let text = next["answer"].as_str().context("no answer")?;
    ensure!(
        text.contains("fechou") && !text.contains("girassol"),
        "{text}"
    );
    assert_eq!(next.as_object().map(serde_json::Map::len), Some(7));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_does_not_go_through_waits_longer_each_time_and_is_given_up_after_a_week() -> Result<()>
{
    let (mut receiver, running, mut tab, nina) = refused_all().await?;
    reported(&mut tab, &nina, "girassol").await?;
    let first = body_of(&receiver.asked().await?)?;
    let folders = &running.folders;
    let next_in = || folders.number("SELECT next_at FROM reports_out");

    for (tries, minutes) in [(1, 1), (2, 5), (3, 30), (4, 360), (5, 360)] {
        folders.tried(tries).await?;
        let left = next_in()? - now();
        ensure!(
            left > (minutes - 1) * MINUTE && left <= minutes * MINUTE,
            "after {tries}: {left}"
        );
        // Nothing goes before its time.
        receiver.quiet().await?;
        if tries < 5 {
            folders.due_now()?;
            // Sent twice, it counts once: it says it is the same one.
            assert_eq!(body_of(&receiver.asked().await?)?["id"], first["id"]);
        }
    }

    // Back again, it goes through and is gone.
    receiver.answers(204);
    folders.due_now()?;
    receiver.asked().await?;
    folders.waits(0).await?;

    receiver.answers(500);
    reported(&mut tab, &nina, "cravo").await?;
    receiver.asked().await?;
    // Only once that try was noted, so that noting it does not put off what is made due.
    folders.tried(1).await?;
    folders.settings("UPDATE reports_out SET at = ?1", now() - 7 * DAY)?;
    folders.due_now()?;
    folders.waits(0).await?;
    receiver.forget();
    receiver.quiet().await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn no_more_than_twenty_a_day_of_one_person_nor_fifty_waiting() -> Result<()> {
    let (mut receiver, running, mut tab, nina) = refused_all().await?;
    let folders = &running.folders;
    let today = now() / DAY;

    reported(&mut tab, &nina, "um").await?;
    folders.settings("UPDATE reports_out_days SET count = ?1", 19)?;
    reported(&mut tab, &nina, "dois").await?;
    reported(&mut tab, &nina, "tres").await?;
    assert_eq!(folders.waiting()?, 2);
    // A new day, a new count.
    folders.settings("UPDATE reports_out_days SET day = ?1", today - 1)?;
    reported(&mut tab, &nina, "quatro").await?;
    assert_eq!(folders.waiting()?, 3);

    folders.settings(
        "WITH RECURSIVE more(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM more WHERE n < ?1)
        INSERT INTO reports_out SELECT 'x' || n, message, 'other', app, reason, note, answer,
            at, tries, at + 86400000 FROM reports_out, more WHERE reports_out.id =
            (SELECT id FROM reports_out LIMIT 1)",
        46,
    )?;
    reported(&mut tab, &nina, "cinco").await?;
    reported(&mut tab, &nina, "seis").await?;
    assert_eq!(folders.waiting()?, 50);
    // Whoever takes care of the server got every one of them.
    assert_eq!(reports(&mut tab).await?.len(), 6);
    receiver.forget();
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_waits_goes_with_the_message_and_with_the_person() -> Result<()> {
    let (mut receiver, running, mut owner, nina) = refused_all().await?;
    let folders = &running.folders;

    // Somebody who only reads and somebody from outside report too.
    let group = new_id();
    let mut view = View::default();
    let start = create(&group, &nina, "echo girassol");
    owner.converse(&group, &mut view, start, 2).await?;
    let answer = view.messages[1].0.clone();
    let (_, mut rui, _) = running.guest_in(&mut owner, &group).await?;
    let cookie = running.joined(&mut owner, "Bia", "viewer").await?;
    let (mut bia, _) = running.greeted(&cookie).await?;
    for tab in [&mut rui, &mut bia] {
        assert!(onward(tab).await?);
    }
    rui.done(report(&group, &answer, "")).await?;
    bia.done(report(&group, &answer, "")).await?;
    assert_eq!(folders.waiting()?, 2);

    // A guest goes at once; who is of the house has days to come back.
    rui.done(json!({"type": "eraseAccount"})).await?;
    folders.waits(1).await?;
    let said = view.messages[0].0.clone();
    let erase = json!({"type": "erase", "conversationId": group, "messageId": said});
    owner.done(erase).await?;
    folders.waits(0).await?;
    receiver.forget();
    running.server.shutdown().await;
    Ok(())
}
