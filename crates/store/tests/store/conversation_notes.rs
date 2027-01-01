//! Votes, the summary a person corrects, the notes of a subject and the picture of a page.

use anarchy_store::{
    Browser, BrowserId, Card, Invitation, InvitationId, Notes, PersonId, Role, VoteId, VoteRules,
    VoteTally,
};

use super::*;

/// Puts Bia in the house, and says who she is.
async fn bia(store: &Store) -> Result<PersonId> {
    let invitation = Invitation {
        id: InvitationId::random(),
        label: "Bia".to_owned(),
        role: Role::Member,
        conversation_id: None,
        ends_at: 100,
        places: 1,
        used: 0,
    };
    store.add_invitation(invitation, [1; 32], 0).await?;
    let browser = Browser {
        id: BrowserId::random(),
        name: "Firefox".to_owned(),
        seen_at: 5,
        person_id: PersonId::random(),
        extension: false,
        anywhere: false,
    };
    let person = browser.person_id.clone();
    let entered = store
        .accept_invitation([1; 32], "Bia".to_owned(), [2; 32], browser, 0)
        .await?;
    ensure!(entered, "the invitation let nobody in");
    Ok(person)
}

fn rules(secret: bool, several: bool) -> VoteRules {
    VoteRules {
        question: "Que horas saímos?".to_owned(),
        options: vec!["7:00".to_owned(), "9:00".to_owned()],
        several,
        secret,
        ends_at: 1_000,
    }
}

async fn opened(fixture: &Fixture, rules: VoteRules) -> Result<VoteId> {
    let id = VoteId::random();
    let conversation = fixture.conversation.id.clone();
    let new = fixture
        .store
        .open_vote(conversation, message(&rules.question), id.clone(), rules)
        .await?;
    ensure!(new, "the vote was not kept");
    Ok(id)
}

async fn cast(fixture: &Fixture, id: &VoteId, person: &PersonId, choices: &[u32]) -> Result<()> {
    let conversation = fixture.conversation.id.clone();
    let choices = choices.to_vec();
    Ok(fixture
        .store
        .cast_vote(conversation, id.clone(), person.clone(), choices, 20)
        .await?)
}

async fn tally(fixture: &Fixture, id: &VoteId, person: Option<PersonId>) -> Result<VoteTally> {
    let conversation = fixture.conversation.id.clone();
    Ok(fixture
        .store
        .vote(conversation, id.clone(), person, 20)
        .await?)
}

/// (votes, mine, names) of each choice.
fn counted(tally: &VoteTally) -> Vec<(u32, bool, Vec<String>)> {
    tally
        .choices
        .iter()
        .map(|one| (one.votes, one.mine, one.names.clone()))
        .collect()
}

#[tokio::test]
async fn a_secret_vote_counts_and_never_names_who_voted() -> Result<()> {
    let fixture = Fixture::new().await?;
    let other = bia(&fixture.store).await?;
    for secret in [false, true] {
        let id = opened(&fixture, rules(secret, false)).await?;
        cast(&fixture, &id, &other, &[0]).await?;
        cast(&fixture, &id, &PersonId::owner(), &[1]).await?;
        // Changing is what is left, not one more.
        cast(&fixture, &id, &PersonId::owner(), &[0]).await?;

        let mine = tally(&fixture, &id, Some(PersonId::owner())).await?;
        let names = if secret {
            Vec::new()
        } else {
            vec!["Bia".to_owned()]
        };
        assert_eq!(counted(&mine), [(2, true, names), (0, false, Vec::new())]);
        // A bot is told the same, with nobody as its own.
        let bots = tally(&fixture, &id, None).await?;
        let told = bots.choices[0].names.iter().any(|name| name == "Bia");
        assert_eq!((bots.choices[0].votes, told), (2, !secret));
        let latest = fixture
            .store
            .latest_votes(fixture.conversation.id.clone(), 20)
            .await?;
        assert_eq!(latest.first(), Some(&bots));
    }
    Ok(())
}

#[tokio::test]
async fn a_vote_takes_what_it_allows_until_it_ends() -> Result<()> {
    let fixture = Fixture::new().await?;
    let one = opened(&fixture, rules(false, false)).await?;
    let owner = PersonId::owner();
    assert!(cast(&fixture, &one, &owner, &[0, 1]).await.is_err());
    assert!(cast(&fixture, &one, &owner, &[2]).await.is_err());
    let several = opened(&fixture, rules(false, true)).await?;
    cast(&fixture, &several, &owner, &[0, 1]).await?;
    let all = tally(&fixture, &several, Some(owner.clone())).await?;
    assert_eq!(all.choices.iter().filter(|one| one.mine).count(), 2);
    cast(&fixture, &several, &owner, &[]).await?;
    let none = tally(&fixture, &several, Some(owner.clone())).await?;
    assert!(none.choices.iter().all(|one| one.votes == 0));
    // At its end it takes no more.
    let conversation = fixture.conversation.id.clone();
    let late = fixture
        .store
        .cast_vote(conversation.clone(), one.clone(), owner, vec![0], 1_000)
        .await;
    assert!(late.is_err());
    let shown = fixture.store.vote(conversation, one.clone(), None, 1_000);
    assert!(shown.await?.closed);
    Ok(())
}

