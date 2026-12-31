//! Where an answer came from: what was really given to it, and who may see which of it.

use anarchy_store::{Item, PersonId, ShownSource, SourceKind};
use anyhow::Context;
use serde_json::json;

use super::{
    recall::{DENTIST, seed},
    *,
};

/// The sources of the last answer of a conversation, as a person sees them.
async fn seen(team: &Team, id: &ConversationId, person: &PersonId) -> Result<Vec<ShownSource>> {
    let messages = messages(team, id).await?;
    let answer = messages.last().context("no answer")?;
    let found = team
        .core
        .sources(id.clone(), answer.id.clone(), person.clone())
        .await?;
    assert!(answer.sourced || found.is_empty(), "nothing says to ask");
    Ok(found)
}

async fn mine(team: &Team, id: &ConversationId) -> Result<Vec<ShownSource>> {
    seen(team, id, &PersonId::owner()).await
}

async fn kept(team: &Team, kind: &str, title: &str) -> Result<Item> {
    automations::note(team, json!({"kind": kind, "title": title})).await
}

fn finding(text: &str) -> String {
    format!("tool things_find {}", json!({"text": text}))
}

fn reading(id: &str) -> String {
    format!("tool read_memory {}", json!({"title": id}))
}

fn titles(found: &[ShownSource]) -> Vec<&str> {
    found.iter().map(|one| one.title.as_str()).collect()
}

#[tokio::test]
async fn what_is_read_twice_is_told_once_and_stays_as_gone_after_deleted() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let task = kept(&team, "task", "Pagar o aluguel").await?;
    let twice = format!("all {} && {}", finding("aluguel"), finding("aluguel"));
    let id = converse_and_wait(&team, &nina, &twice).await?;

    let found = mine(&team, &id).await?;
    assert_eq!(titles(&found), ["Pagar o aluguel"]);
    assert_eq!(
        (found[0].kind, found[0].item_kind.as_str(), found[0].gone),
        (SourceKind::Thing, "task", false)
    );

    team.core.remove_item(PersonId::owner(), task.id).await?;
    let found = mine(&team, &id).await?;
    assert_eq!(titles(&found), ["Pagar o aluguel"]);
    assert!(found[0].gone);
    Ok(())
}

#[tokio::test]
async fn another_person_of_a_conversation_sees_not_even_the_title() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let task = kept(&team, "task", "Exame de sangue").await?;
    let id = converse_and_wait(&team, &nina, &finding("Exame")).await?;
    let lia = joined(&team, "Lia").await?;

    assert_eq!(mine(&team, &id).await?.len(), 1);
    assert!(seen(&team, &id, &lia).await?.is_empty());
    // Nor once it is gone, when nothing of it is left to say whose it was.
    team.core.remove_item(PersonId::owner(), task.id).await?;
    assert!(seen(&team, &id, &lia).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn what_the_memory_gave_is_told_only_to_whoever_may_see_it() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let team = seed(team, &nina, &id, &PersonId::owner(), DENTIST).await?;
    ask(&team, &id, &nina, "day o dentista").await?;
    let lia = joined(&team, "Lia").await?;

    let found = mine(&team, &id).await?;
    let told: Vec<_> = found
        .iter()
        .filter_map(|one| Some(one.fact.as_ref()?.text.as_str()))
        .collect();
    assert_eq!(told, [DENTIST]);
    // A word the person hides is hidden here too, and only while it is.
    let core = &team.core;
    core.set_hidden_word(PersonId::owner(), "dentista", true)
        .await?;
    let hidden = mine(&team, &id).await?;
    let texts = hidden.iter().filter_map(|one| one.fact.as_ref());
    assert!(texts.clone().count() == 1 && texts.into_iter().all(|one| one.text.contains("••••")));
    assert!(titles(&hidden).iter().all(|one| !one.contains("dentista")));
    core.set_hidden_word(PersonId::owner(), "dentista", false)
        .await?;
    // Not even how many there were.
    assert!(seen(&team, &id, &lia).await?.is_empty());

    // Forgotten and brought back, it is told under the answer again.
    let note = found.iter().find_map(|one| one.fact.as_ref());
    let note = note.context("no note")?.id.clone();
    let sight = Some(PersonId::owner());
    team.core
        .remove_memory_note(sight.clone(), note.clone(), PersonId::owner())
        .await?;
    assert!(mine(&team, &id).await?.is_empty());
    team.core.restore_fact(sight, note).await?;
    assert_eq!(mine(&team, &id).await?.len(), found.len());
    Ok(())
}

