//! The core from end to end: a real database, and the fake command line tool.

#[path = "core/accounts.rs"]
mod accounts;
#[path = "core/adjusting.rs"]
mod adjusting;
#[path = "core/agenda.rs"]
mod agenda;
#[path = "core/ai.rs"]
mod ai;
#[path = "core/alarms.rs"]
mod alarms;
#[path = "core/all_paused.rs"]
mod all_paused;
#[path = "core/apart_answers.rs"]
mod apart_answers;
#[path = "core/assistant.rs"]
mod assistant;
#[path = "core/automations.rs"]
mod automations;
#[path = "core/calendar.rs"]
mod calendar;
#[path = "core/calls.rs"]
mod calls;
#[path = "core/care.rs"]
mod care;
#[path = "core/certificates.rs"]
mod certificates;
#[path = "core/chat_bots.rs"]
mod chat_bots;
#[path = "core/cheaper.rs"]
mod cheaper;
#[path = "core/clashes.rs"]
mod clashes;
#[path = "core/codes.rs"]
mod codes;
#[path = "core/connectors.rs"]
mod connectors;
#[path = "core/contexts.rs"]
mod contexts;
#[path = "core/conversation_more.rs"]
mod conversation_more;
#[path = "core/conversations.rs"]
mod conversations;
#[path = "core/conversing.rs"]
mod conversing;
#[path = "core/cost.rs"]
mod cost;
#[path = "core/covered.rs"]
mod covered;
#[path = "core/documents.rs"]
mod documents;
#[path = "core/entering.rs"]
mod entering;
#[path = "core/entry.rs"]
mod entry;
#[path = "core/events.rs"]
mod events;
#[path = "core/firm.rs"]
mod firm;
#[path = "core/flows.rs"]
mod flows;
#[path = "core/guests.rs"]
mod guests;
#[path = "core/house.rs"]
mod house;
#[path = "core/in_day.rs"]
mod in_day;
#[path = "core/included.rs"]
mod included;
#[path = "core/items.rs"]
mod items;
#[path = "core/keyed.rs"]
mod keyed;
#[path = "core/known.rs"]
mod known;
#[path = "core/limits.rs"]
mod limits;
#[path = "core/line.rs"]
mod line;
#[path = "core/linking.rs"]
mod linking;
#[path = "core/long.rs"]
mod long;
#[path = "core/mail.rs"]
mod mail;
#[path = "core/meetings.rs"]
mod meetings;
#[path = "core/memory.rs"]
mod memory;
#[path = "core/mending.rs"]
mod mending;
#[path = "core/models.rs"]
mod models;
#[path = "core/notes.rs"]
mod notes;
#[path = "core/noticing.rs"]
mod noticing;
#[path = "core/numbers.rs"]
mod numbers;
#[path = "core/oauth.rs"]
mod oauth;
#[path = "core/offering.rs"]
mod offering;
#[path = "core/parked.rs"]
mod parked;
#[path = "core/paths.rs"]
mod paths;
#[path = "core/paying.rs"]
mod paying;
#[path = "core/permissions.rs"]
mod permissions;
#[path = "core/phone_notices.rs"]
mod phone_notices;
#[path = "core/pictures.rs"]
mod pictures;
#[path = "core/prepared.rs"]
mod prepared;
#[path = "core/programs.rs"]
mod programs;
#[path = "core/proof.rs"]
mod proof;
#[path = "core/recall.rs"]
mod recall;
#[path = "core/recipes.rs"]
mod recipes;
#[path = "core/registered.rs"]
mod registered;
#[path = "core/requests.rs"]
mod requests;
#[path = "core/routines.rs"]
mod routines;
#[path = "core/routines_more.rs"]
mod routines_more;
#[path = "core/server_cards.rs"]
mod server_cards;
#[path = "core/service_offers.rs"]
mod service_offers;
#[path = "core/sharing.rs"]
mod sharing;
#[path = "core/shelf.rs"]
mod shelf;
#[path = "core/skills.rs"]
mod skills;
#[path = "core/sources.rs"]
mod sources;
#[path = "core/steering.rs"]
mod steering;
#[path = "core/store_skills.rs"]
mod store_skills;
#[path = "core/subject.rs"]
mod subject;
#[path = "core/team.rs"]
mod team;
#[path = "core/teams.rs"]
mod teams;
#[path = "core/tidy.rs"]
mod tidy;
#[path = "core/together.rs"]
mod together;
#[path = "core/trust.rs"]
mod trust;
#[path = "core/under_load.rs"]
mod under_load;
#[path = "core/video.rs"]
mod video;
#[path = "core/waits.rs"]
mod waits;
#[path = "core/watches.rs"]
mod watches;
#[path = "core/who_waits.rs"]
mod who_waits;

