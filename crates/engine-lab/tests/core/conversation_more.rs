//! What waits behind a bot, what is kept for later, the cards under an answer and who answers an
//! idea that waits.

use anarchy_core::{Event, now};
use anarchy_store::{Audience, Card, OfferedWidget, Profile, QueueChange, Role, WidgetKind};
use serde_json::json;

use super::{
    conversations::attach,
    items::tool,
    watches::{made_file, research, researching},
    *,
};

/// The next thing of one kind that is told.
async fn told<T>(
    events: &mut Receiver<Event>,
    mut wanted: impl FnMut(&Event) -> Option<T>,
) -> Result<T> {
    let mut found = None;
    events_until(events, |event| {
        found = wanted(event);
        found.is_some()
    })
    .await?;
    found.context("nothing told")
}

#[tokio::test]
async fn what_is_taken_out_of_the_line_is_never_answered() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "nap 800").await?;
    until_answering(&mut events, &nina).await?;
    team.send(&id, "echo depois").await?;
    let waiting = open(&team, &id).await?.waiting;
    assert_eq!(waiting.len(), 1);

    let change = QueueChange::Drop {
        id: waiting[0].clone(),
    };
    team.core
        .change_queue(id.clone(), PersonId::owner(), change)
        .await?;

    told(&mut events, |event| match event {
        Event::Gone { message_id, .. } => (*message_id == waiting[0]).then_some(()),
        _ => None,
    })
    .await?;
    until_done(&mut events, &id, &nina).await?;
    let told: Vec<String> = messages(&team, &id)
        .await?
        .into_iter()
        .map(|message| message.text)
        .collect();
    assert_eq!(told, ["nap 800", "rested"]);
    Ok(())
}

#[tokio::test]
async fn a_message_kept_for_later_is_sent_by_the_clock() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let mut events = team.core.watch();

    // A file attached meanwhile goes with it, which is what the screen says before keeping it.
    attach(&team, &id).await?;
    let later = request("echo mais tarde");
    let sent = later.id.clone();
    team.core.schedule(id.clone(), later, now() + 200).await?;

    until_done(&mut events, &id, &nina).await?;
    let told = last_text(&team, &id).await?;
    let with_it = "mais tarde\n\nFiles the person attached.";
    assert!(told.starts_with(with_it), "{told}");
    let files = open(&team, &id).await?.attachments;
    assert_eq!(files[0].message_id.as_ref(), Some(&sent));
    Ok(())
}

#[tokio::test]
async fn one_no_bot_can_answer_stays_as_not_sent() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    team.core.remove_agent(nina, PersonId::owner()).await?;
    let mut events = team.core.watch();

    team.core
        .schedule(id, request("echo ninguém"), now() + 100)
        .await?;

    let failed = told(&mut events, |event| match event {
        Event::Scheduled { scheduled, .. } => scheduled
            .iter()
            .find(|one| one.failed)
            .map(|one| one.text.clone()),
        _ => None,
    })
    .await?;
    assert_eq!(failed, "echo ninguém");
    Ok(())
}

