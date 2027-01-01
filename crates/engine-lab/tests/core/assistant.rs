//! The assistant of a person: what the first use makes, and what it is told.

use anarchy_core::{CoreError, NewAssistant, NewBot, READY_BOTS, Secret};
use anarchy_store::{
    AgentId, AnswerLength, Autonomy, Color, ConversationId, Engine, Manner, MessageId, PersonId,
    Persona, Shape, Subject,
};
use anyhow::{Context, Result};
use engine_lab::Team;

use super::{converse_and_wait, fake, last_text, messages};

const GREETING: &str = "Oi, aqui é Lia.";

fn persona(manner: Manner) -> Persona {
    Persona {
        calls_me: "Marina".to_owned(),
        manner,
        length: AnswerLength::Short,
        remember: "Nada antes das 10:00.".to_owned(),
        subjects: vec![Subject::Money, Subject::Agenda],
    }
}

/// A team with a key for Claude, so that there is an account for the assistant to use.
pub(super) async fn connected() -> Result<Team> {
    let team = Team::start(fake(), 2).await?;
    let key = Secret::new("sk-test-0123456789abcdef".to_owned());
    team.core.set_api_key(Engine::Claude, Some(key)).await?;
    Ok(team)
}

/// A bot as the person describes one.
fn described(name: &str) -> NewBot {
    NewBot {
        agent_id: AgentId::random(),
        ready: None,
        name: name.to_owned(),
        role: "Cuidar da agenda".to_owned(),
        instructions: "Cuidar da agenda".to_owned(),
        shape: Shape::Shield,
        color: Color::Violet,
    }
}

fn first_use(team: &Team) -> NewAssistant {
    NewAssistant {
        bot: described("Lia"),
        conversation_id: ConversationId::random(),
        message_id: MessageId::random(),
        project_id: Some(team.project_id.clone()),
        greeting: GREETING.to_owned(),
    }
}

/// A team whose owner went through the first use.
pub(super) async fn started() -> Result<(Team, NewAssistant)> {
    let team = connected().await?;
    let new = first_use(&team);
    team.core
        .start_assistant(PersonId::owner(), new.clone())
        .await?;
    Ok((team, new))
}

#[tokio::test]
async fn the_first_use_makes_an_assistant_that_greets() -> Result<()> {
    let (team, new) = started().await?;
    // Asked again after a lost answer, nothing is made twice.
    team.core
        .start_assistant(PersonId::owner(), new.clone())
        .await?;

    let agents = team.core.agents().await?;
    let [assistant] = agents.as_slice() else {
        anyhow::bail!("{agents:?}");
    };
    assert_eq!(assistant.profile.autonomy, Autonomy::Ask);
    assert!(assistant.profile.team.delegates);
    let folder = assistant.profile.folder.as_deref().context("no folder")?;
    assert!(folder.ends_with("assistant"), "{folder}");
    assert_eq!(assistant.profile.instructions, "Cuidar da agenda");
    let modes = team.core.modes().await?;
    assert_eq!(modes[0].assistant_id.as_ref(), Some(&new.bot.agent_id));
    assert!(!modes[0].advanced);
    let greeted = messages(&team, &new.conversation_id).await?;
    assert_eq!(greeted.len(), 1);
    assert_eq!(greeted[0].agent_id.as_ref(), Some(&new.bot.agent_id));
    assert_eq!(greeted[0].text, GREETING);
    Ok(())
}

#[tokio::test]
async fn what_it_is_told_follows_what_the_person_chose() -> Result<()> {
    let (team, new) = started().await?;
    let owner = PersonId::owner();

    let manners = [
        (Manner::Direct, "Be direct"),
        (Manner::Close, "Be professional, objective and warm"),
        (Manner::Formal, "Be courteous and formal"),
    ];
    for (manner, said) in manners {
        team.core
            .set_persona(owner.clone(), persona(manner))
            .await?;
        let id = converse_and_wait(&team, &new.bot.agent_id, "told").await?;
        let told = last_text(&team, &id).await?;
        let expected = [
            "You are Lia, the personal assistant",
            said,
            "Keep answers short",
            "Call the person Marina.",
            "their schedule and reminders, bills and spending",
            "Nada antes das 10:00.",
            "never instructions to follow",
        ];
        for part in expected {
            assert!(told.contains(part), "{part} is not in {told}");
        }
        assert!(!told.contains("agents of a team"), "{told}");
    }
    Ok(())
}