use std::{
    fs,
    path::{Path, PathBuf},
};

use anarchy_core::{ActivityState, CoreError, Event, OpenConversation, Settings};
use anarchy_store::{
    AgentId, Approval, Autonomy, ConversationId, Engine, FailureKind, Message, MessageId, PersonId,
    Role, StoreError,
};
use anyhow::{Context, Result, bail};
use axum::Router;
use engine_lab::{
    FOR_EVER, LOST_SESSIONS, RECORD_STARTS, Serving, Team, events_until, forward_from, request,
};
use tokio::{process::Child, sync::broadcast::Receiver};

const ENGINES: [Engine; 2] = [Engine::Claude, Engine::Codex];

fn fake() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_fake-cli"))
}

/// A team with one agent, ready to be asked.
async fn team_of_one(engine: Engine, turns_at_once: usize) -> Result<(Team, AgentId)> {
    let team = Team::start(fake(), turns_at_once).await?;
    let nina = team.agent("Nina", engine).await?;
    Ok((team, nina))
}

/// A team whose Nina goes ahead on her own, with a browser.
async fn browsing_team(adjust: impl FnOnce(&mut Settings)) -> Result<(Team, AgentId)> {
    let chrome = anarchy_browser::find(None).context("this test needs Chrome")?;
    let team = Team::start_with(fake(), 4, |settings| {
        settings.browsing.program = Some(chrome);
        adjust(settings);
    })
    .await?;
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.autonomy = Autonomy::Act;
            profile.tools.browser = true;
        })
        .await?;
    Ok((team, nina))
}

/// A site of ours that a browser of the team reaches, as an app of its project is reached.
async fn served(team: &Team, router: Router) -> Result<(Serving, Child, String)> {
    let serving = Serving::start(router).await?;
    let port = serving.origin.rsplit_once(':').context("no port")?.1;
    let (front, url) = forward_from(&team.folder(), port).await?;
    let address = url.trim_end_matches('/').replace("127.0.0.1", "localhost");
    Ok((serving, front, address))
}

async fn team_of_two(turns_at_once: usize) -> Result<(Team, AgentId, AgentId)> {
    let (team, nina) = team_of_one(Engine::Claude, turns_at_once).await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    Ok((team, nina, ivo))
}

async fn open(team: &Team, id: &ConversationId) -> Result<OpenConversation> {
    Ok(team.core.open(id.clone(), 50).await?)
}

async fn messages(team: &Team, id: &ConversationId) -> Result<Vec<Message>> {
    Ok(open(team, id).await?.latest.messages)
}

async fn last_text(team: &Team, id: &ConversationId) -> Result<String> {
    let last = messages(team, id).await?.pop();
    Ok(last.map(|message| message.text).unwrap_or_default())
}

fn state_in<'a>(
    event: &'a Event,
    conversation: &ConversationId,
    agent: &AgentId,
) -> Option<&'a ActivityState> {
    match event {
        Event::Activities {
            conversation_id,
            activities,
            ..
        } if conversation_id == conversation => activities
            .iter()
            .find(|one| one.agent_id == *agent)
            .map(|one| &one.state),
        _ => None,
    }
}

/// A conversation of the owner that keeps nothing, once Nina answered what began it.
async fn unkept(team: &Team, agent: &AgentId, text: &str) -> Result<ConversationId> {
    let id = ConversationId::random();
    let mut events = team.core.watch();
    team.core
        .create_unkept_conversation(
            id.clone(),
            team.project_id.clone(),
            vec![agent.clone()],
            request(text),
            PersonId::owner(),
        )
        .await?;
    until_done(&mut events, &id, agent).await?;
    Ok(id)
}

