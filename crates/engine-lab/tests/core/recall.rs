//! What goes with a message without anyone asking: that it is found, for whom, what never is, and
//! notes that end.

use std::iter::once;

use anarchy_store::{PersonId, Sight, SkillDraft, When};
use anyhow::Context;
use engine_lab::keep_note;
use serde_json::json;

use super::{
    known::keeping,
    routines::{plan, run_and_wait, save},
    skills::draft,
    steering::tell,
    team::{asking, pair},
    *,
};

/// What begins the lines of memory that go with a message.
const BLOCK: &str = "may go with this message";
pub(super) const DENTIST: &str = "O dentista da Lia é o doutor Caio, na rua das Flores";

fn owner() -> Sight {
    Some(PersonId::owner())
}

/// Keeps a note of a person for a bot, with enough newer ones that it is not in what a
/// conversation begins with.
pub(super) async fn seed(
    team: Team,
    agent: &AgentId,
    from: &ConversationId,
    person: &PersonId,
    text: &str,
) -> Result<Team> {
    let newer = (1..=10).map(|n| format!("Anotacao {n}: {}", "miudeza ".repeat(30)));
    let project = team.project_id.clone();
    // Kept lately: what nobody used for long is put away when a server starts.
    let lately = i64::try_from(engine_lab::unix_nanos() / 1_000_000)? - 1_000;
    team.seeded(async |store| {
        for (at, text) in (lately..).zip(once(text.to_owned()).chain(newer)) {
            keep_note(store, &project, agent, from, person, &text, at).await?;
        }
        Ok(())
    })
    .await
}

