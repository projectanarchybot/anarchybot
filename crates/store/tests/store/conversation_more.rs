//! The queue of what waits, the favourites, what is kept for later, the cards, what is sent on to
//! a group and the filters of the search.

use anarchy_store::{Card, Filters, FoundKind, ReadyText, Scheduled, SentFrom, SentOn, Within};

use super::*;

impl Fixture {
    /// The bot at work on the opening message, and what is said meanwhile, in line.
    async fn waiting_behind(&self, texts: &[&str]) -> Result<(StartedTurn, Vec<MessageId>)> {
        let at_work = self.started().await?;
        let mut ids = Vec::new();
        for text in texts {
            let said = message(text);
            ids.push(said.id.clone());
            let id = self.conversation.id.clone();
            self.store.send(id, said, vec![self.nina.clone()]).await?;
        }
        Ok((at_work, ids))
    }

    async fn waiting_now(&self) -> Result<Vec<MessageId>> {
        Ok(self.store.waiting(self.conversation.id.clone()).await?)
    }

    async fn news_of_next(&self, at_work: &StartedTurn) -> Result<Vec<String>> {
        self.finish(at_work, done("pronto")).await?;
        let next = self.started().await?;
        Ok(next.news.into_iter().map(|line| line.text).collect())
    }

    async fn found(&self, text: &str, filters: Filters) -> Result<Vec<String>> {
        let within = Within {
            sight: Some(PersonId::owner()),
            filters,
            ..Within::default()
        };
        let found = self.store.search_within(text, within).await?;
        Ok(found
            .into_iter()
            .map(|one| format!("{}{}{}", one.before, one.matched, one.after))
            .collect())
    }
}

#[tokio::test]
async fn what_waits_is_read_in_the_order_the_person_gave_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (at_work, ids) = fixture.waiting_behind(&["a", "b", "c"]).await?;
    assert_eq!(fixture.waiting_now().await?, ids);

    let id = fixture.conversation.id.clone();
    let order = vec![ids[2].clone(), ids[0].clone()];
    fixture
        .store
        .reorder_waiting(id, PersonId::owner(), order)
        .await?;

    let moved = [ids[2].clone(), ids[0].clone(), ids[1].clone()];
    assert_eq!(fixture.waiting_now().await?, moved);
    assert_eq!(fixture.news_of_next(&at_work).await?, ["c", "a", "b"]);
    assert!(fixture.waiting_now().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn what_waits_is_rewritten_and_taken_out_until_a_bot_takes_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (at_work, ids) = fixture.waiting_behind(&["a", "b"]).await?;
    let id = fixture.conversation.id.clone();
    let owner = PersonId::owner;

    fixture
        .store
        .reword_waiting(
            id.clone(),
            owner(),
            ids[0].clone(),
            "outra".to_owned(),
            vec![],
        )
        .await?;
    fixture
        .store
        .drop_waiting(id.clone(), owner(), ids[1].clone())
        .await?;
    assert_eq!(fixture.waiting_now().await?, [ids[0].clone()]);
    assert_eq!(fixture.texts().await?, ["primeiro", "", "outra"]);

    assert_eq!(fixture.news_of_next(&at_work).await?, ["outra"]);
    let late = fixture
        .store
        .drop_waiting(id, owner(), ids[0].clone())
        .await;
    assert!(matches!(late, Err(StoreError::Refused(_))));
    Ok(())
}

#[tokio::test]
async fn a_bot_leaves_the_line_when_nothing_waits_for_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (at_work, ids) = fixture.waiting_behind(&["a"]).await?;
    let id = fixture.conversation.id.clone();

    fixture
        .store
        .drop_waiting(id, PersonId::owner(), ids[0].clone())
        .await?;

    assert_eq!(fixture.states().await?, [TurnState::Running]);
    fixture.finish(&at_work, done("pronto")).await?;
    assert!(fixture.next().await?.is_none());
    Ok(())
}

