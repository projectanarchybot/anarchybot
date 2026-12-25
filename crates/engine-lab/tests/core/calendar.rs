//! The calendars from end to end, against a calendar server of ours: kept and read, a person's own,
//! and written only with a yes.

use anarchy_core::{Agenda, EventInput, ItemInput, NewCalendar, Secret};
use anarchy_store::{
    Answer, AutomationId, AutomationPlan, AutomationState, Back, CalendarKind, FlowStep,
    SourceError, Tools,
};
use anyhow::Context;
use engine_lab::FakeCalendar;
use jiff::{ToSpan, ZonedDateTime, civil::Date, tz::TimeZone};
use serde_json::{Value, json};
use tokio::sync::broadcast::error::TryRecvError;

use super::{automations::refused_in_a_test, items::tool, *};

fn today() -> Date {
    ZonedDateTime::now().with_time_zone(TimeZone::UTC).date()
}

/// The day `after` days from today, as `YYYY-MM-DD`.
pub(super) fn day(after: i32) -> Result<String> {
    Ok(today().checked_add(after.days())?.to_string())
}

/// The same as `YYYYMMDD`.
pub(super) fn compact(after: i32) -> Result<String> {
    Ok(day(after)?.replace('-', ""))
}

/// An event of an hour at ten, `after` days from today.
pub(super) fn meeting(identifier: &str, title: &str, after: i32) -> Result<String> {
    let date = compact(after)?;
    Ok(format!(
        "UID:{identifier}\nSUMMARY:{title}\nDTSTART:{date}T100000Z\nDTEND:{date}T110000Z"
    ))
}

pub(super) fn feed(calendar: &FakeCalendar) -> NewCalendar {
    NewCalendar {
        kind: CalendarKind::Ics,
        address: Secret::new(calendar.feed_address()),
        name: Some("Casa".to_owned()),
        user: None,
        password: None,
    }
}

pub(super) fn account(calendar: &FakeCalendar, password: &str) -> NewCalendar {
    NewCalendar {
        kind: CalendarKind::Caldav,
        address: Secret::new(calendar.account_address()),
        name: None,
        user: Some(FakeCalendar::USER.to_owned()),
        password: Some(Secret::new(password.to_owned())),
    }
}

/// A month of the owner's page, from today.
async fn agenda(team: &Team) -> Result<Agenda> {
    let owner = Some(PersonId::owner());
    Ok(team.core.agenda(owner, &day(0)?, &day(40)?).await?)
}

async fn titles(team: &Team) -> Result<Vec<String>> {
    let events = agenda(team).await?.events;
    Ok(events.into_iter().map(|event| event.title).collect())
}

/// Whether the pages were told that the calendars changed since the last look.
fn told(events: &mut Receiver<Event>) -> bool {
    let mut told = false;
    loop {
        match events.try_recv() {
            Ok(event) => told |= event == Event::Calendar,
            Err(TryRecvError::Lagged(_)) => told = true,
            Err(TryRecvError::Empty | TryRecvError::Closed) => return told,
        }
    }
}

#[tokio::test]
async fn a_file_is_read_with_what_repeats_moved_cancelled_and_of_whole_days() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let server = FakeCalendar::start().await?;
    let (first, moved) = (compact(1)?, compact(16)?);
    let (second, third) = (compact(8)?, compact(15)?);
    server.serve(&[
        format!(
            "UID:treino\nSUMMARY:Treino\nDTSTART:{first}T070000Z\nDTEND:{first}T080000Z\n\
             RRULE:FREQ=WEEKLY;COUNT=4\nEXDATE:{second}T070000Z"
        ),
        format!(
            "UID:treino\nSUMMARY:Treino adiado\nRECURRENCE-ID:{third}T070000Z\n\
             DTSTART:{moved}T180000Z\nDTEND:{moved}T190000Z"
        ),
        format!(
            "UID:viagem\nSUMMARY:Viagem\nDTSTART;VALUE=DATE:{}\nDTEND;VALUE=DATE:{}",
            compact(3)?,
            compact(5)?
        ),
    ]);

    team.core
        .add_calendar(PersonId::owner(), feed(&server))
        .await?;

    let events = agenda(&team).await?.events;
    let seen: Vec<_> = events.iter().map(|one| one.title.as_str()).collect();
    assert_eq!(seen, ["Treino", "Viagem", "Treino adiado", "Treino"]);
    let trip = &events[1];
    assert_eq!(
        (trip.day.clone(), trip.until.clone()),
        (Some(day(3)?), Some(day(4)?))
    );
    assert!(
        events
            .iter()
            .all(|one| !one.editable && one.calendar == "Casa")
    );
    Ok(())
}

