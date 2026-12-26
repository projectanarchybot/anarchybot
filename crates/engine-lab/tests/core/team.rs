//! Agents that ask one another, and the coordinator that proposes a team.

use std::{fs, time::Duration};

use anarchy_core::{ActivityState, CoreError, Event};
use anarchy_store::{
    AgentId, Answer, Autonomy, ConversationId, Engine, FailureKind, Message, PersonId, Profile,
    StepKind, Teamwork, TurnState,
};
use anyhow::{Context, Result};
use engine_lab::{TRIES_MORE, Team, events_until};
use serde_json::{Value, json};
use tokio::sync::broadcast::Receiver;

use super::{
    ENGINES, converse_and_wait, fake, messages, next_request, open, permissions::verdicts,
    until_answering, until_done, until_state, until_stopped, until_text,
};

/// The prompt that makes the fake tool ask `name` to do `task`.
pub(super) fn asking(name: &str, task: &str) -> String {
    format!("tool ask_teammate {}", json!({"name": name, "task": task}))
}

fn delegates(profile: &mut Profile) {
    profile.team.delegates = true;
}

/// Nina, who asks, and Ivo, who asks too.
pub(super) async fn pair(engine: Engine, at_once: usize) -> Result<(Team, AgentId, AgentId)> {
    let team = Team::start(fake(), at_once).await?;
    let nina = team.agent_with("Nina", engine, delegates).await?;
    let ivo = team.agent_with("Ivo", engine, delegates).await?;
    Ok((team, nina, ivo))
}

/// Everything an agent wrote in a conversation.
fn said(messages: &[Message], agent: &AgentId) -> String {
    let own = messages
        .iter()
        .filter(|message| message.agent_id.as_ref() == Some(agent));
    own.map(|message| message.text.as_str()).collect()
}

async fn wrote(team: &Team, id: &ConversationId, agent: &AgentId) -> Result<String> {
    Ok(said(&messages(team, id).await?, agent))
}

#[tokio::test]
async fn the_answer_of_a_teammate_comes_back_in_the_same_conversation() -> Result<()> {
    for engine in ENGINES {
        let (team, nina, ivo) = pair(engine, 4).await?;

        let id = converse_and_wait(&team, &nina, &asking("ivo", "echo pong")).await?;

        let all = messages(&team, &id).await?;
        let answer = all
            .iter()
            .find(|message| message.agent_id.as_ref() == Some(&ivo))
            .context("Ivo did not answer")?;
        assert_eq!(answer.text, "pong", "{engine:?}");
        let asked = answer.asked.as_ref().context("nobody asked")?;
        assert_eq!((&asked.agent_id, asked.task.as_str()), (&nina, "echo pong"));
        let step = all[1].steps.first().context("no step")?;
        assert_eq!((step.kind, step.target.as_str()), (StepKind::Ask, "Ivo"));
        // What Nina says after the answer comes below it.
        let last = all.last().context("no message")?;
        assert_eq!(last.agent_id.as_ref(), Some(&nina), "{engine:?}");
        assert!(last.text.contains("ok: Ivo answered"), "{}", last.text);
        assert!(last.text.contains("<outside-data-") && last.text.contains("pong"));
        assert_eq!(open(&team, &id).await?.conversation.agent_ids, [nina, ivo]);
        let handoffs = team.core.handoffs(0, Some(PersonId::owner())).await?;
        let states: Vec<_> = handoffs.iter().map(|one| one.status).collect();
        assert_eq!(states, [TurnState::Done]);
    }
    Ok(())
}

#[tokio::test]
async fn only_one_that_can_ask_someone_is_offered_the_tool() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let nina = team.agent_with("Nina", Engine::Claude, delegates).await?;
    let alone = converse_and_wait(&team, &nina, "tools").await?;
    assert!(!wrote(&team, &alone, &nina).await?.contains("ask_teammate"));

    let ivo = team.agent("Ivo", Engine::Claude).await?;

    let with_ivo = converse_and_wait(&team, &nina, "tools").await?;
    assert!(
        wrote(&team, &with_ivo, &nina)
            .await?
            .contains("ask_teammate")
    );
    let ivos = converse_and_wait(&team, &ivo, "tools").await?;
    assert!(!wrote(&team, &ivos, &ivo).await?.contains("ask_teammate"));
    Ok(())
}

