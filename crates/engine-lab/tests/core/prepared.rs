//! Bots that prepare themselves, and memory: the questions and the study before a bot begins, its
//! trials, the bot offered for what keeps being asked, a skill for everyone, what another changed
//! in a memory, and what a group knows.

use std::time::Duration;

use anarchy_core::{Studied, StudyText};
use anarchy_store::Sight;

use super::assistant::started;
use super::skills::draft;
use super::*;

fn owner() -> Sight {
    Some(PersonId::owner())
}

#[tokio::test]
async fn a_new_bot_is_asked_about_and_nothing_is_made() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let asked = team
        .core
        .questions_for(
            PersonId::owner(),
            Engine::Claude,
            "sonnet".to_owned(),
            "Lia",
            "Cuidar da agenda",
        )
        .await?;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].options, ["Só eu", "A casa"]);
    assert_eq!(team.core.agents().await?.len(), 1, "asking made a bot");
    Ok(())
}

#[tokio::test]
async fn what_a_bot_studied_waits_for_the_person() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let given = Studied {
        pages: Vec::new(),
        files: vec![StudyText {
            name: "escola.txt".to_owned(),
            text: "A escola fecha às 17h30".to_owned(),
        }],
    };
    let learnt = team
        .core
        .study(
            PersonId::owner(),
            nina.clone(),
            team.project_id.clone(),
            given,
        )
        .await?;

    assert_eq!(learnt.sentences, ["A escola fecha às 17h30"]);
    let memory = team.core.memory(team.project_id.clone(), owner()).await?;
    assert_eq!(memory.proposals.len(), 1);
    assert!(team.core.memory_notes(nina, owner()).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_trial_keeps_the_answer_before_and_makes_no_conversation() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let asked = vec![("Que horas?".to_owned(), "17h".to_owned())];
    team.core
        .put_trials(PersonId::owner(), nina.clone(), asked)
        .await?;
    let run = || {
        team.core
            .run_trials(PersonId::owner(), nina.clone(), team.project_id.clone())
    };
    let first = run().await?.trials.remove(0);
    assert_eq!(first.answer.as_deref(), Some("answered: Que horas?"));
    assert_eq!(first.former, None);
    let second = run().await?.trials.remove(0);
    assert_eq!(second.former, first.answer);
    Ok(())
}

/// Says something as typed, in a conversation that already began, and waits for the answer.
async fn typed(team: &Team, id: &ConversationId, agent: &AgentId, text: &str) -> Result<()> {
    let mut events = team.core.watch();
    team.core.send_typed(id.clone(), request(text)).await?;
    answered_anew(&mut events, id, agent).await
}

#[tokio::test]
async fn what_keeps_being_asked_offers_a_bot_once() -> Result<()> {
    let (team, new) = started().await?;
    let (id, main) = (new.conversation_id, new.bot.agent_id);
    for _ in 0..4 {
        typed(&team, &id, &main, "preço de mercado do tomate").await?;
    }
    // Looked at apart from the message itself.
    let offer = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(offer) = team.core.bot_offer(PersonId::owner(), id.clone()).await? {
                return anyhow::Ok(offer);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await??;
    assert_eq!(offer.times, 4);

    team.core
        .answer_bot_offer(PersonId::owner(), offer.id)
        .await?;
    typed(&team, &id, &main, "preço de mercado do tomate").await?;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(team.core.bot_offer(PersonId::owner(), id).await?, None);
    Ok(())
}

#[tokio::test]
async fn a_skill_for_everyone_is_also_of_the_bots_that_come() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let skill = draft("Pix", "texto", &[]);
    team.core.save_skill(skill.clone(), None).await?;
    team.core
        .share_skill(skill.id.clone(), Vec::new(), true)
        .await?;

    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let id = converse_and_wait(&team, &ivo, "told").await?;
    let told = last_text(&team, &id).await?;
    assert!(told.contains("- Pix:"), "{told}");
    assert!(team.core.skill_users(skill.id).await?.everyone);
    Ok(())
}

/// A group of Nina and Ivo where Nina has not spoken yet, so that what she is told is of now.
async fn a_group() -> Result<(Team, AgentId, ConversationId)> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let group = ConversationId::random();
    let mut events = team.core.watch();
    team.core
        .create_conversation(
            group.clone(),
            team.project_id.clone(),
            vec![nina.clone(), ivo.clone()],
            request("@Ivo echo oi"),
        )
        .await?;
    until_done(&mut events, &group, &ivo).await?;
    Ok((team, nina, group))
}

#[tokio::test]
async fn what_a_group_knows_is_told_only_in_it() -> Result<()> {
    let (team, nina, group) = a_group().await?;
    team.core
        .put_group_fact(group.clone(), PersonId::owner(), None, "A feira é sábado")
        .await?;

    let told = ask(&team, &group, &nina, "@Nina beside").await?;
    assert!(told.contains("A feira é sábado"), "{told}");

    let alone = converse_and_wait(&team, &nina, "told").await?;
    assert!(!last_text(&team, &alone).await?.contains("A feira é sábado"));
    Ok(())
}

#[tokio::test]
async fn what_another_changed_of_a_group_waits_for_who_wrote_it() -> Result<()> {
    let (team, _, group) = a_group().await?;
    let core = &team.core;
    core.put_group_fact(group.clone(), PersonId::owner(), None, "Reunião às 9")
        .await?;
    let bia = joined(&team, "Bia").await?;
    let fact = core.group_facts(group.clone()).await?.remove(0);
    let id = Some(fact.id.clone());

    core.put_group_fact(group.clone(), bia.clone(), id, "Reunião às 10")
        .await?;
    let kept = core.group_facts(group.clone()).await?.remove(0);
    assert_eq!((kept.text.as_str(), kept.waiting), ("Reunião às 9", true));
    let asked = core.note_changes(PersonId::owner()).await?;
    assert_eq!(asked[0].after.as_deref(), Some("Reunião às 10"));

    // Who asked may not say yes to it.
    core.answer_note_change(bia.clone(), fact.id.clone(), true)
        .await?;
    assert_eq!(
        core.group_facts(group.clone()).await?[0].text,
        "Reunião às 9"
    );
    core.answer_note_change(PersonId::owner(), fact.id.clone(), true)
        .await?;
    assert_eq!(
        core.group_facts(group.clone()).await?[0].text,
        "Reunião às 10"
    );

    // Taking it away waits too, and a no keeps it.
    core.remove_group_fact(group.clone(), bia, fact.id.clone())
        .await?;
    core.answer_note_change(PersonId::owner(), fact.id, false)
        .await?;
    let kept = core.group_facts(group).await?.remove(0);
    assert_eq!((kept.text.as_str(), kept.waiting), ("Reunião às 10", false));
    Ok(())
}