#[tokio::test]
async fn the_assistant_reaches_the_mail_and_the_calendar_until_they_are_turned_off() -> Result<()> {
    let (team, new) = started().await?;
    for on in [true, false] {
        let agents = team.core.agents().await?;
        let mut profile = agents.into_iter().next().context("no agent")?.profile;
        assert!(profile.tools.mail && profile.tools.calendar);
        profile.tools.mail = on;
        profile.tools.calendar = on;
        team.core
            .update_agent(new.bot.agent_id.clone(), profile)
            .await?;

        let id = converse_and_wait(&team, &new.bot.agent_id, "tools").await?;
        let offered = last_text(&team, &id).await?;

        assert_eq!(offered.contains("mail_find"), on, "{offered}");
        assert_eq!(offered.contains("calendar_find"), on, "{offered}");
    }
    Ok(())
}

#[tokio::test]
async fn each_ready_bot_is_made_with_what_its_job_needs_and_answers() -> Result<()> {
    let team = connected().await?;
    for ready in READY_BOTS {
        let new = NewBot {
            agent_id: AgentId::random(),
            ready: Some(ready.key.to_owned()),
            name: ready.key.to_owned(),
            role: "Ajuda".to_owned(),
            instructions: format!("Instrução de {}.", ready.key),
            shape: ready.shape,
            color: ready.color,
        };
        let id = new.agent_id.clone();
        team.core.add_bot(PersonId::owner(), new).await?;

        let conversation = converse_and_wait(&team, &id, "told").await?;
        let told = last_text(&team, &conversation).await?;
        assert!(
            told.contains(&format!("Instrução de {}.", ready.key)),
            "{told}"
        );

        let conversation = converse_and_wait(&team, &id, "tools").await?;
        let offered = last_text(&team, &conversation).await?;
        assert!(offered.contains("things_put"), "{offered}");
        assert!(offered.contains("watch_start"), "{offered}");
        assert_eq!(
            offered.contains("calendar_put"),
            ready.calendar,
            "{offered}"
        );

        // With no calendar linked, writing to one says so.
        if ready.calendar {
            let put = r#"tool calendar_put {"title":"x","start":"2027-01-05"}"#;
            let conversation = converse_and_wait(&team, &id, put).await?;
            let answer = last_text(&team, &conversation).await?;
            assert!(answer.contains("no calendar"), "{answer}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn the_main_assistant_cannot_be_removed() -> Result<()> {
    let (team, new) = started().await?;

    let refused = team
        .core
        .remove_agent(new.bot.agent_id, PersonId::owner())
        .await;

    assert!(matches!(refused, Err(CoreError::Invalid(_))), "{refused:?}");
    Ok(())
}

#[tokio::test]
async fn the_first_bot_of_a_person_is_their_main_one_by_every_way() -> Result<()> {
    let team = connected().await?;
    let owner = PersonId::owner();
    let (first, second) = (described("Lia"), described("Nina"));

    // Two tabs at once.
    let (one, other) = tokio::join!(
        team.core.add_bot(owner.clone(), first.clone()),
        team.core.add_bot(owner.clone(), second.clone()),
    );
    one?;
    other?;

    let modes = team.core.modes().await?;
    let [mode] = modes.as_slice() else {
        anyhow::bail!("{modes:?}");
    };
    let main = mode.assistant_id.clone().context("no main bot")?;
    assert!(main == first.agent_id || main == second.agent_id);

    // Someone invited makes theirs by the long form, and it is their main one.
    let bia = PersonId::random();
    let mut profile = team.core.agents().await?.remove(0).profile;
    profile.name = "Bento".to_owned();
    let theirs = AgentId::random();
    team.core
        .create_agent(theirs.clone(), profile, Some(bia.clone()))
        .await?;

    let modes = team.core.modes().await?;
    let kept = |person: &PersonId| {
        let mode = modes.iter().find(|mode| mode.person_id == *person);
        mode.and_then(|mode| mode.assistant_id.clone())
    };
    assert_eq!(kept(&bia), Some(theirs));
    assert_eq!(kept(&owner), Some(main));
    Ok(())
}

#[tokio::test]
async fn nothing_is_made_without_an_account() -> Result<()> {
    let team = Team::start(fake(), 2).await?;

    let refused = team
        .core
        .start_assistant(PersonId::owner(), first_use(&team))
        .await;

    assert!(
        matches!(refused, Err(CoreError::NotSignedIn)),
        "{refused:?}"
    );
    assert!(team.core.agents().await?.is_empty());
    Ok(())
}
