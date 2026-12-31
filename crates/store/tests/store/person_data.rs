//! Who entered, the account a person erases, what is theirs to take and the sound of what they
//! recorded.

use anarchy_store::{
    Browser, BrowserId, DAYS_TO_RETURN, Desk, EntryKind, Invitation, InvitationId, NewEntry, Role,
};

use super::*;

const DAY: i64 = 24 * 60 * 60 * 1000;
/// What the browser of the member shows to be let in.
const TOKEN: [u8; 32] = [2; 32];

impl Fixture {
    /// Bia, who came in by invitation.
    async fn bia(&self) -> Result<PersonId> {
        let invitation = Invitation {
            id: InvitationId::random(),
            label: "Bia".to_owned(),
            role: Role::Member,
            conversation_id: None,
            ends_at: 100,
            places: 1,
            used: 0,
        };
        self.store.add_invitation(invitation, [1; 32], 0).await?;
        let person = PersonId::random();
        let browser = Browser {
            id: BrowserId::random(),
            name: "Firefox".to_owned(),
            seen_at: 50,
            person_id: person.clone(),
            extension: false,
            anywhere: false,
        };
        let let_in = self
            .store
            .accept_invitation([1; 32], "Bia".to_owned(), TOKEN, browser, 0)
            .await?;
        assert!(let_in);
        Ok(person)
    }

    async fn role_at_the_door(&self) -> Result<Role> {
        let found = self.store.browser(TOKEN, 0, false).await?;
        Ok(found.context("not let in")?.1)
    }

    /// A message recorded by the owner at `at`, with the sound of it kept.
    async fn recorded(&self, at: i64, words: &str) -> Result<()> {
        let said = message(words);
        let sound = Attachment {
            id: AttachmentId::random(),
            name: "voz.ogg".to_owned(),
            bytes: 4,
            kind: AttachmentKind::Other,
            extension: "ogg".to_owned(),
            heard: None,
            said_in: Some(said.id.clone()),
            message_id: None,
            pages: None,
            made: None,
        };
        let id = self.conversation.id.clone();
        self.store.send(id.clone(), said, vec![]).await?;
        self.store
            .add_attachment(id, sound, PersonId::owner(), at)
            .await?;
        Ok(())
    }
}

#[tokio::test]
async fn an_account_asked_to_be_erased_only_reads_until_it_is_taken_back() -> Result<()> {
    let fixture = Fixture::new().await?;
    let bia = fixture.bia().await?;

    let departure = fixture.store.ask_to_leave(bia.clone(), 100).await?;

    let leaves = 100 + DAYS_TO_RETURN * DAY;
    assert_eq!(departure.at, leaves);
    assert!(departure.told.contains(&PersonId::owner()));
    assert_eq!(fixture.role_at_the_door().await?, Role::Viewer);
    assert!(fixture.store.due_to_leave(leaves - 1).await?.is_empty());
    let due = fixture.store.due_to_leave(leaves).await?;
    assert_eq!(due, std::slice::from_ref(&bia));

    let stayed = fixture.store.stay(bia.clone()).await?;

    assert_eq!(stayed.role, Role::Member);
    assert_eq!(fixture.role_at_the_door().await?, Role::Member);
    assert_eq!(fixture.store.leaves_at(bia).await?, None);
    Ok(())
}

#[tokio::test]
async fn who_stays_finds_their_bot_and_the_window_of_their_site_as_they_left_them() -> Result<()> {
    let fixture = Fixture::new().await?;
    let bia = fixture.bia().await?;
    let [paused, going] = [AgentId::random(), AgentId::random()];
    for (bot, name) in [(&paused, "Lia"), (&going, "Tobias")] {
        let store = &fixture.store;
        store
            .create_agent(bot.clone(), profile(name), Some(bia.clone()), 3)
            .await?;
    }
    let held_until = 100 * DAY;
    fixture
        .store
        .pause(vec![paused.clone()], Some(held_until))
        .await?;
    let desk = Desk {
        agent: going.clone(),
        person: bia.clone(),
        live: true,
        site: "exemplo.com".to_owned(),
        document: None,
        daily_usd: 1.0,
        token: "janela".to_owned(),
    };
    fixture.store.put_desk(desk).await?;

    fixture.store.ask_to_leave(bia.clone(), 100).await?;
    let shut = fixture.store.desk(going.clone()).await?;
    assert!(!shut.context("no desk")?.live);
    fixture.store.stay(bia).await?;

    let open = fixture.store.desk(going.clone()).await?;
    assert!(open.context("no desk")?.live);
    assert_eq!(fixture.store.agent(going).await?.paused_until, None);
    let still = fixture.store.agent(paused).await?.paused_until;
    assert_eq!(still, Some(held_until));
    Ok(())
}