#[tokio::test]
async fn the_hour_of_a_zone_holds_over_the_change_of_the_clocks() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let server = FakeCalendar::start().await?;
    // The March that is within what is kept.
    let year = today().year() + i16::from(today().month() > 3);
    server.serve(&[format!(
        "UID:aula\nSUMMARY:Aula\nDTSTART;TZID=America/New_York:{year}0301T090000\n\
         DURATION:PT1H\nRRULE:FREQ=WEEKLY;COUNT=3"
    )]);

    team.core
        .add_calendar(PersonId::owner(), feed(&server))
        .await?;

    let (from, to) = (format!("{year}-03-01"), format!("{year}-03-31"));
    let owner = Some(PersonId::owner());
    let events = team.core.agenda(owner, &from, &to).await?.events;
    let hours: Vec<_> = events
        .iter()
        .map(|one| one.start_at.rem_euclid(86_400_000) / 3_600_000)
        .collect();
    // Before the second Sunday of March New York is five hours behind, then four.
    assert_eq!(hours, [14, 14, 13]);
    Ok(())
}

/// The owner reads a calendar that has one appointment.
async fn team_with_a_feed() -> Result<(Team, FakeCalendar)> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let server = FakeCalendar::start().await?;
    server.serve(&[meeting("a", "Dentista", 2)?]);
    team.core
        .add_calendar(PersonId::owner(), feed(&server))
        .await?;
    Ok((team, server))
}

#[tokio::test]
async fn nothing_new_writes_nothing_and_one_that_fails_comes_back() -> Result<()> {
    let (team, server) = team_with_a_feed().await?;
    let owner = PersonId::owner;
    let mut events = team.core.watch();

    team.core.refresh_calendars(owner()).await?;
    assert!(!told(&mut events));

    server.break_down(true);
    team.core.refresh_calendars(owner()).await?;
    let failed = team.core.calendars(owner()).await?;
    assert_eq!(failed[0].error, Some(SourceError::Offline));
    assert_eq!(titles(&team).await?, ["Dentista"]);
    assert!(told(&mut events));

    server.break_down(false);
    server.serve(&[meeting("a", "Dentista", 2)?, meeting("b", "Banco", 3)?]);
    team.core.refresh_calendars(owner()).await?;
    let back = team.core.calendars(owner()).await?;
    assert_eq!(back[0].error, None);
    assert_eq!(titles(&team).await?, ["Dentista", "Banco"]);
    Ok(())
}

#[tokio::test]
async fn a_calendar_that_cannot_be_read_is_not_kept() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let server = FakeCalendar::start().await?;

    let wrong = account(&server, "errada");
    let refused = team.core.add_calendar(PersonId::owner(), wrong).await;

    assert!(refused.is_err(), "{refused:?}");
    assert!(team.core.calendars(PersonId::owner()).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_events_of_another_person_are_never_shown_nor_named() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let server = FakeCalendar::start().await?;
    server.serve(&[meeting("a", "Terapia", 2)?]);
    let bia = joined(&team, "Bia").await?;
    team.core.add_calendar(bia.clone(), feed(&server)).await?;
    let hers = team.core.calendars(bia.clone()).await?;

    assert!(team.core.calendars(PersonId::owner()).await?.is_empty());
    assert!(titles(&team).await?.is_empty());
    let nobody = team.core.agenda(None, &day(0)?, &day(40)?).await?;
    assert!(nobody.events.is_empty());
    let removing = team
        .core
        .remove_calendar(PersonId::owner(), hers[0].id.clone())
        .await;
    let why = removing.err().context("removed")?.to_string();
    assert!(!why.contains("Casa") && !why.contains("Terapia"), "{why}");
    let of_bia = team.core.agenda(Some(bia), &day(0)?, &day(40)?).await?;
    assert_eq!(of_bia.events.len(), 1);
    Ok(())
}

