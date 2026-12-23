//! A long conversation: where one stopped, and a message of another subject taken apart.

use anarchy_core::Event;
use anarchy_store::{AgentId, ConversationId, Engine, MessageId, PersonId};
use anyhow::{Context, Result};
use engine_lab::{Team, events_until, request};
use rusqlite::Connection;

use super::{
    converse_and_wait,
    cost::{restless, spent_past},
    messages, send_and_wait, team_of_one, until_done,
};

const HOUR: i64 = 60 * 60 * 1000;
const OTHER: &str = "Preciso renovar a carteira de motorista mês que vem";

/// As if everything had been said that long ago.
fn age(team: &Team, by: i64) -> Result<()> {
    let database = Connection::open(team.database())?;
    database.execute("UPDATE messages SET at = at - ?1", [by])?;
    Ok(())
}

#[tokio::test]
async fn coming_back_after_days_is_told_where_one_stopped() -> Result<()> {
    let (team, nina) = restless("Nina", 100).await?;
    let id = converse_and_wait(&team, &nina, "big 50000").await?;
    let turn = team.core.spending(None).await?.used_usd;
    spent_past(&team, turn).await?;

    let view = team.core.long_view(id.clone(), PersonId::owner()).await?;
    assert_eq!(view.recap, None, "it has not been days");
    age(&team, 4 * 24 * HOUR)?;
    let view = team.core.long_view(id, PersonId::owner()).await?;
    let recap = view.recap.context("nothing is told")?;
    assert_eq!(
        recap.text,
        "You chose the hotel. The transfer is still open."
    );
    Ok(())
}

/// Sends what was typed hours after a conversation of twenty messages, and waits for the offer.
async fn offered() -> Result<(Team, AgentId, ConversationId, MessageId)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    for _ in 0..9 {
        send_and_wait(&team, &id, &nina, "echo oi").await?;
    }
    age(&team, 7 * HOUR)?;
    let message = request(OTHER);
    let held = message.id.clone();
    team.core.send_typed(id.clone(), message).await?;
    let view = team.core.long_view(id.clone(), PersonId::owner()).await?;
    assert_eq!(view.offer.as_ref(), Some(&held));
    Ok((team, nina, id, held))
}

#[tokio::test]
async fn another_subject_waits_and_is_answered_only_where_it_goes() -> Result<()> {
    let (team, nina, from, held) = offered().await?;
    let before = messages(&team, &from).await?;
    let mut events = team.core.watch();
    let to = ConversationId::random();
    for _ in 0..2 {
        let person = PersonId::owner();
        team.core
            .separate(from.clone(), held.clone(), to.clone(), person)
            .await?;
    }
    until_done(&mut events, &to, &nina).await?;

    assert_eq!(messages(&team, &from).await?.len(), before.len() - 1);
    let there = messages(&team, &to).await?;
    assert_eq!(there.len(), 2, "the message and one answer: {there:?}");
    let view = team.core.long_view(to, PersonId::owner()).await?;
    assert_eq!(view.from.map(|(id, _)| id), Some(from));
    Ok(())
}

#[tokio::test]
async fn going_on_here_answers_here_and_it_is_never_offered_again() -> Result<()> {
    let (team, nina, id, held) = offered().await?;
    let mut events = team.core.watch();
    team.core
        .keep_here(id.clone(), held.clone(), PersonId::owner())
        .await?;
    until_done(&mut events, &id, &nina).await?;
    age(&team, 7 * HOUR)?;
    let mut events = team.core.watch();
    let again = request("Quero comprar um presente de aniversário bonito");
    team.core.send_typed(id.clone(), again).await?;
    events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;
    let view = team.core.long_view(id, PersonId::owner()).await?;
    assert_eq!(view.offer, None);
    Ok(())
}