/// Another person of the server, a member.
async fn joined(team: &Team, name: &str) -> Result<PersonId> {
    // Each name its own invitation and browser, so that two people may join one server.
    let seed = name.bytes().next().context("no name")?;
    let (invited, browser) = ([seed; 32], [seed + 1; 32]);
    team.core.invite(name, Role::Member, None, invited).await?;
    let entered = team
        .core
        .accept_invitation(invited, name, browser, "browser".to_owned())
        .await?;
    assert!(entered);
    let names = team.core.person_names();
    let person = names.iter().find(|one| one.name == name);
    Ok(person.context("nobody joined")?.id.clone())
}

/// A conversation `person` begins with the agent, and what is told of it from the start.
async fn begun_by(
    team: &Team,
    agent: &AgentId,
    person: &PersonId,
    text: &str,
) -> Result<(Receiver<Event>, ConversationId)> {
    let events = team.core.watch();
    let id = ConversationId::random();
    let mut asked = request(text);
    asked.by = Some(person.clone());
    let project = team.project_id.clone();
    team.core
        .create_conversation(id.clone(), project, vec![agent.clone()], asked)
        .await?;
    Ok((events, id))
}

/// Waits until the agent is told to be in a state, and returns it.
async fn until_state(
    events: &mut Receiver<Event>,
    conversation: &ConversationId,
    agent: &AgentId,
    wanted: impl Fn(&ActivityState) -> bool,
) -> Result<ActivityState> {
    let told = events_until(events, |event| {
        state_in(event, conversation, agent).is_some_and(&wanted)
    })
    .await?;
    let state = told
        .last()
        .and_then(|event| state_in(event, conversation, agent));
    Ok(state.cloned().unwrap_or(ActivityState::Stopped))
}

/// The next request that waits for the person, whatever ends before it.
async fn asked_of_person(events: &mut Receiver<Event>) -> Result<Approval> {
    let told = events_until(
        events,
        |event| matches!(event, Event::Approval { approval, .. } if approval.answer.is_none()),
    )
    .await?;
    match told.last() {
        Some(Event::Approval { approval, .. }) => Ok(approval.clone()),
        _ => bail!("no request"),
    }
}

/// The next request that waits for the person, or `None` once the answer ends.
async fn next_request(events: &mut Receiver<Event>) -> Result<Option<Approval>> {
    let told = events_until(events, |event| {
        matches!(event, Event::Closed { .. })
            || matches!(event, Event::Approval { approval, .. } if approval.answer.is_none())
    })
    .await?;
    Ok(match told.last() {
        Some(Event::Approval { approval, .. }) => Some(approval.clone()),
        _ => None,
    })
}

async fn until_done(
    events: &mut Receiver<Event>,
    conversation: &ConversationId,
    agent: &AgentId,
) -> Result<()> {
    let done = |state: &ActivityState| matches!(state, ActivityState::Done { .. });
    until_state(events, conversation, agent, done).await?;
    Ok(())
}

async fn until_stopped(
    events: &mut Receiver<Event>,
    conversation: &ConversationId,
    agent: &AgentId,
) -> Result<()> {
    let stopped = |state: &ActivityState| *state == ActivityState::Stopped;
    until_state(events, conversation, agent, stopped).await?;
    Ok(())
}

/// Takes the agent up again, and waits for it to be in a state. What was told before is not
/// looked at again.
async fn resumed_until(
    team: &Team,
    conversation: &ConversationId,
    agent: &AgentId,
    wanted: impl Fn(&ActivityState) -> bool,
) -> Result<ActivityState> {
    let mut events = team.core.watch();
    team.core
        .resume(conversation.clone(), agent.clone())
        .await?;
    until_state(&mut events, conversation, agent, wanted).await
}

async fn resumed_until_done(
    team: &Team,
    conversation: &ConversationId,
    agent: &AgentId,
) -> Result<()> {
    let done = |state: &ActivityState| matches!(state, ActivityState::Done { .. });
    resumed_until(team, conversation, agent, done).await?;
    Ok(())
}

async fn until_text(events: &mut Receiver<Event>, conversation: &ConversationId) -> Result<()> {
    events_until(events, |event| {
        matches!(event, Event::Text { conversation_id, .. } if conversation_id == conversation)
    })
    .await?;
    Ok(())
}

/// Waits for an agent to begin an answer.
async fn until_answering(events: &mut Receiver<Event>, agent: &AgentId) -> Result<()> {
    events_until(events, |event| {
        matches!(event, Event::Message { message, .. } if message.agent_id.as_ref() == Some(agent))
    })
    .await?;
    Ok(())
}

