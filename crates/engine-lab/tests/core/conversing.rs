//! Signs, quotes, side subjects, the name by subject, the suggestion and stopping to say
//! something else.

use anarchy_core::Event;
use anarchy_store::{ConversationId, Engine, Message, MessageId, PersonId, Quote, Sign, TripKind};
use anyhow::{Context, Result};
use engine_lab::{Team, events_until, request};

use super::{
    ask, asked_of_person, busy, converse_and_wait, joined, messages, open, team_of_one, until_done,
};

const QUESTION: &str = "echo Marco o dentista na terça, às 10:30?";

pub(super) async fn last(team: &Team, id: &ConversationId) -> Result<Message> {
    messages(team, id).await?.pop().context("nothing was said")
}

async fn react(
    team: &Team,
    id: &ConversationId,
    message: &MessageId,
    sign: Option<Sign>,
) -> Result<()> {
    let by = PersonId::owner();
    let core = &team.core;
    Ok(core
        .react(id.clone(), message.clone(), by, sign, None)
        .await?)
}

#[tokio::test]
async fn a_yes_to_a_plain_question_is_sent_once_and_other_signs_wait() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, QUESTION).await?;
    let question = last(&team, &id).await?.id;
    let yes = async || {
        let said = Some(request("sim"));
        let by = PersonId::owner();
        let core = &team.core;
        core.react(id.clone(), question.clone(), by, Some(Sign::Yes), said)
            .await
    };
    let mut events = team.core.watch();
    yes().await?;
    until_done(&mut events, &id, &nina).await?;
    let kept = messages(&team, &id).await?;
    let said = &kept.get(2).context("the yes was not sent")?;
    assert_eq!(said.text, "sim");
    assert_eq!(
        said.quotes.first().map(|one| &one.message_id),
        Some(&question)
    );

    // Answered already: the sign is kept and nothing is sent.
    yes().await?;
    react(&team, &id, &question, Some(Sign::No)).await?;
    assert_eq!(messages(&team, &id).await?.len(), kept.len());
    let answer = ask(&team, &id, &nina, "echo e agora").await?;
    assert!(answer.contains("Marked with 👎"), "{answer}");
    // Told once.
    let answer = ask(&team, &id, &nina, "echo e depois").await?;
    assert!(!answer.contains("Marked with"), "{answer}");
    Ok(())
}

#[tokio::test]
async fn a_sign_taken_back_is_not_told_and_two_people_have_their_own() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo pronto").await?;
    let answer = last(&team, &id).await?.id;
    let rui = joined(&team, "Rui").await?;
    react(&team, &id, &answer, Some(Sign::Party)).await?;
    team.core
        .react(id.clone(), answer.clone(), rui, Some(Sign::Think), None)
        .await?;
    let signs = async || -> Result<Vec<Sign>> {
        let kept = messages(&team, &id).await?;
        let message = kept.into_iter().find(|one| one.id == answer);
        let reactions = message.context("not kept")?.reactions;
        Ok(reactions.into_iter().map(|one| one.sign).collect())
    };
    assert_eq!(signs().await?.len(), 2);

    react(&team, &id, &answer, None).await?;
    assert_eq!(signs().await?, [Sign::Think]);
    let next = ask(&team, &id, &nina, "echo oi").await?;
    assert!(!next.contains("Marked with"), "{next}");
    Ok(())
}