#[tokio::test]
async fn favourites_are_of_each_person_and_go_with_the_message() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    let bia = fixture.joined().await?;
    let said = message("guarde o portão");
    let kept = said.id.clone();
    fixture.store.send(id.clone(), said, vec![]).await?;

    let of_owner = fixture
        .store
        .favourite(id.clone(), kept.clone(), PersonId::owner(), true)
        .await?;

    assert_eq!(of_owner, std::slice::from_ref(&kept));
    let view = fixture
        .store
        .long_view(id.clone(), bia.clone(), 0, 0)
        .await?;
    assert!(view.favourites.is_empty());
    let only = Filters {
        favourites: true,
        ..Filters::default()
    };
    assert_eq!(
        fixture.found("portao", only.clone()).await?,
        ["guarde o portão"]
    );
    assert_eq!(fixture.found("", only.clone()).await?, ["guarde o portão"]);
    fixture.store.remove_conversation(id, None, 40).await?;
    assert!(fixture.found("", only).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_search_is_narrowed_by_who_when_and_what_came_along() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    let photo_of_receipt = Attachment {
        id: AttachmentId::random(),
        name: "nota.png".to_owned(),
        bytes: 3,
        kind: AttachmentKind::Image,
        extension: "png".to_owned(),
        heard: None,
        said_in: None,
        message_id: None,
        pages: None,
        made: None,
        recorded: None,
    };
    let photo = photo_of_receipt.clone();
    let photo_id = photo.id.clone();
    fixture
        .store
        .add_attachment(id.clone(), photo, PersonId::owner(), 15)
        .await?;
    let with_photo = NewMessage {
        at: 20,
        ..message("a nota do mercado")
    };
    fixture.store.send(id.clone(), with_photo, vec![]).await?;
    let link = NewMessage {
        at: 30,
        ..message("o mercado em https://exemplo.com")
    };
    fixture.store.send(id.clone(), link, vec![]).await?;

    let narrow = |filters: Filters| fixture.found("mercado", filters);
    let files = Filters {
        files: true,
        ..Filters::default()
    };
    assert_eq!(narrow(files).await?, ["a nota do mercado"]);
    let kind = |kind| Filters {
        kind: Some(kind),
        ..Filters::default()
    };
    assert_eq!(narrow(kind(FoundKind::Image)).await?, ["a nota do mercado"]);
    assert!(narrow(kind(FoundKind::Document)).await?.is_empty());
    assert_eq!(
        narrow(kind(FoundKind::Link)).await?,
        ["o mercado em https://exemplo.com"]
    );
    let since = Filters {
        since: Some(25),
        ..Filters::default()
    };
    assert_eq!(narrow(since).await?.len(), 1);
    let bot = Filters {
        who: Some(fixture.nina.to_string()),
        ..Filters::default()
    };
    assert!(narrow(bot).await?.is_empty());
    let me = Filters {
        who: Some("me".to_owned()),
        ..Filters::default()
    };
    assert_eq!(narrow(me.clone()).await?.len(), 2);

    // A file that goes is no longer found by what it was.
    fixture
        .store
        .remove_attachment(id.clone(), photo_id, PersonId::owner())
        .await?;
    assert!(narrow(kind(FoundKind::Image)).await?.is_empty());
    let files = Filters {
        files: true,
        ..Filters::default()
    };
    assert!(narrow(files).await?.is_empty());

    // Nor one taken off its message, which stays with its words.
    let other = Attachment {
        id: AttachmentId::random(),
        ..photo_of_receipt
    };
    let other_id = other.id.clone();
    fixture
        .store
        .add_attachment(id.clone(), other, PersonId::owner(), 35)
        .await?;
    let again = NewMessage {
        at: 40,
        ..message("outra nota do mercado")
    };
    let said = again.id.clone();
    fixture.store.send(id.clone(), again, vec![]).await?;
    assert_eq!(narrow(kind(FoundKind::Image)).await?.len(), 1);
    fixture
        .store
        .erase(id, said, Some(other_id), PersonId::owner(), 50)
        .await?;
    assert!(narrow(kind(FoundKind::Image)).await?.is_empty());
    assert_eq!(narrow(me).await?.len(), 3);
    Ok(())
}

#[tokio::test]
async fn what_is_kept_for_later_goes_once() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    let said = message("lembre a Bia");
    let kept = Scheduled {
        id: said.id.clone(),
        conversation_id: id.clone(),
        person: PersonId::owner(),
        text: said.text.clone(),
        at: 50,
        failed: false,
    };
    fixture.store.schedule(kept.clone()).await?;
    assert_eq!(fixture.store.next_scheduled().await?, Some(50));
    assert!(fixture.store.due_scheduled(49).await?.is_empty());
    assert_eq!(fixture.store.due_scheduled(50).await?, [kept]);

    let answering = vec![fixture.nina.clone()];
    let first = fixture
        .store
        .send_scheduled(id.clone(), said.clone(), answering.clone())
        .await?;
    let second = fixture
        .store
        .send_scheduled(id.clone(), said, answering)
        .await?;

    assert!(first.is_some());
    assert_eq!(second, None);
    assert_eq!(fixture.texts().await?, ["primeiro", "lembre a Bia"]);
    assert_eq!(fixture.store.next_scheduled().await?, None);
    Ok(())
}