#[tokio::test]
async fn only_the_owner_of_the_server_sends_away_who_another_line_let_in() -> Result<()> {
    let fixture = Fixture::new().await?;
    let bia = fixture.bia().await?;
    let found = fixture.store.browser(TOKEN, 0, false).await?;
    let (browser, ..) = found.context("not let in")?;
    let line = NewEntry {
        browser_id: Some(browser.id),
        ..NewEntry::of(PersonId::owner(), EntryKind::Entered)
    };
    fixture.store.note_entry(line, 1000).await?;

    let house = fixture.store.entries(bia.clone(), true, 2000).await?;
    let id = house.first().context("no line")?.id;
    assert!(!house[0].open);
    assert_eq!(fixture.store.entry_browser(id, bia).await?, None);
    let owner = PersonId::owner();
    assert!(fixture.store.entry_browser(id, owner).await?.is_some());
    Ok(())
}

#[tokio::test]
async fn the_owner_of_the_server_is_never_erased() -> Result<()> {
    let fixture = Fixture::new().await?;

    let asked = fixture.store.ask_to_leave(PersonId::owner(), 100).await;

    assert!(
        matches!(asked, Err(StoreError::NotFound("person"))),
        "{asked:?}"
    );
    Ok(())
}

#[tokio::test]
async fn an_erased_account_leaves_what_was_said_with_no_name() -> Result<()> {
    let fixture = Fixture::new().await?;
    let bia = fixture.bia().await?;
    let id = fixture.conversation.id.clone();
    let said = NewMessage {
        by: Some(bia.clone()),
        ..message("fico na casa")
    };
    fixture.store.send(id.clone(), said, vec![]).await?;

    let gone = fixture.store.erase_person(bia.clone(), 200).await?;

    assert_eq!(gone.browsers.len(), 1);
    let written = fixture.store.written(id, PersonId::owner(), 0).await?;
    let kept = written
        .iter()
        .find(|one| one.text == "fico na casa")
        .context("what was said is gone")?;
    assert_eq!(kept.author, None);
    assert!(fixture.store.browser(TOKEN, 0, false).await?.is_none());
    Ok(())
}

#[tokio::test]
async fn what_is_taken_along_is_only_what_is_the_persons() -> Result<()> {
    let fixture = Fixture::new().await?;
    let bia = fixture.bia().await?;
    assert!(fixture.store.own_talks(bia.clone()).await?.is_empty());

    let said = NewMessage {
        by: Some(bia.clone()),
        ..message("meu")
    };
    fixture
        .store
        .send(fixture.conversation.id.clone(), said, vec![])
        .await?;

    let talks = fixture.store.own_talks(bia).await?;
    // The owner spoke there too, so only what Bia wrote goes.
    assert_eq!(talks.len(), 1);
    assert!(!talks[0].alone);
    assert_eq!(talks[0].conversation_id, fixture.conversation.id);
    Ok(())
}

#[tokio::test]
async fn wrong_codes_close_together_are_one_line_and_each_sees_their_own() -> Result<()> {
    let fixture = Fixture::new().await?;
    let bia = fixture.bia().await?;
    for at in [1000, 2000] {
        let wrong = NewEntry::of(PersonId::owner(), EntryKind::WrongCode);
        fixture.store.note_entry(wrong, at).await?;
    }
    let entered = NewEntry::of(bia.clone(), EntryKind::Entered);
    fixture.store.note_entry(entered, 3000).await?;

    let house = fixture.store.entries(PersonId::owner(), true, 4000).await?;
    assert_eq!(house.len(), 2);
    assert_eq!(house[1].times, 2);

    let own = fixture.store.entries(bia.clone(), false, 4000).await?;
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].person_id, bia);

    // Past its time, a line is neither shown nor kept.
    let later = 3000 + 91 * DAY;
    assert!(fixture.store.entries(bia, false, later).await?.is_empty());
    fixture.store.forget_entries(later).await?;
    let left = fixture.store.entries(PersonId::owner(), true, 4000).await?;
    assert!(left.is_empty());
    Ok(())
}

#[tokio::test]
async fn old_sound_goes_only_after_the_days_chosen_and_the_words_stay() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.recorded(1000, "comprar pão").await?;
    let later = 1000 + 2 * DAY;
    // Off until it is turned on.
    assert!(fixture.store.take_old_audio(later).await?.is_empty());
    fixture
        .store
        .set_audio_days(PersonId::owner(), Some(1))
        .await?;
    assert!(
        fixture
            .store
            .take_old_audio(1000 + DAY / 2)
            .await?
            .is_empty()
    );

    let taken = fixture.store.take_old_audio(later).await?;

    assert_eq!(taken.len(), 1);
    assert!(fixture.store.take_old_audio(later).await?.is_empty());
    let id = fixture.conversation.id.clone();
    let written = fixture.store.written(id, PersonId::owner(), 0).await?;
    assert!(written.iter().any(|one| one.text == "comprar pão"));
    Ok(())
}
