//! What each request costs: a session that is resumed gets the beginning it had, to the letter,
//! and what changed since goes in the message, once.

use std::time::Duration;

use anarchy_core::{Request, Summaries};
use anarchy_store::{
    AgentId, Answer, Autonomy, ConversationId, Engine, NoteId, PersonId, Profile, Tools,
};
use anyhow::{Context, Result, bail};
use engine_lab::{Team, request};
use jiff::Timestamp;
use serde_json::json;
use tokio::time::sleep;

use super::{
    ENGINES, asked_of_person, converse_and_wait, fake, joined, last_text, permissions::verdicts,
    send_and_wait, shelf::brought, team_of_one, unkept, until_done,
};

const NOTE: &str = "What you were told at the start of this conversation changed since.";
const EARLIER: &str = "[Earlier in this conversation";

async fn say(team: &Team, agent: &AgentId, id: &ConversationId, text: &str) -> Result<String> {
    send_and_wait(team, id, agent, text).await?;
    last_text(team, id).await
}

/// A bot that keeps what it proposes, after its first answer in a conversation: who it was told
/// it is.
async fn told_once(engine: Engine) -> Result<(Team, AgentId, ConversationId, String)> {
    let team = Team::start(fake(), 4).await?;
    let nina = team
        .agent_with("Nina", engine, |profile| profile.autonomy = Autonomy::Act)
        .await?;
    let id = converse_and_wait(&team, &nina, "told").await?;
    let told = last_text(&team, &id).await?;
    Ok((team, nina, id, told))
}

async fn keep(team: &Team, agent: &AgentId, id: &ConversationId, note: &str) -> Result<()> {
    let input = json!({"text": note});
    say(team, agent, id, &format!("tool propose_memory {input}")).await?;
    Ok(())
}

#[tokio::test]
async fn a_resumed_session_gets_the_same_beginning_and_a_change_as_a_note_once() -> Result<()> {
    for engine in ENGINES {
        let (team, nina, id, first) = told_once(engine).await?;
        keep(&team, &nina, &id, "o portão abre com o controle azul").await?;

        let changed = say(&team, &nina, &id, "echo oi").await?;
        let again = say(&team, &nina, &id, "echo oi").await?;
        // A process of its own for the session, as after a while without use.
        let team = team.restart().await?;
        let resumed = say(&team, &nina, &id, "told").await?;

        assert!(changed.contains(NOTE), "{engine:?} {changed}");
        assert!(changed.contains("controle azul"), "{engine:?} {changed}");
        assert!(!again.contains(NOTE), "{engine:?} {again}");
        assert_eq!(resumed, first, "{engine:?}");
    }
    Ok(())
}

/// A bot that keeps where the safe is, and another conversation of it, with the session that was
/// told so as it began.
async fn told_the_safe(engine: Engine) -> Result<(Team, AgentId, ConversationId, String)> {
    let (team, nina, id, _) = told_once(engine).await?;
    keep(&team, &nina, &id, "o cofre fica no quarto").await?;
    let other = converse_and_wait(&team, &nina, "told").await?;
    assert!(last_text(&team, &other).await?.contains("cofre"));
    let session = session_of(&team, &nina, &other).await?;
    Ok((team, nina, other, session))
}

