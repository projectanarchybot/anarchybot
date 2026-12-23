//! What each request costs: a session that is resumed gets the beginning it had, to the letter,
//! and what changed since goes in the message, once.

use anarchy_store::{AgentId, Answer, Autonomy, ConversationId, Engine, PersonId, Profile, Tools};
use anyhow::{Context, Result};
use engine_lab::Team;
use jiff::Timestamp;
use serde_json::json;

use super::{
    ENGINES, asked_of_person, converse_and_wait, fake, joined, last_text, send_and_wait,
    team_of_one, until_done,
};

const NOTE: &str = "What you were told at the start of this conversation changed since.";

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

#[tokio::test]
async fn what_the_person_erases_is_in_no_kept_text() -> Result<()> {
    for engine in ENGINES {
        let (team, nina, id, _) = told_once(engine).await?;
        keep(&team, &nina, &id, "o cofre fica no quarto").await?;
        // Kept in the beginning of a session of its own.
        let other = converse_and_wait(&team, &nina, "told").await?;
        assert!(last_text(&team, &other).await?.contains("cofre"));
        let session = say(&team, &nina, &other, "session").await?;

        let note = team.core.memory_notes(nina.clone()).await?.pop();
        let note = note.context("no note")?;
        team.core.remove_memory_note(note.id).await?;
        let after = say(&team, &nina, &other, "told").await?;
        let session_after = say(&team, &nina, &other, "session").await?;

        assert!(!after.contains("cofre"), "{engine:?} {after}");
        assert_ne!(session_after, session, "{engine:?}");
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
        assert_eq!(last_text(&team, &id).await?, "yes no ", "{engine:?}");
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

#[tokio::test]
async fn claude_code_is_told_when_to_make_room() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;

    let id = converse_and_wait(&team, &nina, "env").await?;

    let names = last_text(&team, &id).await?;
    assert!(names.contains("CLAUDE_CODE_AUTO_COMPACT_WINDOW"), "{names}");
    Ok(())
}