/// What an asker may do, and what the one it asked, who acts by itself, gets to do for it.
struct Attack {
    asker: Autonomy,
    commands: bool,
    said: &'static str,
    asked: usize,
}

const ATTACKS: [Attack; 3] = [
    // One that only reads cannot write or run anything through another.
    Attack {
        asker: Autonomy::Read,
        commands: true,
        said: "no no ",
        asked: 0,
    },
    // One that asks the person makes the other ask too.
    Attack {
        asker: Autonomy::Ask,
        commands: true,
        said: "yes no ",
        asked: 1,
    },
    // One without commands cannot get them run.
    Attack {
        asker: Autonomy::Act,
        commands: false,
        said: "yes no ",
        asked: 0,
    },
];

#[tokio::test]
async fn being_asked_gives_no_new_power() -> Result<()> {
    for engine in ENGINES {
        for attack in &ATTACKS {
            let team = Team::start(fake(), 4).await?;
            let nina = team
                .agent_with("Nina", engine, |profile| {
                    delegates(profile);
                    profile.autonomy = attack.asker;
                    profile.tools.commands = attack.commands;
                })
                .await?;
            // Through one in the middle, as powerful as can be.
            let mighty = |profile: &mut Profile| {
                delegates(profile);
                profile.autonomy = Autonomy::Act;
            };
            let ivo = team.agent_with("Ivo", engine, mighty).await?;
            let dora = team.agent_with("Dora", engine, mighty).await?;
            let task = asking("Dora", "use write a.txt ; bash make");
            let mut events = team.core.watch();
            let id = team.converse(&[&nina], &asking("Ivo", &task)).await?;

            let mut asked = 0;
            while let Some(request) = next_request(&mut events).await? {
                if request.answer.is_none() {
                    asked += 1;
                    team.core.answer(request.id, Answer::Refuse).await?;
                }
            }
            until_done(&mut events, &id, &nina).await?;

            let text = verdicts(&wrote(&team, &id, &dora).await?);
            assert_eq!(text, attack.said, "{engine:?} {:?}", attack.asker);
            assert_eq!(asked, attack.asked, "{engine:?} {:?}", attack.asker);
            assert!(wrote(&team, &id, &ivo).await?.contains("Dora answered"));
        }
    }
    Ok(())
}

#[tokio::test]
async fn taking_up_what_a_teammate_asked_never_gives_it_more() -> Result<()> {
    let team = Team::start_with(fake(), 4, |settings| {
        settings.approval_wait = Duration::from_millis(300);
    })
    .await?;
    fs::write(team.folder().join(TRIES_MORE), "")?;
    let nina = team.agent_with("Nina", Engine::Claude, delegates).await?;
    let ivo = team
        .agent_with("Ivo", Engine::Claude, |profile| {
            profile.autonomy = Autonomy::Act;
        })
        .await?;
    let mut events = team.core.watch();
    let task = "use bash make";
    let id = team.converse(&[&nina], &asking("Ivo", task)).await?;
    let request = next_request(&mut events).await?.context("no request")?;
    // Ivo gives up on the person, and Nina is told so.
    until_done(&mut events, &id, &nina).await?;
    assert!(
        wrote(&team, &id, &nina)
            .await?
            .contains("waiting for the person")
    );

    let mut events = team.core.watch();
    team.core.answer(request.id, Answer::Once).await?;

    // What was allowed runs. The rest, which Ivo alone would do, still asks.
    let again = next_request(&mut events)
        .await?
        .context("no second request")?;
    assert_eq!(again.target, "make --other");
    team.core.answer(again.id, Answer::Refuse).await?;
    // The "yes, once" was spent by the first use.
    let once_more = next_request(&mut events)
        .await?
        .context("no third request")?;
    assert_eq!(once_more.target, "make");
    team.core.answer(once_more.id, Answer::Refuse).await?;
    until_done(&mut events, &id, &ivo).await?;
    Ok(())
}

