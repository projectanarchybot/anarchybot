//! What is known of each person: whose it is, what was before, forgetting, the pinned, searches
//! that forgive a letter and conversations that keep nothing.

use anarchy_store::{FactSubject, Learned, NewNote, NoteId, PIN_ROOM, PersonId, Sight, StoreError};

use super::*;

const DAY: i64 = 24 * 60 * 60 * 1000;

fn lia() -> Result<PersonId> {
    Ok("lia".parse()?)
}

fn mine() -> Sight {
    Some(PersonId::owner())
}

impl Fixture {
    /// A note of a person, kept at once, and its id.
    pub(super) async fn knows(
        &self,
        person: PersonId,
        text: &str,
        subject: FactSubject,
    ) -> Result<NoteId> {
        let note = NewNote {
            agent_id: self.nina.clone(),
            owner: Some(person.clone()),
            text: text.to_owned(),
            subject,
            origin: Learned::Guess,
            until: None,
        };
        let conversation = self.conversation.id.clone();
        let project = self.conversation.project_id.clone();
        self.store
            .propose_note(project, conversation, note, true, 10)
            .await?;
        let facts = self.store.facts(Some(person), false, 0).await?;
        let found = facts.into_iter().find(|fact| fact.text == text);
        Ok(found.context("not kept")?.id)
    }
}