#[tokio::test]
async fn a_sign_never_answers_a_request() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "use bash make").await?;
    asked_of_person(&mut events).await?;
    let asking = last(&team, &id).await?.id;
    // Nor is a thumbs up a yes to anything but an e-mail.
    team.core
        .approve_by_sign(id.clone(), asking.clone(), None)
        .await?;
    let said = Some(request("sim"));
    let by = PersonId::owner();
    let refused = team
        .core
        .react(id.clone(), asking, by, Some(Sign::Yes), said)
        .await;
    let why = refused.err().context("a request took a sign")?.to_string();
    assert!(why.contains("its own buttons"), "{why}");
    let kept = open(&team, &id).await?.latest.messages;
    assert!(kept.iter().all(|one| one.reactions.is_empty()));
    assert_eq!(kept.len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_piece_quoted_has_to_be_in_a_message_that_is_there() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo **Hotel** da Aurora é o mais barato").await?;
    let answer = last(&team, &id).await?.id;
    let quoting = |message_id: &MessageId, piece: &str| {
        let mut said = request("echo esse");
        said.quotes = vec![Quote {
            message_id: message_id.clone(),
            piece: piece.to_owned(),
        }];
        said
    };
    for said in [
        quoting(&answer, "Pousada do Porto"),
        // Deleted, or never there.
        quoting(&MessageId::random(), "Hotel"),
    ] {
        assert!(team.core.send(id.clone(), said).await.is_err());
    }
    assert_eq!(messages(&team, &id).await?.len(), 2);

    let mut events = team.core.watch();
    team.core
        .send(id.clone(), quoting(&answer, "Hotel da Aurora"))
        .await?;
    until_done(&mut events, &id, &nina).await?;
    let told = last(&team, &id).await?.text;
    assert!(
        told.contains("Replying to this part of what Nina wrote"),
        "{told}"
    );
    Ok(())
}

#[tokio::test]
async fn a_piece_goes_to_a_side_subject_and_what_it_found_comes_back() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo Passeios em Olinda").await?;
    let answer = last(&team, &id).await?.id;
    let aside = ConversationId::random();
    team.core
        .take_aside(id.clone(), answer, aside.clone())
        .await?;
    // The first thing said there also tells what came before, which is not what was found.
    ask(&team, &aside, &nina, "echo bom dia").await?;
    let found = ask(&team, &aside, &nina, "echo 3 passeios escolhidos").await?;
    let chosen = last(&team, &aside).await?.id;
    team.core.bring_back(aside.clone(), chosen).await?;

    let trips = team
        .core
        .long_view(id.clone(), PersonId::owner())
        .await?
        .trips;
    let kinds: Vec<_> = trips.iter().map(|one| one.kind.clone()).collect();
    assert_eq!(kinds, [TripKind::Left, TripKind::Back]);
    assert!(trips.iter().all(|one| one.conversation_id == aside));
    assert_eq!(
        trips.last().map(|one| one.summary.as_str()),
        Some(found.as_str())
    );
    let told = ask(&team, &id, &nina, "echo então").await?;
    assert!(
        told.contains("Brought back from the side subject"),
        "{told}"
    );
    Ok(())
}

#[tokio::test]
async fn a_conversation_is_named_by_its_subject_once() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "echo retitle isto").await?;
    events_until(
        &mut events,
        |event| matches!(event, Event::Title { title, .. } if title == "Assunto retitulado"),
    )
    .await?;
    team.core
        .rename_conversation(id.clone(), "Meu nome")
        .await?;
    ask(&team, &id, &nina, "echo retitle de novo").await?;
    assert_eq!(open(&team, &id).await?.conversation.title, "Meu nome");
    Ok(())
}

#[tokio::test]
async fn the_name_a_person_gave_stays() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "nap 300 retitle").await?;
    team.core
        .rename_conversation(id.clone(), "Meu nome")
        .await?;
    until_done(&mut events, &id, &nina).await?;
    let team = team.restart().await?;
    assert_eq!(open(&team, &id).await?.conversation.title, "Meu nome");
    Ok(())
}

#[tokio::test]
async fn the_next_thing_to_ask_is_kept_and_never_shows() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let text = "echo Comparei os dois.\n<next>Reserve o mais barato</next>";
    let id = converse_and_wait(&team, &nina, text).await?;
    let answer = last(&team, &id).await?;
    assert_eq!(answer.text.trim_end(), "Comparei os dois.");
    assert_eq!(answer.next.as_deref(), Some("Reserve o mais barato"));
    Ok(())
}

#[tokio::test]
async fn stopping_and_saying_something_else_loses_nothing() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let (mut events, id) = busy(&team, &nina).await?;
    for said in ["echo no meio", "echo já no fim"] {
        team.core
            .stop_and_send(id.clone(), request(said), nina.clone())
            .await?;
        until_done(&mut events, &id, &nina).await?;
        let kept = messages(&team, &id).await?;
        assert!(kept.iter().any(|one| one.text == said), "{said}");
    }
    assert!(!last(&team, &id).await?.open);
    Ok(())
}