#[tokio::test]
async fn what_the_person_erases_is_in_no_kept_text() -> Result<()> {
    for engine in ENGINES {
        let (team, nina, other, session) = told_the_safe(engine).await?;

        let note = only_note(&team, &nina).await?;
        team.core
            .remove_memory_note(Some(PersonId::owner()), note, PersonId::owner())
            .await?;
        // The new session is first told what was said, the bot's own words among it.
        say(&team, &nina, &other, "echo oi").await?;
        let after = say(&team, &nina, &other, "told").await?;
        let session_after = session_of(&team, &nina, &other).await?;

        assert!(!after.contains("cofre"), "{engine:?} {after}");
        assert_ne!(session_after, session, "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_bot_asked_how_to_use_the_program_reads_the_help_without_asking_anyone() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let id = converse_and_wait(&team, &nina, "echo oi").await?;

        let told = say(&team, &nina, &id, r#"tool program_help {"language": "en"}"#).await?;

        assert!(told.contains("How do I create a bot?"), "{engine:?} {told}");
    }
    Ok(())
}

#[tokio::test]
async fn a_permission_taken_away_holds_at_the_next_use_of_a_tool() -> Result<()> {
    for engine in ENGINES {
        let team = Team::start(fake(), 4).await?;
        let nina = team.agent("Nina", engine).await?;
        let mut events = team.core.watch();
        let id = team
            .converse(&[&nina], "use bash make ; bash make again")
            .await?;
        let asked = asked_of_person(&mut events).await?;

        let without = Profile {
            role: "Revisa".to_owned(),
            tools: Tools {
                commands: false,
                ..Tools::default()
            },
            ..Profile::new("Nina", engine, "fake")
        };
        team.core.update_agent(nina.clone(), without).await?;
        team.core.answer(asked.id, Answer::Once).await?;
        until_done(&mut events, &id, &nina).await?;

        // The second is not even asked about.
        assert_eq!(
            verdicts(&last_text(&team, &id).await?),
            "yes no ",
            "{engine:?}"
        );
    }
    Ok(())
}

/// A task of a person for yesterday, so it is open whatever the zone.
async fn late(team: &Team, owner: PersonId, title: &str) -> Result<()> {
    let yesterday = Timestamp::now().checked_sub(jiff::SignedDuration::from_hours(24))?;
    let day = yesterday.strftime("%Y-%m-%d").to_string();
    let input = serde_json::from_value(json!({"kind": "task", "title": title, "date": day}))?;
    team.core.save_item(owner, input).await?;
    Ok(())
}

#[tokio::test]
async fn the_day_goes_after_the_message_and_only_to_who_may_see_it() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let marta = joined(&team, "Marta").await?;
    late(&team, PersonId::owner(), "Pagar a luz").await?;
    late(&team, marta, "Comprar o presente").await?;

    let id = converse_and_wait(&team, &nina, "day").await?;
    let day = last_text(&team, &id).await?;
    let told = say(&team, &nina, &id, "told").await?;

    assert!(day.contains("Pagar a luz"), "{day}");
    assert!(!day.contains("presente"), "{day}");
    assert!(!told.contains("Pagar a luz"), "{told}");
    Ok(())
}

/// A team that summarizes a conversation of a thousand tokens after a moment of quiet.
pub(super) async fn restless(name: &str, after_ms: u64) -> Result<(Team, AgentId)> {
    let team = Team::start_with(fake(), 4, |settings| {
        settings.summaries = Summaries {
            after: Duration::from_millis(after_ms),
            due_after: Duration::from_millis(after_ms),
            too_late: Duration::from_secs(60 * 60),
            least_tokens: 1_000,
        };
    })
    .await?;
    let agent = team.agent(name, Engine::Claude).await?;
    Ok((team, agent))
}

/// Which session answered, without how it was opened.
async fn session_of(team: &Team, agent: &AgentId, id: &ConversationId) -> Result<String> {
    let told = say(team, agent, id, "session").await?;
    let session = told.split_whitespace().last().context("no session")?;
    Ok(session.to_owned())
}

pub(super) async fn spent_past(team: &Team, usd: f64) -> Result<()> {
    for _ in 0..500 {
        if team.core.spending(None).await?.used_usd > usd {
            return Ok(());
        }
        sleep(Duration::from_millis(20)).await;
    }
    bail!("nothing more was spent than {usd}");
}

#[tokio::test]
async fn a_quiet_conversation_is_summarized_and_taken_up_from_the_summary() -> Result<()> {
    let (team, nina) = restless("Nina", 100).await?;
    converse_and_wait(&team, &nina, "echo nota 50000 de outra conversa").await?;
    let id = converse_and_wait(&team, &nina, "big 50000").await?;
    let turn = team.core.spending(None).await?.used_usd;

    // What the summary cost is counted.
    spent_past(&team, turn).await?;
    let back = say(&team, &nina, &id, "recite").await?;
    let found = say(
        &team,
        &nina,
        &id,
        r#"tool search_memory {"query": "50000"}"#,
    )
    .await?;

    assert!(back.starts_with(EARLIER), "{back}");
    assert!(back.contains("Notes of the copy."), "{back}");
    assert!(back.contains("big 50000"), "{back}");
    assert!(found.contains("Said here by the person"), "{found}");
    assert!(found.contains("Conversation "), "{found}");
    Ok(())
}

#[tokio::test]
async fn a_small_conversation_or_one_with_a_turn_open_is_not_summarized() -> Result<()> {
    let (team, nina) = restless("Nina", 300).await?;
    let small = converse_and_wait(&team, &nina, "big 10").await?;
    let mut events = team.core.watch();
    let open = converse_and_wait(&team, &nina, "big 50000").await?;
    team.send(&open, "use bash make").await?;
    let asked = asked_of_person(&mut events).await?;
    // Its summary was due while the bot waited for the person.
    sleep(Duration::from_millis(600)).await;
    team.core.answer(asked.id, Answer::Refuse).await?;
    until_done(&mut events, &open, &nina).await?;

    for id in [small, open] {
        let told = say(&team, &nina, &id, "recite").await?;
        assert!(!told.contains(EARLIER), "{told}");
    }
    Ok(())
}

#[tokio::test]
async fn a_server_that_stops_in_the_middle_of_a_summary_loses_only_the_summary() -> Result<()> {
    let (team, tarda) = restless("Tarda", 50).await?;
    let id = converse_and_wait(&team, &tarda, "session").await?;
    let before = last_text(&team, &id).await?;
    say(&team, &tarda, &id, "big 50000").await?;
    // Long enough for it to be under way.
    sleep(Duration::from_millis(500)).await;

    let team = team.restart().await?;

    let after = session_of(&team, &tarda, &id).await?;
    assert!(before.ends_with(&after), "{before} {after}");
    Ok(())
}

#[tokio::test]
async fn claude_code_is_told_when_to_make_room() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;

    let id = converse_and_wait(&team, &nina, "env").await?;

    let names = last_text(&team, &id).await?;
    assert!(names.contains("CLAUDE_CODE_AUTO_COMPACT_WINDOW"), "{names}");
    Ok(())
}