#[tokio::test]
async fn one_that_could_not_go_keeps_its_text_until_changed() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    let kept = Scheduled {
        id: MessageId::random(),
        conversation_id: id.clone(),
        person: PersonId::owner(),
        text: "a".to_owned(),
        at: 50,
        failed: false,
    };
    fixture.store.schedule(kept.clone()).await?;
    fixture.store.fail_scheduled(kept.id.clone()).await?;

    assert!(fixture.store.due_scheduled(100).await?.is_empty());
    let of = fixture
        .store
        .scheduled(id.clone(), PersonId::owner())
        .await?;
    assert!(of[0].failed);
    let again = Scheduled { at: 90, ..kept };
    fixture.store.reschedule(again.clone()).await?;
    assert_eq!(
        fixture.store.due_scheduled(100).await?,
        std::slice::from_ref(&again)
    );
    fixture
        .store
        .unschedule(id.clone(), PersonId::owner(), again.id)
        .await?;
    assert!(
        fixture
            .store
            .scheduled(id, PersonId::owner())
            .await?
            .is_empty()
    );
    Ok(())
}

#[tokio::test]
async fn a_card_stays_with_the_answer_and_an_idea_waits_until_the_person_writes() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let card = Card {
        proposal: true,
        steps: vec!["avisar".to_owned()],
        ready: Some(ReadyText {
            title: "Para a oficina".to_owned(),
            text: "Boa tarde".to_owned(),
        }),
        paid: Vec::new(),
        ..Card::default()
    };
    let put = fixture.store.put_message_card(turn.id, &card).await?;
    let answer = (fixture.conversation.id.clone(), turn.answer.id.clone());
    assert_eq!(put, Some((answer.0, answer.1, card.clone())));
    // An answer with a card and no words stays.
    fixture.finish(&turn, done("")).await?;
    let id = fixture.conversation.id.clone();
    let page = fixture.store.messages(id.clone(), None, None, 5).await?;
    assert_eq!(page.messages[1].card.as_deref(), Some(&card));
    let waits = fixture.store.waiting_proposal(id.clone()).await?;
    assert_eq!(waits, Some(fixture.nina.clone()));

    fixture.send("pode", &fixture.nina).await?;

    assert_eq!(fixture.store.waiting_proposal(id).await?, None);
    Ok(())
}

#[tokio::test]
async fn an_answer_sent_on_says_whose_it_is_to_the_bots_of_the_group() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    fixture
        .finish(&turn, done("o ônibus é mais barato"))
        .await?;
    let from = fixture.conversation.id.clone();
    let group = Conversation {
        id: ConversationId::random(),
        title: "Casa".to_owned(),
        ..fixture.conversation.clone()
    };
    fixture
        .store
        .create_conversation(group.clone(), message("oi"), vec![])
        .await?;

    let sendable = fixture.store.sendable(from, turn.answer.id.clone()).await?;
    let origin = SentFrom {
        bot: "Nina".to_owned(),
        title: "Pix".to_owned(),
    };
    assert_eq!(sendable.origin, origin);
    let copy = NewMessage {
        at: 30,
        ..message(&sendable.text)
    };
    let copies = vec![SentOn {
        conversation_id: group.id.clone(),
        message: copy,
        files: sendable.files,
    }];
    let new = fixture
        .store
        .send_on(copies.clone(), origin.clone())
        .await?;
    assert_eq!(new, [true]);
    let new = fixture.store.send_on(copies, origin.clone()).await?;
    assert_eq!(new, [false]);

    let page = fixture
        .store
        .messages(group.id.clone(), None, None, 5)
        .await?;
    assert_eq!(page.messages[1].origin.as_deref(), Some(&origin));
    let asked = message("e aí?");
    fixture
        .store
        .send(group.id.clone(), asked, vec![fixture.nina.clone()])
        .await?;
    let next = fixture.started().await?;
    assert!(next.news.iter().any(|line| {
        line.text.starts_with("o ônibus é mais barato")
            && line
                .text
                .contains("Sent on from what Nina wrote in \"Pix\"")
    }));
    Ok(())
}
