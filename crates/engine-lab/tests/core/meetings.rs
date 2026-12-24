//! Meetings of a group. The fake engine does in each turn what the topic says.

use anarchy_store::{
    Audience, Every, ItemFilter, Meeting, MeetingEdit, MeetingState, PointKind, TopicEdit,
    TopicState,
};
use anyhow::Context;

use super::{
    automations::{done, plan, save},
    flows::step,
    guests::invited,
    *,
};

/// A task of Ivo, noted with the tool a meeting gives.
const NOTES_A_TASK: &str = r#"tool meeting_note {"kind":"task","text":"Pedir café","whose":"Ivo"}"#;
/// A question only the person can settle.
const ASKS_THE_PERSON: &str = r#"tool meeting_note {"kind":"open","text":"Para o mês?"}"#;

/// A task of the person from outside, noted the same way.
const NOTES_FOR_THE_GUEST: &str =
    r#"tool meeting_note {"kind":"task","text":"Trazer o bolo","whose":"Bia"}"#;

/// A group and the meeting marked in it.
struct Group {
    team: Team,
    nina: AgentId,
    ivo: AgentId,
    id: ConversationId,
    events: Receiver<Event>,
}

async fn group() -> Result<Group> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina, &ivo], "@Nina echo oi").await?;
    until_done(&mut events, &id, &nina).await?;
    Ok(Group {
        team,
        nina,
        ivo,
        id,
        events,
    })
}

async fn planned(team: &Team, id: &ConversationId) -> Result<Meeting> {
    let zone = "UTC".to_owned();
    let owner = PersonId::owner();
    Ok(team.core.plan_meeting(id.clone(), zone, owner).await?)
}

/// What is written of a meeting, with an agenda of its own.
fn edit(meeting: &Meeting, topics: &[(&str, Option<&AgentId>)]) -> MeetingEdit {
    MeetingEdit {
        bots: meeting
            .bots
            .iter()
            .map(|bot| bot.agent_id.clone())
            .collect(),
        topics: topics
            .iter()
            .map(|(title, owner)| TopicEdit {
                id: None,
                title: (*title).to_owned(),
                agent_id: owner.cloned(),
                minutes: 3,
            })
            .collect(),
        to_board: true,
        every: Every::Once,
        weekday: meeting.weekday,
        at: String::new(),
        turn_limit: None,
    }
}

/// Marks a meeting with these topics and returns it.
async fn marked(group: &Group, topics: &[(&str, Option<&AgentId>)]) -> Result<Meeting> {
    let meeting = planned(&group.team, &group.id).await?;
    let edit = edit(&meeting, topics);
    let owner = PersonId::owner();
    group
        .team
        .core
        .save_meeting(meeting.id, edit, owner)
        .await?;
    planned(&group.team, &group.id).await
}

/// A meeting marked with one topic, of Ivo.
async fn topic_of_ivo() -> Result<(Group, Meeting)> {
    let group = group().await?;
    let meeting = marked(&group, &[("echo café", Some(&group.ivo))]).await?;
    Ok((group, meeting))
}

async fn start(group: &Group, meeting: &Meeting) -> Result<()> {
    let owner = PersonId::owner();
    Ok(group
        .team
        .core
        .start_meeting(meeting.id.clone(), false, owner)
        .await?)
}

/// Waits until a meeting of the conversation is as wanted, and returns it.
async fn until_meeting(
    events: &mut Receiver<Event>,
    wanted: impl Fn(&Meeting) -> bool,
) -> Result<Meeting> {
    let told = events_until(
        events,
        |event| matches!(event, Event::Meetings { meetings, .. } if meetings.iter().any(&wanted)),
    )
    .await?;
    let found = match told.last() {
        Some(Event::Meetings { meetings, .. }) => meetings.iter().find(|one| wanted(one)),
        _ => None,
    };
    found.cloned().context("no such meeting")
}

async fn until_ended(events: &mut Receiver<Event>) -> Result<Meeting> {
    until_meeting(events, |meeting| meeting.state == MeetingState::Ended).await
}

/// Marks a meeting, holds it to its end and returns it.
async fn held(group: &mut Group, topics: &[(&str, Option<&AgentId>)]) -> Result<Meeting> {
    let meeting = marked(group, topics).await?;
    start(group, &meeting).await?;
    until_ended(&mut group.events).await
}