#[tokio::test]
async fn what_one_person_told_never_comes_out_for_another() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture
        .knows(lia()?, "Lia tem alergia a camarao", FactSubject::Health)
        .await?;
    let store = &fixture.store;
    let (nina, project) = (
        fixture.nina.clone(),
        fixture.conversation.project_id.clone(),
    );

    for sight in [mine(), None] {
        assert!(store.facts(sight.clone(), false, 0).await?.is_empty());
        assert!(store.notes(nina.clone(), sight.clone()).await?.is_empty());
        let found = store
            .search_notes(nina.clone(), sight.clone(), "camarao")
            .await?;
        assert!(found.is_empty());
        let kept = store
            .kept(
                project.clone(),
                nina.clone(),
                sight.clone(),
                "2026-12-24".to_owned(),
            )
            .await?;
        assert!(kept.notes.is_empty());
        let overview = store.memory(project.clone(), sight.clone()).await?;
        assert!(overview.notes.is_empty());
        let history = store.fact_history(sight.clone(), id.clone()).await;
        assert!(
            matches!(history, Err(StoreError::NotFound(_))),
            "{history:?}"
        );
        let changed = store
            .correct_fact(
                sight.clone(),
                id.clone(),
                "outra".to_owned(),
                None,
                None,
                20,
            )
            .await;
        assert!(
            matches!(changed, Err(StoreError::NotFound(_))),
            "{changed:?}"
        );
        let pinned = store.pin_fact(sight.clone(), id.clone(), true, 20).await;
        assert!(matches!(pinned, Err(StoreError::NotFound(_))), "{pinned:?}");
        store
            .remove_note(sight, id.clone(), PersonId::owner())
            .await?;
    }
    assert_eq!(store.facts(Some(lia()?), false, 0).await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn what_was_just_forgotten_comes_back_only_to_its_person() -> Result<()> {
    let fixture = Fixture::new().await?;
    let person = lia()?;
    let id = fixture
        .knows(person.clone(), "Mora em Santos", FactSubject::Home)
        .await?;
    let (store, sight) = (&fixture.store, Some(person));
    store
        .correct_fact(
            sight.clone(),
            id.clone(),
            "Mora em Recife".to_owned(),
            None,
            None,
            30,
        )
        .await?;
    store
        .remove_note(sight.clone(), id.clone(), PersonId::owner())
        .await?;
    assert!(store.facts(sight.clone(), false, 0).await?.is_empty());

    for other in [mine(), None] {
        let back = store.restore_fact(other, id.clone(), 40).await;
        assert!(matches!(back, Err(StoreError::NotFound(_))), "{back:?}");
    }
    store.restore_fact(sight.clone(), id.clone(), 40).await?;
    let facts = store.facts(sight.clone(), false, 0).await?;
    let fact = facts.first().context("not back")?;
    assert_eq!(fact.text, "Mora em Recife");
    let former = fact.former.as_ref().context("no former")?;
    assert_eq!((former.text.as_str(), former.until), ("Mora em Santos", 30));
    let found = store
        .search_notes(fixture.nina.clone(), sight, "Recife")
        .await?;
    assert_eq!(found.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_correction_keeps_what_was_and_what_fades_comes_back_when_found() -> Result<()> {
    let fixture = Fixture::new().await?;
    let person = PersonId::owner();
    let id = fixture
        .knows(person.clone(), "Mora em Olinda", FactSubject::Home)
        .await?;
    fixture
        .knows(person.clone(), "Torce pelo time azul", FactSubject::Way)
        .await?;
    let store = &fixture.store;
    store
        .correct_fact(
            mine(),
            id.clone(),
            "Mora em Recife".to_owned(),
            None,
            None,
            30,
        )
        .await?;
    let former = store.fact_history(mine(), id.clone()).await?;
    assert_eq!(former.len(), 1);
    assert_eq!(
        (former[0].text.as_str(), former[0].since, former[0].until),
        ("Mora em Olinda", 10, 30)
    );

    let allergy = fixture
        .knows(person.clone(), "Alergia a amendoim", FactSubject::Health)
        .await?;
    store.confirm_fact(mine(), allergy.clone(), 30).await?;
    // Much more than a year on.
    store.take_due_tidying(800 * DAY).await?;
    let left = store.facts(mine(), false, 0).await?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, allergy);
    assert_eq!(store.facts(mine(), true, 0).await?.len(), 2);

    let found = store
        .search_notes(fixture.nina.clone(), mine(), "Recife")
        .await?;
    store.found_facts(found.into_iter().map(|note| note.id).collect(), 800 * DAY);
    store.restore_fact(mine(), allergy, 800 * DAY).await?;
    assert_eq!(store.facts(mine(), false, 0).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn the_pinned_have_a_ceiling_and_none_is_dropped_in_silence() -> Result<()> {
    let fixture = Fixture::new().await?;
    let person = PersonId::owner();
    let long = "a".repeat(PIN_ROOM - 10);
    let first = fixture
        .knows(person.clone(), &long, FactSubject::Other)
        .await?;
    let second = fixture
        .knows(person, "mais do que cabe", FactSubject::Other)
        .await?;
    let store = &fixture.store;
    store.pin_fact(mine(), first, true, 20).await?;
    let full = store.pin_fact(mine(), second, true, 20).await;
    assert!(matches!(full, Err(StoreError::NoRoom(_))), "{full:?}");
    Ok(())
}

#[tokio::test]
async fn a_search_forgives_a_letter_and_finds_the_exact_first() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture
        .send("a cobrança do condomínio", &fixture.nina)
        .await?;
    for wrong in ["cobranca condominio", "cobrnaca", "condomimio"] {
        let found = fixture
            .store
            .search(wrong, None, Some(PersonId::owner()))
            .await?;
        assert_eq!(found.len(), 1, "{wrong}");
    }
    assert!(
        fixture
            .store
            .search("zzzzzz", None, Some(PersonId::owner()))
            .await?
            .is_empty()
    );

    let person = PersonId::owner();
    fixture
        .knows(person, "Vacina da gripe em abril", FactSubject::Health)
        .await?;
    let found = fixture
        .store
        .search_notes(fixture.nina.clone(), mine(), "vacima")
        .await?;
    assert_eq!(found.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_conversation_that_keeps_nothing_is_only_listed_to_its_owner() -> Result<()> {
    let fixture = Fixture::new().await?;
    let conversation = Conversation {
        id: ConversationId::random(),
        title: "nunca".to_owned(),
        ..fixture.conversation.clone()
    };
    let project = conversation.project_id.clone();
    let store = &fixture.store;
    store
        .create_unkept_conversation(
            conversation.clone(),
            message("girassol"),
            vec![fixture.nina.clone()],
            PersonId::owner(),
        )
        .await?;

    assert!(
        store
            .search("girassol", None, Some(PersonId::owner()))
            .await?
            .is_empty()
    );
    assert_eq!(
        store
            .conversations(project.clone(), Some(PersonId::owner()))
            .await?
            .len(),
        1
    );
    let own = store
        .unkept_conversations(project.clone(), PersonId::owner())
        .await?;
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].conversation.title, "");
    assert!(
        store
            .unkept_conversations(project, lia()?)
            .await?
            .is_empty()
    );

    // Nor does a copy of the database made while it is open.
    let copies = fixture.folder.path().join("copies");
    let files = fixture.folder.path().join("files");
    store.back_up(copies.clone(), files, 40).await?;
    for copy in std::fs::read_dir(&copies)? {
        let bytes = std::fs::read(copy?.path())?;
        assert!(!bytes.windows(8).any(|window| window == b"girassol"));
    }

    store.remove_conversation(conversation.id, None, 50).await?;
    store.scrub().await?;
    for file in ["test.db", "test.db-wal"] {
        let bytes = std::fs::read(fixture.folder.path().join(file))?;
        assert!(
            !bytes.windows(8).any(|window| window == b"girassol"),
            "{file}"
        );
    }
    Ok(())
}