/// Nina allowed the calendar, with the account of the server linked to the owner.
async fn with_account(engine: Engine) -> Result<(Team, AgentId, FakeCalendar)> {
    let team = Team::start(fake(), 4).await?;
    let nina = team
        .agent_with("Nina", engine, |profile| {
            profile.tools = Tools {
                calendar: true,
                ..profile.tools.clone()
            };
            profile.autonomy = Autonomy::Act;
        })
        .await?;
    let server = FakeCalendar::start().await?;
    server.put("dentista", &meeting("dentista", "Dentista", 2)?);
    let new = account(&server, FakeCalendar::PASSWORD);
    team.core.add_calendar(PersonId::owner(), new).await?;
    Ok((team, nina, server))
}

fn new_event(title: &str) -> Result<String> {
    let start = format!("{}T15:00", day(4)?);
    Ok(tool(
        "calendar_put",
        &json!({"title": title, "start": start}),
    ))
}

#[tokio::test]
async fn an_agent_finds_what_is_there_and_writes_only_with_a_yes() -> Result<()> {
    for engine in ENGINES {
        let (team, nina, server) = with_account(engine).await?;

        let found = tool("calendar_find", &json!({}));
        let id = converse_and_wait(&team, &nina, &found).await?;
        let said = last_text(&team, &id).await?;
        assert!(said.contains("Dentista"), "{engine:?} {said}");

        for (answer, written) in [(Answer::Refuse, 0), (Answer::Once, 1)] {
            let mut events = team.core.watch();
            // Even one that may do everything is asked.
            let id = team.converse(&[&nina], &new_event("Cartório")?).await?;
            let request = asked_of_person(&mut events).await?;
            assert!(request.each_time, "what leaves is asked every time");
            let shown = request.command.clone().unwrap_or_default();
            assert!(
                shown.contains("Cartório") && shown.contains("15:00"),
                "{shown}"
            );
            assert!(server.writes().is_empty());

            team.core.answer(request.id, answer).await?;
            until_done(&mut events, &id, &nina).await?;

            assert_eq!(server.writes().len(), written, "{engine:?}");
        }
        assert!(titles(&team).await?.contains(&"Cartório".to_owned()));
    }
    Ok(())
}

#[tokio::test]
async fn what_an_agent_wrote_is_taken_back_unless_it_changed_since() -> Result<()> {
    let (team, nina, _server) = with_account(Engine::Claude).await?;
    let owner = PersonId::owner();
    let added = |title: &'static str| {
        let (team, nina) = (&team, &nina);
        async move {
            let mut events = team.core.watch();
            let id = team.converse(&[nina], &new_event(title)?).await?;
            let request = asked_of_person(&mut events).await?;
            team.core.answer(request.id, Answer::Once).await?;
            until_done(&mut events, &id, nina).await?;
            let deeds = team.core.deeds(PersonId::owner(), None).await?;
            let deed = deeds.into_iter().find(|deed| deed.title.contains(title));
            deed.context("not kept in the history")
        }
    };

    let deed = added("Cartório").await?;
    assert_eq!((deed.kind.as_str(), deed.back), ("eventAdded", Back::Undo));
    team.core.undo_deed(owner.clone(), &deed.id).await?;
    assert!(!titles(&team).await?.contains(&"Cartório".to_owned()));
    // Once is all.
    assert!(team.core.undo_deed(owner.clone(), &deed.id).await.is_err());

    let deed = added("Reunião").await?;
    let events = agenda(&team).await?.events;
    let event = events.into_iter().find(|event| event.title == "Reunião");
    let change = EventInput {
        id: Some(event.context("no event")?.id),
        title: Some("Reunião mudada".to_owned()),
        ..EventInput::default()
    };
    team.core.put_event(owner.clone(), change).await?;

    assert!(team.core.undo_deed(owner.clone(), &deed.id).await.is_err());
    assert!(titles(&team).await?.contains(&"Reunião mudada".to_owned()));
    // Nobody else takes it back, and it is still there to be taken back.
    let bia = joined(&team, "Bia").await?;
    assert!(team.core.undo_deed(bia, &deed.id).await.is_err());
    Ok(())
}