/// Checks who spoke in a meeting, in order.
async fn assert_spoke(group: &Group, meeting: &Meeting, order: &[&AgentId]) -> Result<()> {
    let messages = messages(&group.team, &group.id).await?;
    let first = meeting.first_message.clone().context("nothing was said")?;
    let spoke: Vec<AgentId> = messages
        .into_iter()
        .skip_while(|message| message.id != first)
        .filter_map(|message| message.agent_id)
        .collect();
    assert_eq!(spoke.iter().collect::<Vec<_>>(), order);
    Ok(())
}

#[tokio::test]
async fn a_written_meeting_goes_from_the_agenda_to_the_board() -> Result<()> {
    let mut group = group().await?;
    let (nina, ivo) = (group.nina.clone(), group.ivo.clone());

    let meeting = held(
        &mut group,
        &[(NOTES_A_TASK, Some(&ivo)), ("echo fim", None)],
    )
    .await?;

    // The owner of the topic, then the one who conducts, who also writes the record.
    assert_spoke(&group, &meeting, &[&ivo, &nina, &nina]).await?;
    assert_eq!(meeting.turns, 3);
    assert_eq!(meeting.summary.as_deref(), Some("ok"));
    assert!(
        meeting
            .topics
            .iter()
            .all(|topic| topic.state == TopicState::Done)
    );
    let task = meeting.points.first().context("nothing was noted")?;
    assert_eq!(
        (task.kind, task.text.as_str()),
        (PointKind::Task, "Pedir café")
    );
    assert_eq!(task.agent_id.as_ref(), Some(&ivo));

    // Confirmed twice, it is one item.
    for _ in 0..2 {
        let owner = PersonId::owner();
        let core = &group.team.core;
        core.confirm_meeting(meeting.id.clone(), owner).await?;
    }
    let owner = Some(PersonId::owner());
    let core = &group.team.core;
    let items = core.items(owner, ItemFilter::default(), 0).await?;
    let titles: Vec<&str> = items.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(titles, ["Pedir café"]);
    Ok(())
}

#[tokio::test]
async fn the_end_of_a_meeting_sets_an_automation_off() -> Result<()> {
    let mut group = group().await?;
    let (nina, ivo) = (group.nina.clone(), group.ivo.clone());
    let summed = plan("meeting_ended", vec![step(&nina, "echo resumo")]);
    save(&group.team, &summed).await?;

    held(&mut group, &[("echo café", Some(&ivo))]).await?;

    let run = done(&group.team, &mut group.events, &summed.id).await?;
    assert_eq!(last_text(&group.team, &run).await?, "resumo");
    Ok(())
}

#[tokio::test]
async fn a_task_of_a_guest_goes_to_the_board_under_their_name() -> Result<()> {
    let mut group = group().await?;
    let ivo = group.ivo.clone();
    invited(&group.team, &group.id).await?;

    let meeting = held(&mut group, &[(NOTES_FOR_THE_GUEST, Some(&ivo))]).await?;

    let task = meeting.points.first().context("nothing was noted")?;
    assert_eq!(task.person.as_deref(), Some("Bia"));
    assert_eq!(task.agent_id, None);
    let owner = PersonId::owner();
    let core = &group.team.core;
    core.confirm_meeting(meeting.id, owner.clone()).await?;
    let items = core.items(Some(owner), ItemFilter::default(), 0).await?;
    let titles: Vec<&str> = items.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(titles, ["Bia: Trazer o bolo"]);
    Ok(())
}

#[tokio::test]
async fn a_guest_taken_out_in_the_middle_of_a_meeting_has_nothing_and_it_ends() -> Result<()> {
    let mut group = group().await?;
    let ivo = group.ivo.clone();
    let guest = invited(&group.team, &group.id).await?;
    let meeting = marked(&group, &[("wait", Some(&ivo)), ("echo fim", None)]).await?;
    start(&group, &meeting).await?;
    let waits = |one: &Meeting| one.speaker.as_ref() == Some(&ivo);
    until_meeting(&mut group.events, waits).await?;

    group.team.core.remove_person(guest).await?;
    assert!(group.team.core.browser([4; 32]).await?.is_none());
    let owner = PersonId::owner();
    group.team.core.pass_meeting(meeting.id, owner).await?;
    let ended = until_ended(&mut group.events).await?;

    assert_eq!(ended.summary.as_deref(), Some("ok"));
    Ok(())
}

