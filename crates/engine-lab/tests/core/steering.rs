//! Telling an agent something while it answers, and who answers when nobody is named.

use anarchy_core::Event;
use anarchy_store::{AgentId, Chosen, ConversationId, Engine, Message, MessageId, Why};
use anyhow::{Context, Result};
use engine_lab::{Team, request};
use tokio::sync::broadcast::Receiver;

use super::{
    ENGINES, ask, messages, permissions::verdicts, team_of_one, until_done, until_stopped,
    until_text,
};

/// A conversation with an agent that is in the middle of answering `first`.
async fn answering(
    team: &Team,
    agent: &AgentId,
    first: &str,
) -> Result<(Receiver<Event>, ConversationId)> {
    let mut events = team.core.watch();
    let id = team.converse(&[agent], first).await?;
    until_text(&mut events, &id).await?;
    Ok((events, id))
}

/// Says something to the agent, and returns the id it goes by.
pub(super) async fn tell(
    team: &Team,
    id: &ConversationId,
    agent: &AgentId,
    text: &str,
) -> Result<MessageId> {
    let said = request(text);
    let message_id = said.id.clone();
    team.core.steer(id.clone(), said, agent.clone()).await?;
    Ok(message_id)
}

fn texts(messages: &[Message]) -> Vec<&str> {
    messages
        .iter()
        .map(|message| message.text.as_str())
        .collect()
}

#[tokio::test]
async fn what_is_said_during_an_answer_is_read_and_answered_below() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let (mut events, id) = answering(&team, &nina, "hear").await?;

        let said = tell(&team, &id, &nina, "mais isto").await?;
        until_done(&mut events, &id, &nina).await?;

        let kept = messages(&team, &id).await?;
        assert_eq!(
            texts(&kept),
            ["hear", "waiting ", "mais isto", "mais isto"],
            "{engine:?}"
        );
        let read = kept.iter().find(|message| message.id == said);
        assert_eq!(
            read.and_then(|message| message.read_by.as_ref()),
            Some(&nina)
        );
        // Its session holds it, so it is not told again.
        assert_eq!(ask(&team, &id, &nina, "vejamos").await?, "ok", "{engine:?}");
        team.core.shutdown().await;
    }
    Ok(())
}

#[tokio::test]
async fn what_is_not_read_in_time_waits_its_turn() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let (mut events, id) = answering(&team, &nina, "deaf").await?;

        tell(&team, &id, &nina, "echo depois").await?;
        until_done(&mut events, &id, &nina).await?;

        let kept = messages(&team, &id).await?;
        // The blank line is where the fake tool stopped to work between its words.
        let said: Vec<String> = texts(&kept).into_iter().map(verdicts).collect();
        assert_eq!(
            said,
            ["deaf", "waiting done", "echo depois", "depois"],
            "{engine:?}"
        );
        assert!(kept.iter().all(|message| message.read_by.is_none()));
        team.core.shutdown().await;
    }
    Ok(())
}

#[tokio::test]
async fn what_was_not_read_is_not_lost_by_a_restart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    // It never uses a tool, so the line is still to be written when the server goes down.
    let (_, id) = answering(&team, &nina, "slow").await?;
    tell(&team, &id, &nina, "echo depois").await?;

    let team = team.restart().await?;

    let mut events = team.core.watch();
    // The answer that goes on after the restart takes it in: the words are the person's too.
    let kept = messages(&team, &id).await?;
    let answered = |last: &Message| last.agent_id.is_some() && last.text.contains("depois");
    if !kept.last().is_some_and(answered) {
        until_done(&mut events, &id, &nina).await?;
    }
    assert_eq!(messages(&team, &id).await?.len(), 4);
    Ok(())
}

#[tokio::test]
async fn another_agent_is_told_what_was_said() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let (mut events, id) = answering(&team, &nina, "hear").await?;
    tell(&team, &id, &nina, "o segredo").await?;
    until_done(&mut events, &id, &nina).await?;

    let answer = ask(&team, &id, &ivo, "@Ivo veja").await?;

    assert!(answer.contains("o segredo"), "{answer}");
    Ok(())
}

#[tokio::test]
async fn the_words_choose_who_answers_and_the_choice_can_be_changed() -> Result<()> {
    let team = Team::start(super::fake(), 4).await?;
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            "Escreve o servidor".clone_into(&mut profile.role);
        })
        .await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina, &ivo], "echo oi").await?;
    until_done(&mut events, &id, &nina).await?;
    let chosen_for = async |text: &str| -> Result<(MessageId, Option<Chosen>)> {
        let message = messages(&team, &id).await?;
        let message = message.into_iter().find(|message| message.text == text);
        let message = message.context("not kept")?;
        Ok((message.id, message.answered))
    };

    ask(&team, &id, &ivo, "echo quem revisa").await?;
    let chosen = |why| {
        Some(Chosen {
            agent_id: ivo.clone(),
            why,
        })
    };
    assert_eq!(chosen_for("echo quem revisa").await?.1, chosen(Why::Role));
    ask(&team, &id, &ivo, "echo obrigado").await?;
    let (message_id, answered) = chosen_for("echo obrigado").await?;
    assert_eq!(answered, chosen(Why::Last));

    let mut events = team.core.watch();
    team.send(&id, "slow").await?;
    until_text(&mut events, &id).await?;
    let (slow, _) = chosen_for("slow").await?;
    team.core.reassign(id.clone(), slow, nina.clone()).await?;
    until_stopped(&mut events, &id, &ivo).await?;
    until_done(&mut events, &id, &nina).await?;

    assert_eq!(chosen_for("slow").await?.1, None);
    // Only a choice of the server can be changed, and once.
    let asked = messages(&team, &id).await?.len();
    team.core.reassign(id.clone(), message_id, ivo).await?;
    assert_eq!(messages(&team, &id).await?.len(), asked);
    Ok(())
}

#[tokio::test]
async fn an_answer_stopped_keeps_what_was_said_for_later() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let (mut events, id) = answering(&team, &nina, "slow").await?;
    tell(&team, &id, &nina, "guarde isto").await?;

    team.core.stop(id.clone(), nina.clone()).await?;
    until_stopped(&mut events, &id, &nina).await?;
    // Not restarted by itself.
    assert_eq!(messages(&team, &id).await?.len(), 3);

    let answer = ask(&team, &id, &nina, "e agora").await?;
    assert!(answer.contains("guarde isto"), "{answer}");
    Ok(())
}
