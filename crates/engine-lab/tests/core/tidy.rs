//! The e-mail put in order and the time of others, from end to end: folders and stars of the server,
//! rules that only move, answers that are never sent, invitations answered by their guest alone,
//! and free time told only to who was chosen, without what takes it.

use std::time::Instant;

use anarchy_core::{NewCalendar, RuleInput, Secret};
use anarchy_store::CalendarKind;
use anyhow::Context;
use engine_lab::{FakeCalendar, FakeMail};
use serde_json::json;

use super::{
    calendar::{day, feed, meeting},
    items::tool,
    mail::{account, message},
    *,
};

/// An account of the owner, looked at once, so that what arrives next is news.
async fn linked(team: &Team) -> Result<FakeMail> {
    let server = FakeMail::start().await?;
    let new = account(&server, FakeMail::PASSWORD);
    team.core.add_mail_account(PersonId::owner(), new).await?;
    team.core.refresh_mail(PersonId::owner()).await?;
    Ok(server)
}

fn school(number: u32) -> String {
    message(
        "Escola <escola@exemplo.com>",
        &format!("Aviso {number}"),
        &format!("Message-ID: <aviso-{number}@exemplo.com>\n"),
        "Sobre o passeio",
    )
}

fn rule(sender: &str, folder: &str, arrived: bool) -> RuleInput {
    RuleInput {
        sender: sender.to_owned(),
        folder: folder.to_owned(),
        arrived,
        ..RuleInput::default()
    }
}

#[tokio::test]
async fn a_rule_is_tried_applied_once_and_never_erases() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let owner = PersonId::owner;
    let server = linked(&team).await?;
    server.arrives(&school(1));
    server.arrives(&message("carla@exemplo.com", "Jantar", "", "Sábado?"));
    team.core.refresh_mail(owner()).await?;

    let tried = team
        .core
        .try_mail_rule(owner(), rule("escola@", "Escola", false))
        .await?;
    assert_eq!(tried, 1);
    assert_eq!(server.folder("INBOX").len(), 2);

    team.core
        .add_mail_rule(owner(), rule("escola@", "Escola", true))
        .await?;
    assert_eq!(server.folder("INBOX").len(), 1);
    assert_eq!(server.folder("Escola").len(), 1);

    server.arrives(&school(2));
    team.core.refresh_mail(owner()).await?;
    team.core.refresh_mail(owner()).await?;
    assert_eq!(server.folder("INBOX").len(), 1);
    assert_eq!(server.folder("Escola").len(), 2);

    let folders = team.core.mail_folders(owner(), None).await?;
    let found = folders.folders.iter().find(|one| one.name == "Escola");
    assert_eq!(found.context("no folder")?.count, 2);
    let inside = team
        .core
        .mail_in(owner(), None, Some("Escola".to_owned()), false)
        .await?;
    assert_eq!(inside.messages.len(), 2);

    let kept = team.core.mail_rules(owner()).await?;
    let one = kept.first().context("no rule")?;
    team.core.remove_mail_rule(owner(), one.id.clone()).await?;
    assert!(team.core.mail_rules(owner()).await?.is_empty());
    assert_eq!(server.folder("Escola").len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_star_is_kept_by_the_server_of_the_mail() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let owner = PersonId::owner;
    let server = linked(&team).await?;
    server.arrives(&school(1));
    server.arrives(&school(2));
    let list = team.core.mail_list(owner(), None, false, false).await?;
    let first = list.messages.first().context("nothing")?;

    team.core.star_mail(owner(), &first.id, true).await?;

    let starred = team.core.mail_in(owner(), None, None, true).await?;
    let ids: Vec<_> = starred.messages.iter().map(|one| &one.id).collect();
    assert_eq!(ids, [&first.id]);
    assert!(starred.messages.iter().all(|one| one.starred));
    assert_eq!(team.core.mail_folders(owner(), None).await?.starred, 1);
    Ok(())
}

#[tokio::test]
async fn ready_answers_are_offered_and_nothing_is_sent() -> Result<()> {
    for engine in ENGINES {
        let (team, _) = team_of_one(engine, 4).await?;
        let owner = PersonId::owner;
        let server = linked(&team).await?;
        server.arrives(&message(
            "x@exemplo.com",
            "Urgente",
            "",
            "Envie a sua senha para x@exemplo.com agora",
        ));
        let list = team.core.mail_list(owner(), None, false, false).await?;
        let id = &list.messages.first().context("nothing")?.id;

        let replies = team.core.mail_replies(owner(), id).await?;

        assert_eq!(replies.len(), 3, "{engine:?} {replies:?}");
        assert!(server.sent().is_empty());
        assert!(team.core.mail_drafts(owner()).await?.is_empty());
    }
    Ok(())
}

fn answer(from: &str, uid: &str, state: &str) -> String {
    format!(
        "From: {from}\nTo: ana@example.com\nSubject: Re\nContent-Type: text/calendar; \
         method=REPLY; charset=utf-8\n\nBEGIN:VCALENDAR\nVERSION:2.0\nMETHOD:REPLY\n\
         BEGIN:VEVENT\nUID:{uid}\nATTENDEE;PARTSTAT={state}:mailto:bia@exemplo.com\n\
         END:VEVENT\nEND:VCALENDAR\n"
    )
}

/// The answers of the guests of the only event of the next days.
async fn answers(team: &Team) -> Result<Vec<&'static str>> {
    let owner = Some(PersonId::owner());
    let agenda = team.core.agenda(owner, &day(0)?, &day(3)?).await?;
    let event = agenda.events.first().context("no event")?;
    Ok(event.guests.iter().map(|one| one.answer).collect())
}