#[tokio::test]
async fn one_kept_by_who_may_no_longer_write_there_calls_no_bot() -> Result<()> {
    for lost in ["only reads now", "removed", "kept from the bot"] {
        let (team, nina) = team_of_one(Engine::Claude, 4).await?;
        let bia = joined(&team, "Bia").await?;
        let (mut events, id) = begun_by(&team, &nina, &bia, "echo oi").await?;
        until_done(&mut events, &id, &nina).await?;
        let said = messages(&team, &id).await?.len();
        let mut later = request("echo tarde demais");
        later.by = Some(bia.clone());
        let hour = now() + 60_000;
        team.core.schedule(id.clone(), later, hour).await?;
        match lost {
            "only reads now" => {
                team.core.set_role(bia, Role::Viewer, None).await?;
            }
            "removed" => {
                team.core.remove_person(bia).await?;
            }
            _ => {
                let owner = PersonId::owner();
                team.core
                    .set_bot_users(nina, owner, Audience::Mine, Vec::new())
                    .await?;
            }
        }
        let mut events = team.core.watch();

        team.core.send_scheduled(hour).await?;

        assert_eq!(messages(&team, &id).await?.len(), said, "{lost}");
        // Who is removed takes along what they kept, so there is nothing left to mark.
        if lost != "removed" {
            told(&mut events, |event| match event {
                Event::Scheduled { scheduled, .. } => {
                    scheduled.iter().find(|one| one.failed).map(|_| ())
                }
                _ => None,
            })
            .await?;
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_bot_puts_a_card_under_its_answer_and_the_next_words_answer_its_idea() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let mut lawyer = Profile::new("Ivo", Engine::Claude, "fake");
    lawyer.role = "Contratos".to_owned();
    team.core.update_agent(ivo.clone(), lawyer).await?;
    let asking = r#"tool answer_card {"proposal":true}"#;
    let mut events = team.core.watch();
    // Who comes first answers what names nobody: the fake does only what begins a message.
    let id = team.converse(&[&nina, &ivo], asking).await?;
    until_done(&mut events, &id, &nina).await?;
    let answer = messages(&team, &id).await?.pop().context("no answer")?;
    assert_eq!(
        answer.card.as_deref(),
        Some(&Card {
            proposal: true,
            ..Card::default()
        })
    );

    // It speaks of what Ivo does, and still answers Nina's idea.
    send_and_wait(&team, &id, &nina, "echo os contratos, pode").await?;

    assert_eq!(last_text(&team, &id).await?, "os contratos, pode");
    Ok(())
}

/// Catches a proposal of a widget taken for a text to be sent, and one with half of what it shows.
#[tokio::test]
async fn a_bot_proposes_a_widget_of_the_first_screen_under_its_answer() -> Result<()> {
    let (team, nina) = researching().await?;
    let mut events = team.core.watch();
    let whole =
        r#"tool answer_card {"widget":"parcel","title":"Chega hoje","text":"Saiu às 9:20"}"#;
    let id = team.converse(&[&nina], whole).await?;
    until_done(&mut events, &id, &nina).await?;
    let answer = messages(&team, &id).await?.pop().context("no answer")?;
    assert_eq!(
        answer.card.as_deref(),
        Some(&Card {
            widget: Some(OfferedWidget {
                kind: WidgetKind::Parcel,
                title: "Chega hoje".to_owned(),
                text: "Saiu às 9:20".to_owned(),
            }),
            ..Card::default()
        })
    );

    let half = r#"tool answer_card {"widget":"parcel","title":"Chega hoje"}"#;
    send_and_wait(&team, &id, &nina, half).await?;
    let answer = messages(&team, &id).await?.pop().context("no answer")?;
    assert_eq!(answer.card, None);
    Ok(())
}

#[tokio::test]
async fn an_answer_sent_on_takes_its_files_once_and_reaches_all_groups_or_none() -> Result<()> {
    let (team, nina) = researching().await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let report = json!({
        "title": "Pousadas em Recife",
        "summary": "Três pousadas.",
        "sources": [{"url": "https://exemplo.test/a", "title": "Guia"}],
        "claims": [{"text": "A diária começa em R$ 180.", "sources": [1]}],
    });
    let asked = format!("all {} && {}", research(), tool("report_deliver", &report));
    let from = converse_and_wait(&team, &nina, &asked).await?;
    let answer = messages(&team, &from).await?.pop().context("no answer")?.id;
    let (_, written) = made_file(&team, &from).await?;
    let mut groups = Vec::new();
    for _ in 0..3 {
        let mut events = team.core.watch();
        let group = team.converse(&[&nina, &ivo], "echo grupo").await?;
        until_done(&mut events, &group, &nina).await?;
        groups.push(group);
    }
    let [first, gone, last] = &groups[..] else {
        anyhow::bail!("{groups:?}");
    };
    let owner = PersonId::owner();
    let send = |targets| {
        let (from, answer) = (from.clone(), answer.clone());
        team.core.send_on(from, answer, targets, owner.clone())
    };
    let copy = MessageId::random();

    // Asked twice, as after a connection that fell.
    send(vec![(first.clone(), copy.clone())]).await?;
    send(vec![(first.clone(), copy.clone())]).await?;

    let there = messages(&team, first).await?;
    assert_eq!(there.iter().filter(|one| one.origin.is_some()).count(), 1);
    let (file, its) = made_file(&team, first).await?;
    assert_eq!((its, file.made.is_none()), (written, true));
    let shown = open(&team, first).await?.attachments;
    assert_eq!(shown[0].message_id.as_ref(), Some(&copy));

    team.core
        .remove_conversation(gone.clone(), PersonId::owner())
        .await?;
    let both = vec![
        (last.clone(), MessageId::random()),
        (gone.clone(), MessageId::random()),
    ];
    let refused = send(both).await;

    assert!(refused.is_err(), "{refused:?}");
    let untouched = open(&team, last).await?;
    assert_eq!(untouched.latest.messages.len(), 2);
    assert!(untouched.attachments.is_empty());
    Ok(())
}