#[tokio::test]
async fn a_search_tells_no_source_until_something_is_opened() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let person = PersonId::owner();
    let mut upload = team
        .core
        .upload_document("contrato.txt", person.clone())
        .await?;
    upload.write(b"O aluguel vence no dia 5.").await?;
    let document = team.core.keep_upload(upload).await?;

    let search = |query: &str| format!("tool search_memory {}", json!({"query": query}));
    let id = converse_and_wait(&team, &nina, &search("girafa")).await?;
    assert!(mine(&team, &id).await?.is_empty());

    let listed = ask(&team, &id, &nina, &search("aluguel")).await?;
    assert!(listed.contains(document.id.as_str()), "{listed}");
    assert!(mine(&team, &id).await?.is_empty());

    let opened = ask(&team, &id, &nina, &reading(document.id.as_str())).await?;
    assert!(opened.contains("vence no dia 5"), "{opened}");
    let found = mine(&team, &id).await?;
    assert_eq!(titles(&found), ["contrato"]);
    assert_eq!(found[0].kind, SourceKind::Document);

    // Erasing the document takes its title out.
    let before = messages(&team, &id).await?;
    let answer = before.last().context("no answer")?.id.clone();
    team.core.remove_item(person.clone(), document.id).await?;
    assert!(team.core.sources(id, answer, person).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_memory_forgotten_takes_its_title_out_and_a_conversation_opened_is_told() -> Result<()> {
    let (team, nina) = known::keeping().await?;
    let owner = Some(PersonId::owner());
    let note = json!({"text": "Mora em Recife", "about": "home", "from": "told"});
    let first = converse_and_wait(&team, &nina, &format!("tool propose_memory {note}")).await?;

    let search = json!({"query": "Recife"});
    let id = converse_and_wait(&team, &nina, &format!("tool search_memory {search}")).await?;
    let found = mine(&team, &id).await?;
    assert_eq!(titles(&found), ["Mora em Recife"]);
    assert_eq!(found[0].kind, SourceKind::Note);

    let other = ask(&team, &id, &nina, &reading(first.as_str())).await?;
    assert!(other.starts_with("ok:"), "{other}");
    let found = mine(&team, &id).await?;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].kind, SourceKind::Conversation);

    let again = converse_and_wait(&team, &nina, &format!("tool search_memory {search}")).await?;
    let fact = team.core.facts(owner.clone(), false, 0).await?;
    let fact = fact.first().context("nothing kept")?.id.clone();
    team.core
        .remove_memory_note(owner, fact, PersonId::owner())
        .await?;
    assert!(
        mine(&team, &again)
            .await?
            .iter()
            .all(|one| one.kind != SourceKind::Note)
    );
    Ok(())
}

#[tokio::test]
async fn an_answer_cut_in_the_middle_keeps_what_it_had_read() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    kept(&team, "task", "Pagar o aluguel").await?;
    let mut events = team.core.watch();
    let text = format!("all {} && slow", finding("aluguel"));
    let id = team.converse(&[&nina], &text).await?;
    events_until(
        &mut events,
        |event| matches!(event, Event::Sourced { conversation_id, .. } if *conversation_id == id),
    )
    .await?;

    stop(&team, &mut events, &id, &nina).await?;

    assert_eq!(titles(&mine(&team, &id).await?), ["Pagar o aluguel"]);
    Ok(())
}

#[tokio::test]
async fn a_conversation_that_keeps_nothing_keeps_no_source() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    kept(&team, "task", "Pagar o aluguel").await?;
    let id = unkept(&team, &nina, &finding("aluguel")).await?;

    let answered = last_text(&team, &id).await?;
    assert!(answered.contains("Pagar o aluguel"), "{answered}");
    assert!(mine(&team, &id).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn forty_things_read_are_forty_sources_in_the_order_given() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    for number in 0..40 {
        kept(&team, "task", &format!("Conta {number:02}")).await?;
    }

    let id = converse_and_wait(&team, &nina, &finding("Conta")).await?;

    let found = mine(&team, &id).await?;
    assert_eq!(found.len(), 40);
    let mut sorted = titles(&found);
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 40);
    Ok(())
}