/// The agent asks to remove an event, and the request waits for the person.
async fn asked_to_remove(
    team: &Team,
    agent: &AgentId,
    event: &str,
) -> Result<(Receiver<Event>, ConversationId, Approval)> {
    let mut events = team.core.watch();
    let input = json!({"id": event, "remove": true});
    let put = tool("calendar_put", &input);
    let id = team.converse(&[agent], &put).await?;
    let request = asked_of_person(&mut events).await?;
    Ok((events, id, request))
}

#[tokio::test]
async fn one_time_of_a_repeating_event_is_cancelled_alone() -> Result<()> {
    let (team, nina, server) = with_account(Engine::Claude).await?;
    let weekly = format!("{}\nRRULE:FREQ=WEEKLY;COUNT=3", meeting("ioga", "Ioga", 1)?);
    server.put("ioga", &weekly);
    team.core.refresh_calendars(PersonId::owner()).await?;
    let events = agenda(&team).await?.events;
    let ioga: Vec<_> = events.iter().filter(|one| one.title == "Ioga").collect();
    assert_eq!(ioga.len(), 3);

    let (mut events, id, request) = asked_to_remove(&team, &nina, &ioga[1].id).await?;
    team.core.answer(request.id, Answer::Once).await?;
    until_done(&mut events, &id, &nina).await?;

    let left = titles(&team).await?;
    assert_eq!(left.iter().filter(|title| *title == "Ioga").count(), 2);
    let kept = server.objects().join("\n");
    assert!(kept.contains("EXDATE") && kept.contains("RRULE"), "{kept}");
    Ok(())
}

#[tokio::test]
async fn what_changed_after_it_was_shown_is_not_written() -> Result<()> {
    let (team, nina, server) = with_account(Engine::Claude).await?;
    let events = agenda(&team).await?.events;
    let dentist = events.first().context("no event")?;
    let (mut events, id, request) = asked_to_remove(&team, &nina, &dentist.id).await?;

    server.put("dentista", &meeting("dentista", "Cirurgia", 2)?);
    team.core.refresh_calendars(PersonId::owner()).await?;
    team.core.answer(request.id, Answer::Once).await?;
    until_done(&mut events, &id, &nina).await?;

    assert!(server.writes().is_empty());
    assert!(titles(&team).await?.contains(&"Cirurgia".to_owned()));
    Ok(())
}

#[tokio::test]
async fn a_test_of_an_automation_writes_no_event() -> Result<()> {
    let (team, nina, server) = with_account(Engine::Claude).await?;
    let plan = automation("item_made", &nina, &new_event("Não marque")?, &[]);

    refused_in_a_test(&team, &nina, plan).await?;

    assert!(server.writes().is_empty());
    Ok(())
}

#[tokio::test]
async fn a_person_writes_changes_and_removes_an_event_without_being_asked() -> Result<()> {
    let (team, _, server) = with_account(Engine::Claude).await?;
    let owner = PersonId::owner;
    let start = format!("{}T15:00", day(4)?);
    let new = EventInput {
        title: Some("Oficina".to_owned()),
        start: Some(start),
        place: Some("Rua das Flores, 10".to_owned()),
        ..EventInput::default()
    };
    team.core.put_event(owner(), new).await?;
    let events = agenda(&team).await?.events;
    let made = events.iter().find(|one| one.title == "Oficina");
    let made = made.context("not there")?;
    assert_eq!(made.place, "Rua das Flores, 10");
    assert!(server.objects().join("\n").contains("Oficina"));

    let changed = EventInput {
        id: Some(made.id.clone()),
        title: Some("Revisão".to_owned()),
        ..EventInput::default()
    };
    team.core.put_event(owner(), changed).await?;
    assert!(titles(&team).await?.contains(&"Revisão".to_owned()));

    let gone = EventInput {
        id: Some(made.id.clone()),
        remove: true,
        ..EventInput::default()
    };
    team.core.put_event(owner(), gone).await?;
    assert_eq!(titles(&team).await?, ["Dentista"]);
    Ok(())
}

#[tokio::test]
async fn a_person_changes_nothing_of_a_calendar_that_is_only_read() -> Result<()> {
    let (team, server) = team_with_a_feed().await?;
    let owner = PersonId::owner;
    let events = agenda(&team).await?.events;
    let dentist = events.first().context("no event")?;

    let gone = EventInput {
        id: Some(dentist.id.clone()),
        remove: true,
        ..EventInput::default()
    };
    let refused = team.core.put_event(owner(), gone).await;

    assert!(refused.is_err(), "{refused:?}");
    assert!(server.writes().is_empty());
    Ok(())
}