#[tokio::test]
async fn a_bot_that_fails_is_passed_over() -> Result<()> {
    let mut group = group().await?;
    let ivo = group.ivo.clone();

    let meeting = held(&mut group, &[("crash", Some(&ivo)), ("echo fim", None)]).await?;

    let failed = meeting.bots.iter().find(|bot| bot.agent_id == ivo);
    assert!(failed.context("Ivo is not in it")?.missed);
    assert_eq!(meeting.summary.as_deref(), Some("ok"));
    Ok(())
}

#[tokio::test]
async fn the_topic_of_a_retired_bot_goes_to_who_conducts() -> Result<()> {
    let (mut group, meeting) = topic_of_ivo().await?;
    let (nina, ivo) = (group.nina.clone(), group.ivo.clone());
    group.team.core.retire(ivo, None).await?;

    start(&group, &meeting).await?;
    let meeting = until_ended(&mut group.events).await?;

    assert_spoke(&group, &meeting, &[&nina, &nina]).await
}

#[tokio::test]
async fn a_bot_kept_from_who_begins_it_does_not_speak() -> Result<()> {
    let (mut group, meeting) = topic_of_ivo().await?;
    let nina = group.nina.clone();
    let bia = joined(&group.team, "Bia").await?;
    let core = &group.team.core;
    core.set_bot_users(
        group.ivo.clone(),
        PersonId::owner(),
        Audience::Mine,
        Vec::new(),
    )
    .await?;

    core.start_meeting(meeting.id, false, bia).await?;
    let meeting = until_ended(&mut group.events).await?;

    assert_spoke(&group, &meeting, &[&nina, &nina]).await
}

#[tokio::test]
async fn a_meeting_of_one_bot_ends_too() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "echo oi").await?;
    until_done(&mut events, &id, &nina).await?;
    let meeting = planned(&team, &id).await?;

    let owner = PersonId::owner();
    team.core.start_meeting(meeting.id, false, owner).await?;
    let meeting = until_ended(&mut events).await?;

    let said = messages(&team, &id).await?;
    let authors = said.iter().filter_map(|message| message.agent_id.as_ref());
    assert!(meeting.turns > 0 && authors.into_iter().all(|agent| *agent == nina));
    Ok(())
}

#[tokio::test]
async fn a_restart_goes_on_at_the_same_topic() -> Result<()> {
    let group = group().await?;
    let ivo = group.ivo.clone();
    let meeting = marked(&group, &[("echo um", None), ("wait", Some(&ivo))]).await?;
    start(&group, &meeting).await?;
    let mut events = group.events;
    let waits = |one: &Meeting| one.speaker.as_ref() == Some(&ivo) && one.turns == 2;
    until_meeting(&mut events, waits).await?;

    let team = group.team.restart().await?;

    let opened = open(&team, &group.id).await?;
    let going = opened.meetings.first().context("no meeting")?;
    assert_eq!(going.state, MeetingState::Going);
    let states: Vec<_> = going.topics.iter().map(|topic| topic.state).collect();
    assert_eq!(states, [TopicState::Done, TopicState::Now]);
    assert_eq!(going.speaker.as_ref(), Some(&ivo));

    // Passed on, it gets to its record.
    let mut events = team.core.watch();
    let owner = PersonId::owner();
    team.core.pass_meeting(meeting.id, owner).await?;
    let ended = until_ended(&mut events).await?;
    assert_eq!(ended.summary.as_deref(), Some("ok"));
    Ok(())
}

#[tokio::test]
async fn the_agenda_changes_while_it_goes_on() -> Result<()> {
    let mut group = group().await?;
    let (nina, ivo) = (group.nina.clone(), group.ivo.clone());
    let meeting = marked(&group, &[("wait", Some(&nina)), ("echo some", Some(&ivo))]).await?;
    start(&group, &meeting).await?;
    let now = until_meeting(&mut group.events, |one| one.speaker.is_some()).await?;

    let mut changed = edit(&now, &[("echo novo", None)]);
    let first = now.topics.first().context("no topic")?;
    let kept = TopicEdit {
        id: Some(first.id),
        title: first.title.clone(),
        agent_id: first.agent_id.clone(),
        minutes: 3,
    };
    changed.topics.insert(0, kept);
    let owner = PersonId::owner();
    let core = &group.team.core;
    core.save_meeting(meeting.id.clone(), changed, owner.clone())
        .await?;
    core.pass_meeting(meeting.id, owner).await?;
    let meeting = until_ended(&mut group.events).await?;

    let titles: Vec<&str> = meeting
        .topics
        .iter()
        .map(|one| one.title.as_str())
        .collect();
    assert_eq!(titles, ["wait", "echo novo"]);
    // What was stopped said nothing, so only the new topic and the record are there.
    assert_spoke(&group, &meeting, &[&nina, &nina]).await
}