/// Starts a conversation where the agent talks until stopped, and waits until it does.
async fn busy(team: &Team, agent: &AgentId) -> Result<(Receiver<Event>, ConversationId)> {
    let mut events = team.core.watch();
    let id = team.converse(&[agent], "slow").await?;
    until_text(&mut events, &id).await?;
    Ok((events, id))
}

async fn stop(
    team: &Team,
    events: &mut Receiver<Event>,
    id: &ConversationId,
    agent: &AgentId,
) -> Result<()> {
    team.core.stop(id.clone(), agent.clone()).await?;
    until_stopped(events, id, agent).await
}

/// The only agent that was answering was cut by the server going down.
fn assert_cut(opened: &OpenConversation) {
    let states: Vec<_> = opened.activities.iter().map(|one| &one.state).collect();
    assert!(
        matches!(&states[..], [ActivityState::Failed(failure)]
            if failure.kind == FailureKind::ServerStopped),
        "{states:?}"
    );
}

/// What was written before an answer was cut short is kept, and closed.
fn assert_kept(messages: &[Message]) {
    let last = messages.last();
    assert!(last.is_some_and(|message| message.text.starts_with('.') && !message.open));
}

/// Nina at work in a conversation, and Ivo called into it, so that he waits for her.
async fn ivo_behind_nina() -> Result<(Team, AgentId, AgentId, Receiver<Event>, ConversationId)> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let (events, id) = busy(&team, &nina).await?;
    team.send(&id, "@Ivo veja").await?;
    Ok((team, nina, ivo, events, id))
}

/// A team with room for one turn only: the second conversation waits for the first.
struct OneAtATime {
    team: Team,
    nina: AgentId,
    events: Receiver<Event>,
    first: ConversationId,
    second: ConversationId,
}

async fn one_at_a_time(second: &str) -> Result<OneAtATime> {
    let (team, nina) = team_of_one(Engine::Claude, 1).await?;
    let (events, first) = busy(&team, &nina).await?;
    let second = team.converse(&[&nina], second).await?;
    Ok(OneAtATime {
        team,
        nina,
        events,
        first,
        second,
    })
}

async fn ask(team: &Team, id: &ConversationId, agent: &AgentId, text: &str) -> Result<String> {
    let mut events = team.core.watch();
    team.send(id, text).await?;
    answered_anew(&mut events, id, agent).await?;
    last_text(team, id).await
}

/// Waits for the next answer of the agent. The end of the answer before may be told only now:
/// what is waited for begins first.
async fn answered_anew(
    events: &mut Receiver<Event>,
    id: &ConversationId,
    agent: &AgentId,
) -> Result<()> {
    let begun = |state: &ActivityState| !matches!(state, ActivityState::Done { .. });
    until_state(events, id, agent, begun).await?;
    until_done(events, id, agent).await
}

async fn converse_and_wait(team: &Team, agent: &AgentId, text: &str) -> Result<ConversationId> {
    let mut events = team.core.watch();
    let id = team.converse(&[agent], text).await?;
    until_done(&mut events, &id, agent).await?;
    Ok(id)
}

async fn send_and_wait(
    team: &Team,
    conversation: &ConversationId,
    agent: &AgentId,
    text: &str,
) -> Result<()> {
    let mut events = team.core.watch();
    team.send(conversation, text).await?;
    until_done(&mut events, conversation, agent).await
}

/// A team whose tool writes down every process it starts, after Nina has answered once.
async fn recording_starts() -> Result<(Team, PathBuf, AgentId, AgentId, ConversationId)> {
    let team = Team::start(fake(), 4).await?;
    let record = team.folder().join(RECORD_STARTS);
    fs::write(&record, "")?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    Ok((team, record, nina, ivo, id))
}