#[tokio::test]
async fn a_vote_is_a_message_that_asks_no_bot_and_a_bot_puts_one_under_its_answer() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let id = VoteId::random();
    let put = fixture
        .store
        .put_vote(turn.id, id.clone(), rules(false, false))
        .await?;
    let (_, message_id, card) = put.context("no vote under the answer")?;
    assert_eq!(message_id, turn.answer.id);
    assert_eq!(card.vote, Some(id.clone()));
    // Buttons put afterwards leave the vote where it is.
    let buttons = Card {
        proposal: true,
        ..Card::default()
    };
    let put = fixture.store.put_message_card(turn.id, &buttons).await?;
    let kept = put.context("no card")?.2;
    assert_eq!((kept.proposal, kept.vote), (true, Some(id)));
    fixture.finish(&turn, done("Abri a votação.")).await?;

    opened(&fixture, rules(false, false)).await?;
    assert!(fixture.next().await?.is_none(), "a vote asks nobody");
    Ok(())
}

async fn summarized(fixture: &Fixture, own: &str, used_at: i64) -> Result<()> {
    let notes = Notes {
        own: own.to_owned(),
        recap: None,
    };
    let id = fixture.conversation.id.clone();
    fixture
        .store
        .keep_summary(
            id,
            fixture.nina.clone(),
            used_at,
            Some(notes),
            Usage::default(),
        )
        .await?;
    Ok(())
}

#[tokio::test]
async fn what_the_person_wrote_over_a_summary_stays_through_the_next_one() -> Result<()> {
    let fixture = Fixture::new().await?;
    let conversation = fixture.conversation.id.clone();
    let owner = PersonId::owner();
    let none = fixture
        .store
        .summary(conversation.clone(), owner.clone())
        .await?;
    assert_eq!(none, None);
    let turn = fixture.started().await?;
    fixture.finish(&turn, done("feito")).await?;
    summarized(&fixture, "O voo sai dia 8.", 20).await?;

    let right = "O voo sai dia 9.".to_owned();
    fixture
        .store
        .correct_summary(conversation.clone(), owner.clone(), right.clone())
        .await?;
    let shown = fixture
        .store
        .summary(conversation.clone(), owner.clone())
        .await?;
    assert_eq!(shown.map(|one| one.text), Some(right.clone()));
    let other = fixture
        .store
        .summary(conversation.clone(), PersonId::random())
        .await?;
    assert_eq!(other, None, "it is of who it was made for");

    // The session begins anew from what the person wrote, and the next summary adds to it.
    fixture.send("e o hotel?", &fixture.nina).await?;
    let turn = fixture.started().await?;
    assert_eq!(turn.session, None);
    let notes = turn.recalled.as_ref().map(|one| one.notes.clone());
    let notes = notes.context("nothing is recalled")?;
    assert!(
        notes.contains(&right) && !notes.contains("dia 8"),
        "{notes}"
    );
    fixture.finish(&turn, done("visto")).await?;
    summarized(&fixture, "O hotel é perto da praia.", 20).await?;
    let shown = fixture.store.summary(conversation, owner).await?;
    let text = shown.context("no summary")?.text;
    assert!(text.starts_with(&right), "{text}");
    assert!(text.ends_with("perto da praia."), "{text}");
    Ok(())
}

#[tokio::test]
async fn the_notes_of_a_subject_are_added_to_without_repeating() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    assert_eq!(fixture.store.subject_notes(id.clone()).await?, "");
    let written = "Voo sai dia 9".to_owned();
    fixture
        .store
        .write_subject_notes(id.clone(), written)
        .await?;
    let added = vec!["Voo sai dia 9".to_owned(), " Théo enjoa ".to_owned()];
    fixture.store.add_subject_notes(id.clone(), added).await?;
    let notes = fixture.store.subject_notes(id.clone()).await?;
    assert_eq!(notes, "Voo sai dia 9\nThéo enjoa");
    let long = vec!["x".repeat(4_000)];
    assert!(
        fixture
            .store
            .add_subject_notes(id.clone(), long)
            .await
            .is_err()
    );
    fixture
        .store
        .write_subject_notes(id.clone(), String::new())
        .await?;
    assert_eq!(fixture.store.subject_notes(id).await?, "");
    Ok(())
}

#[tokio::test]
async fn the_picture_of_a_page_is_of_whose_browser_it_was() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let answer = turn.answer.id.clone();
    fixture.finish(&turn, done("pedido feito")).await?;
    let owner = PersonId::owner();
    let kept = fixture
        .store
        .keep_page_picture(answer.clone(), owner.clone(), "abcd".to_owned())
        .await?;
    let card = kept.context("not kept")?.1;
    assert_eq!(card.page, Some(owner.clone()));
    let id = fixture.conversation.id.clone();
    let mine = fixture
        .store
        .page_picture(id.clone(), answer.clone(), owner)
        .await?;
    assert_eq!(mine.as_deref(), Some("abcd"));
    let theirs = fixture
        .store
        .page_picture(id, answer, PersonId::random())
        .await?;
    assert_eq!(theirs, None);
    Ok(())
}
