//! An answer reported to who takes care of the server, and somebody leaving it.

use super::{people::person, *};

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

    bia.done(erase).await?;
    running.is_out(&mut bia, &cookie).await?;
    assert!(person(&mut owner, "Bia").await.is_err());
    running.server.shutdown().await;
    Ok(())
}