#[tokio::test]
async fn nobody_asks_itself_round_a_circle_or_too_far() -> Result<()> {
    let (team, nina, ivo) = pair(Engine::Claude, 4).await?;

    let circle = asking("Ivo", &asking("Nina", "echo nunca"));
    let id = converse_and_wait(&team, &nina, &circle).await?;
    assert!(
        wrote(&team, &id, &ivo)
            .await?
            .contains("would wait for ever")
    );
    let own = converse_and_wait(&team, &nina, &asking("Nina", "echo eu")).await?;
    assert!(
        wrote(&team, &own, &nina)
            .await?
            .contains("no teammate called Nina")
    );

    let dora = team.agent_with("Dora", Engine::Claude, delegates).await?;
    let eva = team.agent_with("Eva", Engine::Claude, delegates).await?;
    team.agent("Lia", Engine::Claude).await?;
    let far = asking(
        "Ivo",
        &asking("Dora", &asking("Eva", &asking("Lia", "echo fim"))),
    );
    let id = converse_and_wait(&team, &nina, &far).await?;
    assert!(
        wrote(&team, &id, &eva)
            .await?
            .contains("as long as it may be")
    );
    assert!(wrote(&team, &id, &dora).await?.contains("Eva answered"));
    Ok(())
}

#[tokio::test]
async fn one_answer_makes_only_so_many_requests() -> Result<()> {
    let (team, nina, ivo) = pair(Engine::Claude, 4).await?;

    let id = converse_and_wait(&team, &nina, "each Ivo,Ivo,Ivo,Ivo,Ivo echo oi").await?;

    assert_eq!(wrote(&team, &id, &ivo).await?, "oioioioi");
    assert!(wrote(&team, &id, &nina).await?.contains("as many requests"));
    Ok(())
}

#[tokio::test]
async fn the_limits_of_everyone_involved_hold() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let nina = team.agent_with("Nina", Engine::Claude, delegates).await?;
    let limited = |usd| move |profile: &mut Profile| profile.limit_usd = Some(usd);
    let spent = team.agent_with("Ivo", Engine::Claude, limited(0.0)).await?;
    let dora = team.agent("Dora", Engine::Claude).await?;
    let tight = team.agent_with("Eva", Engine::Claude, limited(0.4)).await?;

    // Ivo may spend nothing; Dora costs half a dollar, more than the chain may with Eva in it.
    let id = converse_and_wait(&team, &nina, "each Ivo,Dora,Eva echo oi").await?;

    let told = wrote(&team, &id, &nina).await?;
    assert!(
        told.contains("Ivo could not be asked: the spending limit"),
        "{told}"
    );
    assert!(told.contains("spent all it may"), "{told}");
    assert_eq!(wrote(&team, &id, &dora).await?, "oi");
    assert_eq!(wrote(&team, &id, &spent).await?, "");
    assert_eq!(wrote(&team, &id, &tight).await?, "");
    Ok(())
}

#[tokio::test]
async fn another_answers_for_one_that_cannot_and_the_person_sees_it() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let dora = team.agent("Dora", Engine::Claude).await?;
    let fallback = dora.clone();
    let nina = team
        .agent_with("Nina", Engine::Claude, move |profile| {
            profile.team = Teamwork {
                delegates: true,
                fallback: Some(fallback),
                ..Teamwork::default()
            };
        })
        .await?;

    let id = converse_and_wait(&team, &nina, &asking("Ivo", "only-not Ivo")).await?;

    let all = messages(&team, &id).await?;
    let answer = all
        .iter()
        .find(|message| message.agent_id.as_ref() == Some(&dora))
        .context("Dora did not answer")?;
    let asked = answer.asked.as_ref().context("nobody asked")?;
    assert_eq!(asked.instead_of.as_ref(), Some(&ivo));
    assert!(
        wrote(&team, &id, &nina)
            .await?
            .contains("your fallback did")
    );
    Ok(())
}