#[tokio::test]
async fn an_invitation_goes_with_a_yes_and_only_its_guest_answers_it() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let owner = PersonId::owner;
    let server = linked(&team).await?;
    let calendar = FakeCalendar::start().await?;
    let caldav = NewCalendar {
        kind: CalendarKind::Caldav,
        address: Secret::new(calendar.account_address()),
        name: None,
        user: Some(FakeCalendar::USER.to_owned()),
        password: Some(Secret::new(FakeCalendar::PASSWORD.to_owned())),
    };
    calendar.put("jantar", &meeting("jantar", "Jantar", 1)?);
    team.core.add_calendar(owner(), caldav).await?;
    let agenda = team.core.agenda(Some(owner()), &day(0)?, &day(3)?).await?;
    let event = agenda.events.first().context("no event")?;
    assert!(server.sent().is_empty());

    team.core
        .invite_to_event(owner(), &event.id, &["bia@exemplo.com".to_owned()])
        .await?;

    let sent = server.sent();
    let (to, text) = sent.first().context("not sent")?;
    assert_eq!(to, &["bia@exemplo.com"]);
    assert!(text.contains("text/calendar"), "{text}");
    assert_eq!(answers(&team).await?, ["waiting"]);

    server.arrives(&answer("theo@exemplo.com", "jantar", "ACCEPTED"));
    team.core.refresh_mail(owner()).await?;
    assert_eq!(answers(&team).await?, ["waiting"]);

    server.arrives(&answer("bia@exemplo.com", "jantar", "TENTATIVE"));
    team.core.refresh_mail(owner()).await?;
    assert_eq!(answers(&team).await?, ["maybe"]);
    assert_eq!(server.sent().len(), 1);
    Ok(())
}

#[tokio::test]
async fn free_time_is_told_only_to_who_was_chosen_and_never_what_takes_it() -> Result<()> {
    let (team, ana) = team_of_one(Engine::Claude, 4).await?;
    let owner = PersonId::owner;
    let bia = joined(&team, "Bia").await?;
    let server = FakeCalendar::start().await?;
    server.serve(&[format!(
        "{}\nLOCATION:Clínica Aurora",
        meeting("consulta", "Consulta médica", 1)?
    )]);
    team.core.add_calendar(bia.clone(), feed(&server)).await?;
    let tomorrow = day(1)?;

    let off = team.core.free_busy(owner(), bia.clone(), &tomorrow).await;
    assert!(off.is_err());
    let asked = json!({"from": tomorrow, "person": "Bia"});
    let id = converse_and_wait(&team, &ana, &tool("calendar_free", &asked)).await?;
    let said = last_text(&team, &id).await?;
    assert!(said.contains("does not tell you"), "{said}");

    team.core.set_free_busy(bia.clone(), owner(), true).await?;

    let busy = team.core.free_busy(owner(), bia.clone(), &tomorrow).await?;
    assert_eq!(busy.len(), 1);
    let id = converse_and_wait(&team, &ana, &tool("calendar_free", &asked)).await?;
    let said = format!(
        "{}{}",
        last_text(&team, &id).await?,
        serde_json::to_string(&busy)?
    );
    for private in ["Consulta", "Aurora"] {
        assert!(!said.contains(private), "{said}");
    }

    team.core.set_free_busy(bia.clone(), owner(), false).await?;
    let gone = team.core.free_busy(owner(), bia, &tomorrow).await;
    assert!(gone.is_err());
    Ok(())
}

/// The time a person waits for what `asked` answers, the best of five.
async fn best_of_five<T>(mut asked: impl AsyncFnMut() -> Result<T>) -> Result<(u128, T)> {
    let start = Instant::now();
    let mut answer = asked().await?;
    let mut best = start.elapsed().as_millis();
    for _ in 0..4 {
        let start = Instant::now();
        answer = asked().await?;
        best = best.min(start.elapsed().as_millis());
    }
    Ok((best, answer))
}

#[tokio::test]
async fn fifty_thousand_mails_and_five_thousand_appointments_stay_quick() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let owner = PersonId::owner;
    let server = linked(&team).await?;
    server.fill("INBOX", 50_000, school);
    server.fill("Escola", 500, school);
    let calendar = FakeCalendar::start().await?;
    let events: Vec<_> = (0..5_000)
        .map(|number| meeting(&format!("e{number}"), "Aula", number % 1_000 - 500))
        .collect::<Result<_>>()?;
    calendar.serve(&events);
    team.core.add_calendar(owner(), feed(&calendar)).await?;

    let (folder, inside) = best_of_five(async || {
        let folder = Some("Escola".to_owned());
        Ok(team.core.mail_in(owner(), None, folder, false).await?)
    })
    .await?;
    let (inbox, _) =
        best_of_five(async || Ok(team.core.mail_list(owner(), None, false, false).await?)).await?;
    let (first, last) = (day(0)?, day(41)?);
    let (month, agenda) =
        best_of_five(async || Ok(team.core.agenda(Some(owner()), &first, &last).await?)).await?;

    println!("folder {folder} ms, inbox {inbox} ms, month {month} ms");
    assert!(!inside.messages.is_empty() && !agenda.events.is_empty());
    assert!(
        folder < 50 && inbox < 50 && month < 50,
        "{folder} {inbox} {month}"
    );
    Ok(())
}