#[tokio::test]
async fn whoever_the_person_names_speaks_next() -> Result<()> {
    let mut group = group().await?;
    let (nina, ivo) = (group.nina.clone(), group.ivo.clone());
    let meeting = marked(&group, &[("nap 700", Some(&nina))]).await?;
    start(&group, &meeting).await?;
    until_meeting(&mut group.events, |one| one.speaker.is_some()).await?;

    group.team.send(&group.id, "Ivo, e você?").await?;
    let meeting = until_ended(&mut group.events).await?;

    assert_spoke(&group, &meeting, &[&nina, &ivo, &nina]).await
}

/// When the clock begins the only meeting there is.
async fn hour(group: &Group) -> Result<i64> {
    let project = group.team.project_id.clone();
    let owner = Some(PersonId::owner());
    let routines = group.team.core.routines(project, owner).await?;
    let next = routines.first().and_then(|one| one.next);
    next.context("no hour")
}

/// Marks a meeting of every week with one topic, and returns it with the hour of the first.
async fn weekly(group: &Group, topic: &str) -> Result<(Meeting, i64)> {
    let meeting = planned(&group.team, &group.id).await?;
    let mut weekly = edit(&meeting, &[(topic, None)]);
    weekly.every = Every::Week;
    weekly.at = "09:00".to_owned();
    let owner = PersonId::owner();
    let core = &group.team.core;
    core.save_meeting(meeting.id.clone(), weekly, owner).await?;
    Ok((meeting, hour(group).await?))
}

#[tokio::test]
async fn an_hour_missed_with_the_program_off_waits_for_the_next() -> Result<()> {
    let group = group().await?;
    let (meeting, next) = weekly(&group, "echo um").await?;
    let day = 24 * 60 * 60 * 1000;

    group.team.core.run_due_routines(next + 2 * day).await?;

    let marked = planned(&group.team, &group.id).await?;
    assert_eq!(
        (marked.id, marked.state),
        (meeting.id, MeetingState::Planned)
    );
    assert_eq!(hour(&group).await?, next + 7 * day);
    Ok(())
}

#[tokio::test]
async fn a_limit_of_spending_ends_it_with_what_there_was() -> Result<()> {
    let group = group().await?;
    let ivo = group.ivo.clone();
    let topics = [(NOTES_A_TASK, Some(&ivo)), ("wait", Some(&ivo))];
    let meeting = marked(&group, &topics).await?;
    start(&group, &meeting).await?;
    let mut events = group.events;
    until_meeting(&mut events, |one| one.turns == 2).await?;

    let core = &group.team.core;
    core.set_limit(Some(0.000_1)).await?;
    // A turn still in line is stopped by the limit itself; one already running, only by passing
    // it on, which then finds the meeting going on.
    core.pass_meeting(meeting.id, PersonId::owner()).await.ok();
    let ended = until_ended(&mut events).await?;

    let noted: Vec<_> = ended.points.iter().map(|point| &point.text).collect();
    assert_eq!(noted, ["Pedir café"]);
    assert_eq!(ended.summary, None);
    Ok(())
}

#[tokio::test]
async fn the_hour_begins_it_without_the_person() -> Result<()> {
    let mut group = group().await?;
    let (_, next) = weekly(&group, ASKS_THE_PERSON).await?;

    group.team.core.run_due_routines(next).await?;
    let ended = until_ended(&mut group.events).await?;

    assert!(ended.alone);
    let open: Vec<_> = ended.points.iter().map(|point| point.kind).collect();
    assert_eq!(open, [PointKind::Open]);
    // The one after it is marked, for the week after.
    let marked = planned(&group.team, &group.id).await?;
    assert_ne!(marked.id, ended.id);
    assert_eq!(marked.every, Every::Week);
    assert!(marked.topics.iter().any(|topic| topic.recap));
    Ok(())
}
