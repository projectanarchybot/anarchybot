//! What is sent before the bot begins becomes one request, of one person.

use super::*;

impl Fixture {
    /// Ends the turn of the opening message, so that what comes next waits for a new one.
    async fn opened(&self) -> Result<()> {
        let turn = self.started().await?;
        self.finish(&turn, done("feito")).await
    }

    async fn says(&self, by: Option<PersonId>, text: &str) -> Result<()> {
        let said = NewMessage {
            by,
            ..message(text)
        };
        let id = self.conversation.id.clone();
        self.store.send(id, said, vec![self.nina.clone()]).await?;
        Ok(())
    }

    /// The next turn: whom it acts for, and the newest thing it is given. Then it ends.
    async fn answered(&self) -> Result<(Option<PersonId>, Vec<String>)> {
        let turn = self.started().await?;
        let asker = self.store.turn_asker(turn.id).await?;
        let news = turn.news.iter().map(|line| line.text.clone()).collect();
        self.finish(&turn, done("feito")).await?;
        Ok((asker, news))
    }
}

#[tokio::test]
async fn messages_sent_before_the_bot_begins_are_one_request_in_order() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.opened().await?;
    for text in ["a", "b", "c"] {
        fixture.says(None, text).await?;
    }
    let (asker, news) = fixture.answered().await?;
    assert_eq!(asker, Some(PersonId::owner()));
    assert_eq!(news, ["a", "b", "c"]);
    assert!(fixture.next().await?.is_none());
    Ok(())
}

#[tokio::test]
async fn what_is_sent_once_the_bot_began_is_another_request() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.opened().await?;
    fixture.says(None, "a").await?;
    let at_work = fixture.started().await?;
    fixture.says(None, "b").await?;
    assert_eq!(at_work.news.len(), 1);
    fixture.finish(&at_work, done("feito")).await?;
    let (_, news) = fixture.answered().await?;
    assert_eq!(news, ["b"]);
    Ok(())
}

#[tokio::test]
async fn two_people_are_never_answered_as_one_request() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.opened().await?;
    let bia = fixture.joined().await?;
    fixture.says(None, "a").await?;
    fixture.says(Some(bia.clone()), "b").await?;
    fixture.says(None, "c").await?;

    // What each was given of the three: its own and what came before it, never what came after.
    let owner = Some(PersonId::owner());
    for (asker, given, not_yet) in [(owner.clone(), "a", "b"), (Some(bia), "b", "c")] {
        let (acts_for, news) = fixture.answered().await?;
        assert_eq!(acts_for, asker);
        assert!(news.iter().any(|one| one == given));
        assert!(news.iter().all(|one| one != not_yet));
    }
    let (acts_for, news) = fixture.answered().await?;
    assert_eq!(acts_for, owner);
    assert!(news.iter().any(|one| one == "c"));
    assert!(fixture.next().await?.is_none());
    Ok(())
}

#[tokio::test]
async fn a_bot_is_told_whether_its_owner_uses_the_simple_mode() -> Result<()> {
    let team = Fixture::new().await?;
    let plain = async || -> Result<bool> {
        let agents = team.store.agents().await?;
        Ok(agents.iter().all(|agent| agent.plain))
    };
    assert!(plain().await?);
    team.store.set_advanced(PersonId::owner(), true).await?;
    assert!(!plain().await?);
    Ok(())
}