/// A team of one whose person keeps [`DENTIST`], and the conversation it was said in.
async fn with_dentist(engine: Engine) -> Result<(Team, AgentId, ConversationId)> {
    let (team, nina) = team_of_one(engine, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let team = seed(team, &nina, &id, &PersonId::owner(), DENTIST).await?;
    Ok((team, nina, id))
}

#[tokio::test]
async fn what_a_message_is_about_goes_with_it_once() -> Result<()> {
    for engine in ENGINES {
        let (team, nina, id) = with_dentist(engine).await?;

        let first = ask(&team, &id, &nina, "day o dentista").await?;
        assert!(first.contains(BLOCK), "{engine:?}: {first}");
        assert!(first.contains(DENTIST), "{engine:?}: {first}");
        let again = ask(&team, &id, &nina, "day o dentista de novo").await?;
        assert!(!again.contains(BLOCK), "{engine:?}: {again}");
        let nothing = ask(&team, &id, &nina, "day bom dia").await?;
        assert!(!nothing.contains(BLOCK), "{engine:?}: {nothing}");
        // Another conversation was not given it.
        let other = converse_and_wait(&team, &nina, "day o dentista").await?;
        let other = last_text(&team, &other).await?;
        assert!(other.contains(DENTIST), "{engine:?}: {other}");
        team.core.shutdown().await;
    }
    Ok(())
}

#[tokio::test]
async fn a_word_the_person_hides_does_not_go_with_a_message() -> Result<()> {
    let (team, nina, id) = with_dentist(Engine::Claude).await?;
    let hiding = |hide| team.core.set_hidden_word(PersonId::owner(), "flores", hide);
    hiding(true).await?;
    ask(&team, &id, &nina, "day o dentista").await?;

    // What the bot said is kept as it was: it shows what it was given once nothing is hidden.
    hiding(false).await?;
    let said = last_text(&team, &id).await?;
    assert!(said.contains(&DENTIST.replace("Flores", "••••")), "{said}");
    Ok(())
}

#[tokio::test]
async fn nothing_of_another_person_goes_with_a_message_nor_into_what_keeps_nothing() -> Result<()> {
    let (team, nina, id) = with_dentist(Engine::Claude).await?;
    let lia = joined(&team, "Lia").await?;
    let safe = "O cofre da Lia abre com a data do casamento";
    let team = seed(team, &nina, &id, &lia, safe).await?;

    let answer = ask(&team, &id, &nina, "day o cofre abre").await?;
    assert!(!answer.contains("cofre da Lia"), "{answer}");

    let unkept = ConversationId::random();
    let mut events = team.core.watch();
    team.core
        .create_unkept_conversation(
            unkept.clone(),
            team.project_id.clone(),
            vec![nina.clone()],
            request("day o dentista"),
            PersonId::owner(),
        )
        .await?;
    until_done(&mut events, &unkept, &nina).await?;
    let answer = last_text(&team, &unkept).await?;
    assert!(!answer.contains(BLOCK), "{answer}");
    Ok(())
}

#[tokio::test]
async fn a_routine_and_what_is_said_during_an_answer_are_given_it_too() -> Result<()> {
    let (team, nina, id) = with_dentist(Engine::Claude).await?;
    let routine = plan(&nina, "day o dentista", When::Call);
    save(&team, &routine).await?;
    let ran = run_and_wait(&team, &routine).await?;
    let answer = last_text(&team, &ran).await?;
    assert!(answer.contains(DENTIST), "{answer}");

    let mut events = team.core.watch();
    team.send(&id, "hear").await?;
    until_text(&mut events, &id).await?;
    tell(&team, &id, &nina, "e o dentista?").await?;
    until_done(&mut events, &id, &nina).await?;
    let heard = last_text(&team, &id).await?;
    assert!(heard.contains(DENTIST), "{heard}");
    Ok(())
}

#[tokio::test]
async fn a_bot_asked_by_another_is_given_nothing() -> Result<()> {
    let (team, nina, ivo) = pair(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let team = seed(team, &ivo, &id, &PersonId::owner(), DENTIST).await?;

    let answer = ask(&team, &id, &nina, &asking("Ivo", "day o dentista")).await?;

    assert!(answer.starts_with("ok: "), "{answer}");
    assert!(!answer.contains(BLOCK), "{answer}");
    Ok(())
}

#[tokio::test]
async fn the_skill_a_request_is_for_goes_with_it_and_counts_as_used() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let long = "passo ".repeat(1_200);
    for (name, about, text) in [
        (
            "Orçar uma encomenda",
            "Calcula o preço de um bolo",
            "Some R$ 12 por fatia.",
        ),
        ("Arrumar a mala", "Lista da viagem", long.as_str()),
    ] {
        let skill = SkillDraft {
            about: about.to_owned(),
            ..draft(name, text, &[&nina])
        };
        team.core.save_skill(skill, None).await?;
    }

    let id = converse_and_wait(&team, &nina, "day orçar uma encomenda de bolo").await?;
    let answer = last_text(&team, &id).await?;
    assert!(
        answer.contains("Your skill \"Orçar uma encomenda\""),
        "{answer}"
    );
    assert!(answer.contains("por fatia"), "{answer}");
    let skills = team.core.skills(owner()).await?.skills;
    let used = skills.iter().map(|skill| skill.uses).sum::<u32>();
    assert_eq!(used, 1);
    let again = ask(&team, &id, &nina, "day outra encomenda de bolo, orçar").await?;
    assert!(!again.contains("Your skill"), "{again}");
    // One too long to go with a message is only named.
    let answer = ask(&team, &id, &nina, "day arrumar a mala da viagem").await?;
    assert!(answer.contains("read it with read_skill first"), "{answer}");
    assert!(!answer.contains("passo passo"), "{answer}");
    Ok(())
}

#[tokio::test]
async fn a_note_holds_until_its_last_day_and_is_then_put_away() -> Result<()> {
    const TRIP: &str = "Viaja para Salvador";
    let (team, nina) = keeping().await?;
    let propose = |until: &str| {
        let note = json!({"text": TRIP, "from": "told", "until": until});
        format!("tool propose_memory {note}")
    };
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let refused = ask(&team, &id, &nina, &propose("março")).await?;
    assert!(refused.starts_with("error: "), "{refused}");
    let kept = ask(&team, &id, &nina, &propose("2020-01-31")).await?;
    assert!(kept.starts_with("ok: "), "{kept}");

    let facts = team.core.facts(owner(), false, 0).await?;
    let trip = facts.first().context("nothing kept")?.clone();
    assert_eq!(trip.until.as_deref(), Some("2020-01-31"));
    // Ended, it is in neither what a conversation begins with nor what goes with a message.
    let fresh = converse_and_wait(&team, &nina, "told").await?;
    let told = last_text(&team, &fresh).await?;
    assert!(!told.contains(TRIP), "{told}");
    let answer = ask(&team, &fresh, &nina, "day Salvador").await?;
    assert!(!answer.contains(TRIP), "{answer}");

    let five_weeks = 5 * 7 * 24 * 60 * 60 * 1000;
    let now = i64::try_from(engine_lab::unix_nanos() / 1_000_000)?;
    team.core.tidy_memory(now + five_weeks).await?;
    let away = team.core.facts(owner(), true, 0).await?;
    assert_eq!(away.len(), 1, "{away:?}");

    // Brought back, it holds with no last day; the person then says one.
    team.core.restore_fact(owner(), trip.id.clone()).await?;
    let facts = team.core.facts(owner(), false, 0).await?;
    assert_eq!(facts.first().context("not back")?.until, None);
    for (said, kept) in [("2099-01-01", Some("2099-01-01")), ("", None)] {
        team.core
            .correct_fact(owner(), trip.id.clone(), TRIP, None, Some(said))
            .await?;
        let facts = team.core.facts(owner(), false, 0).await?;
        let fact = facts.first().context("gone")?;
        assert_eq!(fact.until.as_deref(), kept);
    }
    Ok(())
}