pub(super) fn automation(
    event: &str,
    agent: &AgentId,
    task: &str,
    with: &[(&str, &str)],
) -> AutomationPlan {
    AutomationPlan {
        id: AutomationId::random(),
        name: "Aviso".to_owned(),
        event: event.to_owned(),
        with: with
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        only_if: None,
        missing: None,
        gather: None,
        steps: vec![FlowStep {
            agent_id: agent.clone(),
            task: task.to_owned(),
            wait: false,
        }],
        ask: anarchy_store::AskBefore::Outside,
        on: true,
    }
}

/// Waits until the automation ran to its end, and returns how many times it was set off.
pub(super) async fn ran(
    team: &Team,
    events: &mut Receiver<Event>,
    id: &AutomationId,
) -> Result<usize> {
    loop {
        let automations = team.core.automations(Some(PersonId::owner())).await?;
        let found = automations.iter().find(|one| one.plan.id == *id);
        let found = found.context("no automation")?;
        let done = found
            .runs
            .first()
            .is_some_and(|run| run.state == AutomationState::Done);
        if done {
            return Ok(found.runs.len());
        }
        events_until(events, |_| true).await?;
    }
}

#[tokio::test]
async fn an_event_that_is_new_or_about_to_start_sets_automations_off_once() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let server = FakeCalendar::start().await?;
    server.serve(&[meeting("a", "Antiga", 2)?]);
    team.core
        .add_calendar(PersonId::owner(), feed(&server))
        .await?;
    let project = team.project_id.clone();
    let changed = automation("event_changed", &nina, "echo ok", &[("calendar", "Casa")]);
    let soon = automation("event_soon", &nina, "echo ok", &[("before", "30")]);
    for plan in [&changed, &soon] {
        team.core
            .save_automation(project.clone(), plan.clone(), PersonId::owner())
            .await?;
    }
    let mut events = team.core.watch();
    let start = ZonedDateTime::now()
        .with_time_zone(TimeZone::UTC)
        .checked_add(10.minutes())?
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string();
    server.serve(&[
        meeting("a", "Antiga", 2)?,
        format!("UID:b\nSUMMARY:Agora\nDTSTART:{start}"),
    ]);

    // Looked at twice, told once.
    for _ in 0..2 {
        team.core.refresh_calendars(PersonId::owner()).await?;
        for id in [&changed.id, &soon.id] {
            assert_eq!(ran(&team, &mut events, id).await?, 1);
        }
    }
    Ok(())
}

fn thing(title: &str, extra: Value) -> Result<ItemInput> {
    let mut input = json!({"kind": "task", "title": title});
    if let (Some(input), Some(extra)) = (input.as_object_mut(), extra.as_object()) {
        input.extend(extra.clone());
    }
    Ok(serde_json::from_value(input)?)
}

#[tokio::test]
async fn the_subscribed_address_gives_the_things_with_a_date_of_one_person() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let bia = joined(&team, "Bia").await?;
    let owner = PersonId::owner;
    let dated = thing("Pagar a luz", json!({"date": day(3)?}))?;
    team.core.save_item(owner(), dated).await?;
    let undated = thing("Sem data", json!({}))?;
    team.core.save_item(owner(), undated).await?;
    let hers = thing("Segredo da Bia", json!({"date": day(3)?}))?;
    team.core.save_item(bia, hers).await?;

    let secret = team.core.new_calendar_feed(owner()).await?;
    let served = team.core.calendar_feed(secret.expose()).await?;

    let served = served.context("no calendar")?;
    assert!(served.contains("SUMMARY:Pagar a luz"), "{served}");
    assert!(
        !served.contains("Sem data") && !served.contains("Bia"),
        "{served}"
    );
    let newer = team.core.new_calendar_feed(owner()).await?;
    assert_eq!(team.core.calendar_feed(secret.expose()).await?, None);
    assert!(team.core.calendar_feed(newer.expose()).await?.is_some());
    team.core.end_calendar_feed(owner()).await?;
    assert_eq!(team.core.calendar_feed(newer.expose()).await?, None);
    Ok(())
}