#[tokio::test]
async fn how_much_a_bot_thinks_changes_without_starting_the_tool_again() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let id = converse_and_wait(&team, &nina, "effort").await?;
        let usual = last_text(&team, &id).await?;
        let process = say(&team, &nina, &id, "pid").await?;

        let careful = Profile {
            effort: Some("high".to_owned()),
            ..Profile::new("Nina", engine, "fake")
        };
        team.core.update_agent(nina.clone(), careful).await?;
        let told = say(&team, &nina, &id, "effort").await?;

        assert_eq!(usual, "effort: ", "{engine:?}");
        assert_eq!(told, "effort: high", "{engine:?}");
        assert_eq!(say(&team, &nina, &id, "pid").await?, process, "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn claude_code_looks_for_tools_only_when_the_server_says_so() -> Result<()> {
    for search in [false, true] {
        let team = Team::start_with(fake(), 4, |settings| settings.search_tools = search).await?;
        let nina = team.agent("Nina", Engine::Claude).await?;

        let id = converse_and_wait(&team, &nina, "args").await?;

        let args = last_text(&team, &id).await?;
        assert_eq!(args.contains("ToolSearch"), search, "{args}");
    }
    Ok(())
}

/// The first request of a new bot, in characters: instructions, tools, memory and day. A change
/// that makes it grow says so by changing these numbers.
const FIRST_REQUEST: [(&str, usize); 4] = [
    ("instructions", 931),
    ("tools", 11217),
    ("memory", 282),
    ("day", 186),
];

#[tokio::test]
async fn the_first_request_of_a_bot_does_not_grow_unnoticed() -> Result<()> {
    let (team, nina, id, _) = told_once(Engine::Claude).await?;
    keep(&team, &nina, &id, "o portão é azul").await?;
    late(&team, PersonId::owner(), "Pagar a luz").await?;

    let id = converse_and_wait(&team, &nina, "sizes").await?;

    let told = last_text(&team, &id).await?;
    let sizes = told
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<Vec<usize>, _>>()?;
    let grown: Vec<_> = FIRST_REQUEST
        .iter()
        .zip(&sizes)
        .map(|((part, kept), now)| format!("{part}: {kept} kept, {now} now"))
        .collect();
    let kept: usize = FIRST_REQUEST.iter().map(|(_, size)| size).sum();
    let now: usize = sizes.iter().sum();
    assert!(
        now <= kept + kept * 3 / 100,
        "the first request grew from {kept} to {now} characters: {grown:?}"
    );
    Ok(())
}