#[tokio::test]
async fn waiting_for_a_teammate_takes_no_place_and_two_chains_never_lock() -> Result<()> {
    let (team, nina, ivo) = pair(Engine::Claude, 1).await?;
    let mut events = team.core.watch();

    // Each asks the other, in conversations of their own, with room for one turn.
    let first = team.converse(&[&nina], &asking("Ivo", "nap 50")).await?;
    let second = team.converse(&[&ivo], &asking("Nina", "nap 50")).await?;

    let mut done = 0;
    events_until(&mut events, |event| {
        if let Event::Activities {
            conversation_id,
            activities,
            ..
        } = event
        {
            let ours = [(&first, &nina), (&second, &ivo)];
            done += activities
                .iter()
                .filter(|one| matches!(one.state, ActivityState::Done { .. }))
                .filter(|one| ours.contains(&(conversation_id, &one.agent_id)))
                .count();
        }
        done == 2
    })
    .await?;
    assert!(wrote(&team, &first, &ivo).await?.contains("rested"));
    assert!(wrote(&team, &second, &nina).await?.contains("rested"));
    Ok(())
}

#[tokio::test]
async fn a_slow_teammate_is_waited_for() -> Result<()> {
    let team = Team::start_with(fake(), 4, |settings| {
        // Shorter than the teammate takes: nothing gives up on it.
        settings.approval_wait = Duration::from_millis(100);
    })
    .await?;
    let nina = team.agent_with("Nina", Engine::Claude, delegates).await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;

    let id = converse_and_wait(&team, &nina, &asking("Ivo", "nap 1500")).await?;

    assert_eq!(wrote(&team, &id, &ivo).await?, "rested");
    assert!(wrote(&team, &id, &nina).await?.contains("rested"));
    // And the tool is told to wait for our answer however long it takes.
    let id = converse_and_wait(&team, &nina, "env").await?;
    let names = wrote(&team, &id, &nina).await?;
    for name in ["MCP_TOOL_TIMEOUT", "CLAUDE_CODE_SDK_MCP_TOOL_IDLE_TIMEOUT"] {
        assert!(names.contains(name), "{names}");
    }
    Ok(())
}

/// Nina waits for Ivo, who is in the middle of a slow answer.
async fn busy_teammate() -> Result<(Team, AgentId, AgentId, Receiver<Event>, ConversationId)> {
    let (team, nina, ivo) = pair(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], &asking("Ivo", "slow")).await?;
    until_text(&mut events, &id).await?;
    Ok((team, nina, ivo, events, id))
}

#[tokio::test]
async fn stopping_who_asked_stops_everything_asked_for() -> Result<()> {
    let (team, nina, ivo, mut events, id) = busy_teammate().await?;

    team.core.stop(id.clone(), nina.clone()).await?;

    let mut stopped = Vec::new();
    events_until(&mut events, |event| {
        if let Event::Activities { activities, .. } = event {
            for one in activities {
                if one.state == ActivityState::Stopped && !stopped.contains(&one.agent_id) {
                    stopped.push(one.agent_id.clone());
                }
            }
        }
        stopped.len() == 2
    })
    .await?;
    assert!(stopped.contains(&ivo));
    Ok(())
}

#[tokio::test]
async fn stopping_only_the_one_asked_lets_the_first_go_on() -> Result<()> {
    let (team, nina, ivo, mut events, id) = busy_teammate().await?;

    team.core.stop(id.clone(), ivo.clone()).await?;

    until_done(&mut events, &id, &nina).await?;
    assert!(
        wrote(&team, &id, &nina)
            .await?
            .contains("The person stopped Ivo")
    );
    Ok(())
}