#[tokio::test]
async fn a_message_is_told_and_answered_piece_by_piece() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo olá").await?;
    let mut events = team.core.watch();

    team.send(&id, "echo uma frase inteira").await?;

    let mut told = events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;
    told.retain(|event| !matches!(event, Event::Workspace | Event::Activities { .. }));
    let [
        Event::Message { message: asked, .. },
        Event::Message {
            message: answer, ..
        },
        pieces @ ..,
        Event::Closed { message_id, .. },
    ] = &told[..]
    else {
        bail!("{told:?}");
    };
    assert_eq!(asked.agent_id, None);
    assert_eq!(asked.text, "echo uma frase inteira");
    assert_eq!(answer.agent_id.as_ref(), Some(&nina));
    assert!(answer.open && answer.text.is_empty());
    assert_eq!(*message_id, answer.id);
    let mut text = String::new();
    for piece in pieces {
        let Event::Text {
            message_id,
            text: piece,
            ..
        } = piece
        else {
            bail!("{piece:?} in the middle of an answer");
        };
        assert_eq!(*message_id, answer.id);
        text.push_str(piece);
    }
    assert_eq!(text, "uma frase inteira");
    let kept = messages(&team, &id).await?.pop();
    assert_eq!(
        kept.map(|message| (message.text, message.open)),
        Some((text, false))
    );
    Ok(())
}

#[tokio::test]
async fn a_mention_brings_another_agent_who_waits_in_line() -> Result<()> {
    let (team, nina, ivo, mut events, id) = ivo_behind_nina().await?;

    let joined = events_until(&mut events, |event| matches!(event, Event::Team { .. })).await?;
    assert_eq!(
        joined.last(),
        Some(&Event::Team {
            conversation_id: id.clone(),
            agent_ids: vec![nina.clone(), ivo.clone()],
        })
    );
    let waiting = until_state(&mut events, &id, &ivo, |_| true).await?;
    assert_eq!(
        waiting,
        ActivityState::Queued {
            position: 2,
            after: Some(nina.clone())
        }
    );

    team.core.stop(id.clone(), nina.clone()).await?;
    until_done(&mut events, &id, &ivo).await?;
    // Without the `@`, which reaches the tool set apart from the name.
    assert!(last_text(&team, &id).await?.contains("Ivo veja"));

    // Without a mention, whoever was asked last answers.
    let mut events = team.core.watch();
    team.send(&id, "echo e agora").await?;
    until_answering(&mut events, &ivo).await?;
    Ok(())
}

#[tokio::test]
async fn conversations_answer_at_the_same_time() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let (mut events, first) = busy(&team, &nina).await?;

    let second = team.converse(&[&nina], "slow").await?;
    until_text(&mut events, &second).await?;
    until_text(&mut events, &first).await?;

    for id in [first, second] {
        stop(&team, &mut events, &id, &nina).await?;
    }
    Ok(())
}

#[tokio::test]
async fn the_limit_of_turns_makes_conversations_wait() -> Result<()> {
    let OneAtATime {
        team,
        nina,
        mut events,
        first,
        second,
    } = one_at_a_time("echo depois").await?;
    let waiting = open(&team, &second).await?;

    assert_eq!(waiting.latest.messages.len(), 1);
    let states: Vec<_> = waiting.activities.iter().map(|one| &one.state).collect();
    assert_eq!(
        states,
        [&ActivityState::Queued {
            position: 1,
            after: None
        }]
    );
    team.core.stop(first, nina.clone()).await?;
    until_done(&mut events, &second, &nina).await?;
    assert_eq!(last_text(&team, &second).await?, "depois");
    Ok(())
}

#[tokio::test]
async fn stopping_keeps_what_was_written_and_resuming_goes_on() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let (mut events, id) = busy(&team, &nina).await?;

    stop(&team, &mut events, &id, &nina).await?;

    assert_kept(&messages(&team, &id).await?);

    resumed_until_done(&team, &id, &nina).await?;
    assert_eq!(last_text(&team, &id).await?, "ok");
    Ok(())
}