/// The tool that draws costs a turn only in a conversation that has a board.
#[tokio::test]
async fn the_board_tool_is_told_only_where_there_is_a_board() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "tools").await?;
    assert!(!last_text(&team, &id).await?.contains("board_draw"));

    brought(&team, &id, "festa.board", b"\n").await?;
    let offered = say(&team, &nina, &id, "tools").await?;
    assert!(offered.contains("board_draw"), "{offered}");
    Ok(())
}

/// The only note of a bot, as the owner sees it.
async fn only_note(team: &Team, agent: &AgentId) -> Result<NoteId> {
    let owner = Some(PersonId::owner());
    let note = team.core.memory_notes(agent.clone(), owner).await?.pop();
    Ok(note.context("no note")?.id)
}

#[tokio::test]
async fn what_the_person_corrects_is_in_no_kept_text() -> Result<()> {
    for engine in ENGINES {
        let (team, nina, other, session) = told_the_safe(engine).await?;

        let note = only_note(&team, &nina).await?;
        let owner = Some(PersonId::owner());
        team.core.confirm_fact(owner.clone(), note.clone()).await?;
        // Being used or confirmed erases nothing, so the session goes on.
        say(&team, &nina, &other, "echo oi").await?;
        assert_eq!(session_of(&team, &nina, &other).await?, session);
        let fixed = "o cofre fica na sala";
        team.core
            .correct_fact(owner, note, fixed, None, None)
            .await?;
        say(&team, &nina, &other, "echo oi").await?;
        let after = say(&team, &nina, &other, "told").await?;

        assert!(!after.contains("quarto"), "{engine:?} {after}");
        assert_ne!(session_of(&team, &nina, &other).await?, session);
    }
    Ok(())
}

#[tokio::test]
async fn what_every_bot_was_told_leaves_the_sessions_of_every_bot() -> Result<()> {
    let (team, nina, id, _) = told_once(Engine::Claude).await?;
    keep(&team, &nina, &id, "o cofre fica no quarto").await?;
    let note = only_note(&team, &nina).await?;
    let owner = Some(PersonId::owner());
    team.core
        .pin_fact(owner.clone(), note.clone(), true)
        .await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let other = converse_and_wait(&team, &ivo, "told").await?;
    assert!(last_text(&team, &other).await?.contains("cofre"));
    let session = session_of(&team, &ivo, &other).await?;

    team.core.pin_fact(owner, note, false).await?;
    say(&team, &ivo, &other, "echo oi").await?;
    let after = say(&team, &ivo, &other, "told").await?;

    assert!(!after.contains("cofre"), "{after}");
    assert_ne!(session_of(&team, &ivo, &other).await?, session);
    Ok(())
}

#[tokio::test]
async fn a_process_started_for_one_person_answers_no_other_with_their_memory() -> Result<()> {
    let (team, nina, id, _) = told_once(Engine::Claude).await?;
    keep(&team, &nina, &id, "o cofre fica no quarto").await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let shared = converse_and_wait(&team, &ivo, "echo oi").await?;
    let lia = joined(&team, "Lia").await?;

    team.core
        .warm(shared.clone(), "@Nina ", PersonId::owner())
        .await?;
    let mut events = team.core.watch();
    let asked = Request {
        by: Some(lia),
        ..request("@Nina told")
    };
    team.core.send(shared.clone(), asked).await?;
    until_done(&mut events, &shared, &nina).await?;

    let told = last_text(&team, &shared).await?;
    assert!(!told.contains("cofre"), "{told}");
    Ok(())
}

#[tokio::test]
async fn a_conversation_that_keeps_nothing_is_never_summarized() -> Result<()> {
    let (team, nina) = restless("Nina", 100).await?;
    let id = unkept(&team, &nina, "big 50000").await?;
    sleep(Duration::from_millis(600)).await;

    let told = say(&team, &nina, &id, "recite").await?;

    assert!(!told.contains(EARLIER), "{told}");
    Ok(())
}