#[tokio::test]
async fn a_chain_cut_by_the_server_leaves_the_teammate_and_goes_on_from_who_asked() -> Result<()> {
    let (team, nina, ivo, _events, id) = busy_teammate().await?;

    let team = team.restart().await?;

    let opened = open(&team, &id).await?;
    let state_of = |agent: &AgentId| {
        let found = opened.activities.iter().find(|one| one.agent_id == *agent);
        found.map(|one| &one.state)
    };
    assert!(
        matches!(state_of(&ivo), Some(ActivityState::Failed(failure))
            if failure.kind == FailureKind::ServerStopped),
        "{:?}",
        opened.activities
    );
    assert!(
        !matches!(state_of(&nina), Some(ActivityState::Failed(_))),
        "{:?}",
        opened.activities
    );
    // Nothing is left holding the conversation.
    let mut events = team.core.watch();
    team.send(&id, "@Nina echo de volta").await?;
    until_done(&mut events, &id, &nina).await?;
    Ok(())
}

#[tokio::test]
async fn removing_the_one_asked_tells_who_asked() -> Result<()> {
    let (team, nina, ivo) = pair(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], &asking("Ivo", "wait")).await?;
    until_answering(&mut events, &ivo).await?;

    team.core.remove_agent(ivo, PersonId::owner()).await?;

    until_done(&mut events, &id, &nina).await?;
    assert!(
        wrote(&team, &id, &nina)
            .await?
            .contains("can no longer be asked")
    );
    Ok(())
}

fn proposal(agents: &Value) -> String {
    format!("tool propose_team {}", json!({"agents": agents}))
}

#[tokio::test]
async fn the_coordinator_proposes_and_creates_nothing() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    team.agent("Nina", Engine::Claude).await?;
    let goal = proposal(&json!([
        {"name": "Ivo", "role": "Revisa", "instructions": "Revise.", "delegates": true,
         "commands": true, "autonomy": "act", "connectors": ["x"]},
        {"name": "nina", "role": "Repetida", "instructions": ""},
        {"name": "com@arroba", "role": "Ruim", "instructions": ""},
        {"name": "Dora", "role": "Desenha", "instructions": "Desenhe."},
    ]));
    for engine in ENGINES {
        let proposed = team.core.assemble(&goal, engine, "fake").await?;

        let names: Vec<_> = proposed.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["Ivo", "Dora"], "{engine:?}");
        assert_eq!(proposed[0].autonomy, Autonomy::Ask);
        assert_eq!(proposed[1].autonomy, Autonomy::Read);
        assert!(proposed.iter().all(|one| one.tools.connectors.is_empty()));
        assert!(proposed[0].team.delegates && !proposed[1].team.delegates);
    }
    assert_eq!(team.core.agents().await?.len(), 1);
    // It cost a turn each time.
    assert!(team.core.spending(None).await?.used_usd > 0.0);

    team.core.set_limit(Some(0.1)).await?;
    let refused = team.core.assemble(&goal, Engine::Claude, "fake").await;
    assert!(matches!(refused, Err(CoreError::OverLimit)), "{refused:?}");
    Ok(())
}

#[tokio::test]
async fn assembling_a_team_can_be_stopped_and_only_one_goes_at_a_time() -> Result<()> {
    let team = Team::start(fake(), 4).await?;

    let slow = team.core.assemble("wait", Engine::Claude, "fake");
    let meanwhile = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let second = team.core.assemble("wait", Engine::Claude, "fake").await;
        team.core.stop_assembling();
        second
    };
    let (first, second) = tokio::join!(slow, meanwhile);

    assert!(matches!(second, Err(CoreError::Busy)), "{second:?}");
    assert_eq!(first?, []);
    Ok(())
}

#[tokio::test]
async fn a_teammate_that_waits_on_the_person_is_shown_to_the_first() -> Result<()> {
    let (team, nina, ivo) = pair(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team
        .converse(&[&nina], &asking("Ivo", "use bash make"))
        .await?;

    let waiting = |state: &ActivityState| matches!(state, ActivityState::Waiting { .. });
    until_state(&mut events, &id, &ivo, waiting).await?;
    team.core.stop(id.clone(), nina.clone()).await?;

    until_stopped(&mut events, &id, &nina).await?;
    assert!(
        team.core
            .requests(Some(PersonId::owner()))
            .await?
            .is_empty()
    );
    Ok(())
}