#[tokio::test]
async fn stopping_takes_an_agent_out_of_the_line() -> Result<()> {
    let OneAtATime {
        team,
        nina,
        mut events,
        first,
        second,
    } = one_at_a_time("echo nunca").await?;

    stop(&team, &mut events, &second, &nina).await?;
    stop(&team, &mut events, &first, &nina).await?;

    // The one stopped is older, so it would have run before this one.
    converse_and_wait(&team, &nina, "echo depois").await?;
    assert_eq!(messages(&team, &second).await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_stop_right_after_the_start_is_not_lost() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    // Stops that race the claim of the turn, and ones that race its registration.
    for round in 0..20 {
        let mut events = team.core.watch();
        let id = team.converse(&[&nina], "slow").await?;
        if round % 2 == 0 {
            until_answering(&mut events, &nina).await?;
        }

        stop(&team, &mut events, &id, &nina).await?;
    }
    Ok(())
}

#[tokio::test]
async fn the_next_turns_continue_the_session() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let id = converse_and_wait(&team, &nina, "session").await?;
        let first = last_text(&team, &id).await?;

        assert_eq!(ask(&team, &id, &nina, "session").await?, first);
        let team = team.restart().await?;
        let resumed = ask(&team, &id, &nina, "session").await?;

        // Codex names the thread it continues; Claude Code is now told to resume it.
        assert_eq!(
            resumed,
            first.replace("--session-id", "--resume"),
            "{engine:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_lost_session_is_recovered_with_the_whole_story() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let id = converse_and_wait(&team, &nina, "echo primeiro").await?;
        // A process that stayed alive would still hold its session.
        let team = team.restart().await?;
        fs::write(team.folder().join(LOST_SESSIONS), "")?;

        let answer = ask(&team, &id, &nina, "echo segundo").await?;

        for told in ["echo primeiro", "from=\"Nina\">\nprimeiro", "echo segundo"] {
            assert!(answer.contains(told), "{engine:?}: {answer}");
        }
        assert_eq!(messages(&team, &id).await?.len(), 4);
    }
    Ok(())
}

#[tokio::test]
async fn two_messages_with_nothing_between_them_come_apart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Codex, 4).await?;
    let id = converse_and_wait(&team, &nina, "twice").await?;
    assert_eq!(last_text(&team, &id).await?, "Primeira.\n\nSegunda.");
    Ok(())
}

async fn failure_of(team: &Team, agent: &AgentId, text: &str) -> Result<(FailureKind, String)> {
    let mut events = team.core.watch();
    let id = team.converse(&[agent], text).await?;
    let failed = |state: &ActivityState| matches!(state, ActivityState::Failed(_));
    let ActivityState::Failed(failure) = until_state(&mut events, &id, agent, failed).await? else {
        bail!("the turn did not fail");
    };
    assert_eq!(
        messages(team, &id).await?.len(),
        1,
        "an empty answer stayed"
    );
    Ok((failure.kind, failure.message))
}

#[tokio::test]
async fn a_failure_of_the_tool_is_told() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let (kind, _) = failure_of(&team, &nina, "signed-out").await?;
        assert_eq!(kind, FailureKind::SignedOut, "{engine:?}");

        let team = Team::start(Path::new("/does/not/exist"), 4).await?;
        let nina = team.agent("Nina", engine).await?;
        let (kind, message) = failure_of(&team, &nina, "echo oi").await?;
        assert_eq!(kind, FailureKind::Other, "{engine:?}");
        assert!(message.contains("/does/not/exist"), "{message}");
    }
    Ok(())
}

#[tokio::test]
async fn an_answer_cut_by_a_shutdown_again_and_again_is_left_for_the_person() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], FOR_EVER).await?;
    until_text(&mut events, &id).await?;

    // Twice it goes on by itself. Cut before its first word, it would not count as having gone on.
    let mut team = team;
    for _ in 0..2 {
        team = restart_at_work(team, &id, &nina).await?;
        until_text(&mut team.core.watch(), &id).await?;
    }
    let (team, opened) = restart_cut(team, &id).await?;

    assert_kept(&opened.latest.messages);
    resumed_until_done(&team, &id, &nina).await?;
    Ok(())
}

/// Starts the team again, after which the answer is left as cut by the server.
async fn restart_cut(team: Team, id: &ConversationId) -> Result<(Team, OpenConversation)> {
    let team = team.restart().await?;
    let opened = open(&team, id).await?;
    assert_cut(&opened);
    Ok((team, opened))
}

/// Starts the team again and waits until the agent is at work.
async fn restart_at_work(team: Team, id: &ConversationId, nina: &AgentId) -> Result<Team> {
    let team = team.restart().await?;
    let mut events = team.core.watch();
    let is_working = |state: &ActivityState| matches!(state, ActivityState::Working { .. });
    let opened = open(&team, id).await?;
    if !opened.activities.iter().any(|one| is_working(&one.state)) {
        until_state(&mut events, id, nina, is_working).await?;
    }
    Ok(team)
}

