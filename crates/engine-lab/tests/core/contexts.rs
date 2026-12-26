//! Another conversation taken as context: only one the person sees, read by the bot when asked,
//! and checked again at each reading.

use anarchy_core::Request;
use anarchy_store::{AgentId, ConversationId, PersonId, Picked, UseKind};
use anyhow::{Result, ensure};
use engine_lab::{Team, request};

use super::{ask, converse_and_wait, joined, messages, send_and_wait, team_of_two, until_done};

fn taking(text: &str, there: &str) -> Request {
    Request {
        uses: vec![Picked {
            kind: UseKind::Conversation,
            id: there.to_owned(),
            name: "what who sends calls it is not believed".to_owned(),
        }],
        ..request(text)
    }
}

fn reading(there: &ConversationId) -> String {
    format!(r#"tool read_memory {{"title":"{there}"}}"#)
}

async fn take(team: &Team, here: &ConversationId, agent: &AgentId, asked: Request) -> Result<()> {
    let mut events = team.core.watch();
    team.core.send(here.clone(), asked).await?;
    until_done(&mut events, here, agent).await
}

#[tokio::test]
async fn a_conversation_taken_as_context_is_read_by_a_bot_that_was_not_in_it() -> Result<()> {
    let (team, nina, ivo) = team_of_two(2).await?;
    let there = converse_and_wait(&team, &ivo, "O combinado é sexta").await?;
    let here = converse_and_wait(&team, &nina, "Bom dia").await?;

    // Not taken yet: a bot reads only what it was in.
    let said = ask(&team, &here, &nina, &reading(&there)).await?;
    ensure!(!said.contains("sexta"), "{said}");

    take(
        &team,
        &here,
        &nina,
        taking("Veja aquela", &there.to_string()),
    )
    .await?;
    let sent = messages(&team, &here).await?;
    let picked = sent.iter().rev().find_map(|message| message.uses.first());
    ensure!(
        picked.is_some_and(|picked| picked.name.contains("combinado")),
        "{picked:?}"
    );

    let said = ask(&team, &here, &nina, &reading(&there)).await?;
    ensure!(said.contains("O combinado é sexta"), "{said}");

    // Deleted after it was taken: it waits in the bin, where no bot reads and nobody takes it.
    team.core
        .remove_conversation(there.clone(), PersonId::owner())
        .await?;
    let said = ask(&team, &here, &nina, &reading(&there)).await?;
    ensure!(!said.contains("sexta"), "{said}");
    let refused = team.core.send(here, taking("De novo", &there.to_string()));
    ensure!(refused.await.is_err(), "a deleted conversation was taken");
    Ok(())
}

#[tokio::test]
async fn what_a_person_does_not_see_is_neither_taken_nor_read_for_them() -> Result<()> {
    let (team, nina, ivo) = team_of_two(2).await?;
    let here = converse_and_wait(&team, &nina, "Bom dia").await?;
    let marina = joined(&team, "Marina").await?;
    let theirs = ConversationId::random();
    let asked = Request {
        by: Some(marina.clone()),
        ..request("Meu segredo é azul")
    };
    let mut events = team.core.watch();
    let project = team.project_id.clone();
    team.core
        .create_conversation(theirs.clone(), project, vec![ivo.clone()], asked)
        .await?;
    until_done(&mut events, &theirs, &ivo).await?;
    // A name of its own, so that the name and what is inside are told apart.
    team.core
        .rename_conversation(theirs.clone(), "Plano de Marina")
        .await?;

    // The owner does not see it, so neither an id of it nor of nothing is taken.
    for there in [theirs.to_string(), ConversationId::random().to_string()] {
        let refused = team.core.send(here.clone(), taking("Veja", &there)).await;
        ensure!(refused.is_err(), "taken: {there}");
    }

    // Marina takes their own into a conversation of everybody: it is still read only for them.
    let asked = Request {
        by: Some(marina),
        ..taking("Veja a minha", &theirs.to_string())
    };
    take(&team, &here, &nina, asked).await?;
    // Who else is in the conversation is told its name, and nothing that was said in it.
    let sent = messages(&team, &here).await?;
    let picked = sent.iter().rev().find_map(|message| message.uses.first());
    ensure!(
        picked.is_some_and(|picked| picked.name == "Plano de Marina"),
        "{picked:?}"
    );
    ensure!(
        !sent.iter().any(|message| message.text.contains("azul")),
        "{sent:?}"
    );
    // What Marina wrote is read first: the tool is taken from a message read by itself.
    send_and_wait(&team, &here, &nina, "oi").await?;
    let said = ask(&team, &here, &nina, &reading(&theirs)).await?;
    ensure!(said.contains(": ") && !said.contains("azul"), "{said}");
    Ok(())
}