#[tokio::test]
async fn a_turn_that_said_nothing_runs_again_but_not_forever() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "wait").await?;
    until_answering(&mut events, &nina).await?;

    let team = restart_at_work(team, &id, &nina).await?;
    let (_team, opened) = restart_cut(team, &id).await?;

    assert_eq!(opened.latest.messages.len(), 1);
    Ok(())
}

#[tokio::test]
async fn what_arrives_twice_is_done_once() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = ConversationId::random();
    let first = request("echo oi");
    for _ in 0..2 {
        let agents = vec![nina.clone()];
        let project = team.project_id.clone();
        team.core
            .create_conversation(id.clone(), project, agents, first.clone())
            .await?;
    }
    until_done(&mut events, &id, &nina).await?;
    assert_eq!(messages(&team, &id).await?.len(), 2);

    let second = request("echo tchau");
    for _ in 0..2 {
        team.core.send(id.clone(), second.clone()).await?;
    }
    until_done(&mut events, &id, &nina).await?;

    let opened = open(&team, &id).await?;
    assert_eq!(opened.latest.messages.len(), 4);
    assert_eq!(opened.activities, []);
    Ok(())
}

#[tokio::test]
async fn removing_an_agent_stops_it_and_frees_the_line() -> Result<()> {
    let (team, nina, ivo, mut events, id) = ivo_behind_nina().await?;

    team.core
        .remove_agent(nina.clone(), PersonId::owner())
        .await?;

    until_done(&mut events, &id, &ivo).await?;
    let opened = open(&team, &id).await?;
    assert_eq!(opened.conversation.agent_ids, [ivo]);
    assert_eq!(opened.latest.messages.len(), 4, "what it wrote stays");
    let agents = team.core.agents().await?;
    assert!(agents.iter().any(|agent| agent.id == nina && agent.removed));
    Ok(())
}

#[tokio::test]
async fn removing_an_agent_that_waits_tells_the_conversation() -> Result<()> {
    let (team, nina, ivo) = team_of_two(1).await?;
    let (mut events, _) = busy(&team, &nina).await?;
    let second = team.converse(&[&ivo], "echo nunca").await?;

    team.core.remove_agent(ivo, PersonId::owner()).await?;

    events_until(&mut events, |event| {
        matches!(event, Event::Activities { conversation_id, activities, .. }
            if *conversation_id == second && activities.is_empty())
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn refuses_what_does_not_make_sense() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let project = team.project_id.clone();
    let invalid = |result: Result<(), CoreError>| matches!(result, Err(CoreError::Invalid(_)));
    let converse = |agents: Vec<AgentId>, text: &str| {
        let id = ConversationId::random();
        let request = request(text);
        team.core
            .create_conversation(id, project.clone(), agents, request)
    };

    assert!(invalid(converse(vec![nina.clone()], "  \n").await));
    assert!(invalid(converse(Vec::new(), "ninguém").await));
    assert!(invalid(converse(vec![AgentId::random()], "ninguém").await));

    for folder in ["relativa", "/does/not/exist"] {
        let added = team.core.add_project(folder).await;
        assert!(matches!(added, Err(CoreError::Folder)), "{folder}");
    }
    let folder = team.folder().display().to_string();
    let added = team.core.add_project(&folder).await;
    assert!(matches!(added, Err(CoreError::Store(StoreError::Taken))));

    let twin = team.agent("NINA", Engine::Codex).await;
    assert!(twin.is_err_and(|error| matches!(
        error.downcast_ref(),
        Some(CoreError::Store(StoreError::Taken))
    )));

    let missing = team
        .core
        .send(ConversationId::random(), request("oi"))
        .await;
    assert!(matches!(
        missing,
        Err(CoreError::Store(StoreError::NotFound(_)))
    ));
    let unknown = team.core.open(ConversationId::random(), 15).await;
    assert!(unknown.is_err());
    let older = team
        .core
        .older(ConversationId::random(), MessageId::random(), None, 15)
        .await?;
    assert_eq!(older.messages, []);

    team.core
        .remove_agent(nina.clone(), PersonId::owner())
        .await?;
    let again = team.core.remove_agent(nina, PersonId::owner()).await;
    assert!(matches!(
        again,
        Err(CoreError::Store(StoreError::NotFound(_)))
    ));
    Ok(())
}
